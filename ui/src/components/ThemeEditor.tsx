import Crosshair from "@lucide/solid/icons/crosshair";
import RotateCcw from "@lucide/solid/icons/rotate-ccw";
import { createMemo, createSignal, For, onSettled, Show } from "solid-js";
import { translator } from "../i18n";
import { shellCommon } from "../i18n/shellCommon";
import { themeEditorText } from "../i18n/themeEditor";
import * as api from "../lib/api";
import { themeEditor, type EditTarget } from "../lib/themeEditor";
import { appliedAppearance, themes, type Scheme } from "../lib/themes";
import { baseTheme, isBaseMissing } from "../lib/userThemeStore";
import {
  filterVariables,
  hasBalancedBraces,
  isOverrideValue,
  MAX_NAME_LENGTH,
  overrideSource,
  overridesAccent,
  overrideValue,
  resolvedHex,
  stepValue,
  themeVariables,
  userThemeVars,
  VARIABLE_GROUPS,
  type ThemeVariable,
  type VariableGroup,
} from "../lib/userThemes";
import { CssEditor } from "./CssEditor";
import { Modal } from "./Modal";
import { Select } from "./Select";
import { WindowControls } from "./WindowControls";
import { ariaBool } from "../lib/ariaBool";

const tr = translator(themeEditorText);
const trCommon = translator(shellCommon);

/** Every variable of theme.css, read once. */
const VARIABLES = themeVariables();

const SCHEMES: Scheme[] = ["light", "dark"];
const TARGETS: { value: EditTarget; label: "targetAuto" | "targetScheme" | "targetBoth" }[] = [
  { value: "auto", label: "targetAuto" },
  { value: "scheme", label: "targetScheme" },
  { value: "both", label: "targetBoth" },
];

const GROUP_TITLES = {
  surfaces: "groupSurfaces",
  text: "groupText",
  accent: "groupAccent",
  status: "groupStatus",
  charts: "groupCharts",
  cards: "groupCards",
  typography: "groupTypography",
  shape: "groupShape",
  shadows: "groupShadows",
  motion: "groupMotion",
  sizes: "groupSizes",
} as const satisfies Record<VariableGroup, string>;

/** The groups that start open; the rest (the long advanced one above all) open on demand. */
const OPEN_AT_START: VariableGroup[] = ["surfaces", "text", "accent"];

type Tab = "variables" | "css" | "theme";
const TABS: { id: Tab; label: "tabVariables" | "tabCss" | "tabTheme" }[] = [
  { id: "variables", label: "tabVariables" },
  { id: "css", label: "tabCss" },
  { id: "theme", label: "tabTheme" },
];

/** How many selectors the "used by" tooltip names before it says "and N more". */
const TOOLTIP_SELECTORS = 3;

const inputId = (name: string) => `theme-var${name.slice(1)}`;

const overrides = () => themeEditor.draft().overrides;

/** Something to save: changes, or a theme that was never saved. */
const unsaved = () => themeEditor.isDirty() || themeEditor.isNew();

/** Themes a user theme can build on: everything but user themes. */
const bases = () => themes().filter((theme) => theme.origin !== "user");

/** What the locate button's tooltip says: where the variable is used in the app. */
function usageTooltip(name: string): string {
  const selectors = themeEditor.usageOf(name);
  if (selectors.length === 0) return tr("noUsage");
  const names = selectors
    .slice(0, TOOLTIP_SELECTORS)
    .map((selector) => (selector.length > 48 ? `${selector.slice(0, 47)}…` : selector))
    .join(", ");
  return selectors.length > TOOLTIP_SELECTORS
    ? tr("usedByMore", { selectors: names, count: selectors.length - TOOLTIP_SELECTORS })
    : tr("usedBy", { selectors: names });
}

/** One variable: its label, an editor for its kind, where it is overridden, and Reset. */
function VariableCell(props: {
  variable: ThemeVariable;
  /** The theme's variables as edited, and those of its base alone (what Reset shows). */
  vars: Map<string, string>;
  baseVars: Map<string, string>;
}) {
  const [invalid, setInvalid] = createSignal(false);
  /** The field's text while it is being typed (or when it is no value); null shows the value. */
  const [text, setText] = createSignal<string | null>(null);
  const settle = () => {
    setInvalid(false);
    setText(null);
  };
  const name = () => props.variable.name;
  const value = () => overrideValue(overrides(), name(), themeEditor.scheme());
  const source = () => overrideSource(overrides(), name(), themeEditor.scheme());
  const inherited = () => props.baseVars.get(name()) ?? props.variable.base[themeEditor.scheme()];
  const stepped = () => props.variable.kind === "length" || props.variable.kind === "number";
  const isColor = () => props.variable.kind === "color";
  /** What the base gives a color as a hex value; null when it is not a color this can compute. */
  const inheritedHex = () => (isColor() ? resolvedHex(name(), props.baseVars) : null);
  /** The base's expression (a `color-mix()`, a `var()`), where the field shows its result. */
  const expression = () => {
    const hex = inheritedHex();
    return hex !== null && hex !== inherited().trim().toLowerCase() ? inherited() : undefined;
  };

  function typed(typedText: string) {
    setText(typedText);
    if (typedText.trim() === "") {
      setInvalid(false);
      themeEditor.setOverride(props.variable, undefined);
    } else if (isOverrideValue(typedText)) {
      setInvalid(false);
      themeEditor.setOverride(props.variable, typedText);
    } else {
      setInvalid(true);
    }
  }

  function onKeyDown(event: KeyboardEvent) {
    if (!stepped() || (event.key !== "ArrowUp" && event.key !== "ArrowDown")) return;
    const next = stepValue(
      value() ?? inherited(),
      event.key === "ArrowUp" ? 1 : -1,
      event.shiftKey,
    );
    if (next === null) return;
    event.preventDefault();
    settle();
    themeEditor.setOverride(props.variable, next, true);
  }

  return (
    <li class={["theme-var", { "theme-var--changed": source() !== null }]}>
      <div class="theme-var__head">
        <label class="theme-var__label" for={inputId(name())} data-tooltip={name()}>
          {props.variable.label}
        </label>
        <Show when={source()}>{(where) => <span class="theme-var__mark">{tr(where())}</span>}</Show>
        <button
          type="button"
          class="icon-btn theme-var__icon"
          aria-label={tr("locate")}
          data-tooltip={usageTooltip(name())}
          onClick={() => themeEditor.locateVariable(name())}
        >
          <Crosshair class="icon" aria-hidden="true" />
        </button>
        <button
          type="button"
          class="icon-btn theme-var__icon"
          disabled={source() === null}
          aria-label={tr("resetVariable", { label: props.variable.label })}
          data-tooltip={tr("reset")}
          onClick={() => {
            settle();
            themeEditor.setOverride(props.variable, undefined, true);
          }}
        >
          <RotateCcw class="icon" aria-hidden="true" />
        </button>
      </div>
      <div class="theme-var__controls">
        <Show when={isColor()}>
          <input
            type="color"
            class="param-color theme-var__color"
            aria-label={tr("pickColor", { label: props.variable.label })}
            value={(resolvedHex(name(), props.vars) ?? "#000000").slice(0, 7)}
            onInput={(e) => {
              settle();
              themeEditor.setOverride(props.variable, e.currentTarget.value, true);
            }}
          />
        </Show>
        <input
          type="text"
          id={inputId(name())}
          class="input"
          spellcheck="false"
          autocomplete="off"
          aria-invalid={invalid() ? "true" : undefined}
          placeholder={inheritedHex() ?? inherited()}
          data-tooltip={expression()}
          value={text() ?? value() ?? ""}
          onInput={(e) => typed(e.currentTarget.value)}
          onBlur={() => !invalid() && setText(null)}
          onKeyDown={onKeyDown}
        />
      </div>
      <Show when={invalid()}>
        <p class="field__hint error-text theme-var__error" role="alert">
          {tr("invalidValue")}
        </p>
      </Show>
    </li>
  );
}

/**
 * The theme editor, the page of its own window: a title bar of its own (name, Discard and Save
 * stay in reach), and tabs for the variables, the custom CSS and the theme's own settings. The
 * app shows the theme while it is edited.
 */
export function ThemeEditor() {
  const [search, setSearch] = createSignal("");
  const [tab, setTab] = createSignal<Tab>("variables");
  const [opened, setOpened] = createSignal<VariableGroup[]>(OPEN_AT_START);
  const [asking, setAsking] = createSignal(false);
  const tabButtons: Partial<Record<Tab, HTMLButtonElement>> = {};

  const draft = themeEditor.draft;
  const scheme = themeEditor.scheme;
  const base = createMemo(() => baseTheme(draft()));
  // The values the preview shows: the saved ones, or those a new theme was made with.
  const saved = () => appliedAppearance()?.params[draft().id] ?? themeEditor.startParams();
  const vars = createMemo(() => userThemeVars(draft(), base(), scheme(), { saved: saved() }));
  const baseVars = createMemo(() =>
    userThemeVars(draft(), base(), scheme(), { overrides: false, saved: saved() }),
  );
  const searching = () => search().trim() !== "";
  const shown = createMemo(() => filterVariables(VARIABLES, search()));
  const groups = createMemo(() =>
    VARIABLE_GROUPS.map((group) => ({
      group,
      variables: shown().filter((variable) => variable.group === group),
    })).filter((entry) => entry.variables.length > 0),
  );
  const changedIn = (variables: ThemeVariable[]) =>
    variables.filter((v) => overrideSource(draft().overrides, v.name, scheme()) !== null).length;

  function requestClose() {
    if (themeEditor.isDirty()) setAsking(true);
    else themeEditor.close();
  }

  // The window's own close (Alt+F4) asks about unsaved changes like the Close button does.
  onSettled(() => {
    const stop = api.onWindowCloseRequested((event) => {
      if (!themeEditor.isDirty()) return;
      event.preventDefault();
      setAsking(true);
    });
    return () => void stop.then((off) => off()).catch(() => undefined);
  });

  /** Arrow keys, Home and End move between the tabs (the focused one is the selected one). */
  function onTabKeyDown(event: KeyboardEvent) {
    const index = TABS.findIndex((entry) => entry.id === tab());
    let next = index;
    if (event.key === "ArrowRight") next = (index + 1) % TABS.length;
    else if (event.key === "ArrowLeft") next = (index - 1 + TABS.length) % TABS.length;
    else if (event.key === "Home") next = 0;
    else if (event.key === "End") next = TABS.length - 1;
    else return;
    event.preventDefault();
    const target = TABS[next]?.id ?? "variables";
    setTab(target);
    tabButtons[target]?.focus();
  }

  return (
    <>
      <div class="theme-editor" role="region" aria-label={tr("title")}>
        <header class="theme-editor__titlebar" data-tauri-drag-region>
          <div class="theme-editor__heading" data-tauri-drag-region>
            <h1 class="theme-editor__title" data-tauri-drag-region>
              {draft().name || tr("title")}
            </h1>
            <Show when={unsaved()}>
              <span class="theme-editor__unsaved">{tr("unsavedBadge")}</span>
            </Show>
          </div>
          <div class="theme-editor__actions">
            <button
              type="button"
              class="btn btn--small btn--ghost"
              data-tooltip={tr("devtoolsHint")}
              onClick={() => void api.openDevtools().catch(() => undefined)}
            >
              {tr("devtools")}
            </button>
            <button
              type="button"
              class="btn btn--small"
              disabled={!themeEditor.isDirty()}
              onClick={() => themeEditor.discard()}
            >
              {tr("discard")}
            </button>
            <button
              type="button"
              class="btn btn--small btn--primary"
              disabled={!unsaved()}
              onClick={() => void themeEditor.save()}
            >
              {tr("save")}
            </button>
          </div>
          <WindowControls onClose={requestClose} />
        </header>
        <div class="tabs" role="tablist" aria-label={tr("tabsLabel")} onKeyDown={onTabKeyDown}>
          <For each={TABS}>
            {(entry) => (
              <button
                type="button"
                role="tab"
                id={`theme-editor-tab-${entry.id}`}
                aria-controls="theme-editor-panel"
                class="tabs__tab"
                aria-selected={ariaBool(tab() === entry.id)}
                tabindex={tab() === entry.id ? 0 : -1}
                ref={(el) => (tabButtons[entry.id] = el)}
                onClick={() => setTab(entry.id)}
              >
                {tr(entry.label)}
                <Show when={entry.id === "css" && draft().css.trim() !== ""}>
                  <span class="theme-editor__count">•</span>
                </Show>
              </button>
            )}
          </For>
        </div>
        <div
          class="theme-editor__body"
          id="theme-editor-panel"
          role="tabpanel"
          aria-labelledby={`theme-editor-tab-${tab()}`}
        >
          <Show when={tab() === "variables"}>
            <div class="theme-editor__toolbar">
              <input
                type="search"
                class="input"
                aria-label={tr("search")}
                placeholder={tr("search")}
                value={search()}
                onInput={(e) => setSearch(e.currentTarget.value)}
              />
              <span id="theme-editor-mode-label">{tr("editedMode")}</span>
              <div class="choice" role="radiogroup" aria-labelledby="theme-editor-mode-label">
                <For each={SCHEMES}>
                  {(option) => (
                    <label class="choice__option">
                      <input
                        type="radio"
                        name="theme-editor-scheme"
                        value={option}
                        checked={scheme() === option}
                        onChange={() => themeEditor.setEditScheme(option)}
                      />
                      <span>{tr(option)}</span>
                    </label>
                  )}
                </For>
              </div>
            </div>
            <Show
              when={
                overridesAccent(draft().overrides, scheme()) &&
                base()?.params.some((param) => param.key === "accent")
              }
            >
              <p class="field__hint theme-editor__note">{tr("accentHint")}</p>
            </Show>
            <Show when={groups().length === 0}>
              <p class="muted">{tr("noMatches")}</p>
            </Show>
            <For each={groups()}>
              {(entry) => {
                const isOpen = () => searching() || opened().includes(entry.group);
                return (
                  <details
                    class="theme-editor__group"
                    open={isOpen()}
                    onToggle={(e) => {
                      // While a search holds every group open, toggles are not the user's choice.
                      if (searching()) return;
                      const others = opened().filter((group) => group !== entry.group);
                      setOpened(e.currentTarget.open ? [...others, entry.group] : others);
                    }}
                  >
                    <summary>
                      <span>{tr(GROUP_TITLES[entry.group])}</span>
                      <Show when={changedIn(entry.variables) > 0}>
                        <span class="theme-editor__count">
                          {tr("changedCount", { count: changedIn(entry.variables) })}
                        </span>
                      </Show>
                    </summary>
                    {/* Cells exist only while their group is open: the advanced group is long. */}
                    <Show when={isOpen()}>
                      <ul class="theme-editor__vars">
                        <For each={entry.variables}>
                          {(variable) => (
                            <VariableCell variable={variable} vars={vars()} baseVars={baseVars()} />
                          )}
                        </For>
                      </ul>
                    </Show>
                  </details>
                );
              }}
            </For>
          </Show>
          <Show when={tab() === "css"}>
            <div class="theme-editor__field theme-editor__field--fill">
              <CssEditor
                value={draft().css}
                label={tr("customCss")}
                onChange={(css) => themeEditor.update({ css })}
              />
              <p class="field__hint" id="theme-editor-css-hint">
                {tr("customCssHint")}
              </p>
              <Show when={!hasBalancedBraces(draft().css)}>
                <p class="field__hint error-text" role="alert">
                  {tr("cssUnbalanced")}
                </p>
              </Show>
            </div>
          </Show>
          <Show when={tab() === "theme"}>
            <div class="theme-editor__form">
              <div class="theme-editor__field">
                <label for="theme-editor-name">{tr("name")}</label>
                <input
                  type="text"
                  id="theme-editor-name"
                  class="input"
                  maxlength={MAX_NAME_LENGTH}
                  autocomplete="off"
                  value={draft().name}
                  onInput={(e) => themeEditor.update({ name: e.currentTarget.value })}
                />
              </div>
              <div class="theme-editor__field">
                <label for="theme-editor-base">{tr("base")}</label>
                <Select
                  id="theme-editor-base"
                  class="input"
                  value={draft().base}
                  options={[
                    ...(isBaseMissing(draft())
                      ? [{ value: draft().base, label: draft().base }]
                      : []),
                    ...bases().map((theme) => ({ value: theme.id, label: theme.name })),
                  ]}
                  onChange={(id) => themeEditor.update({ base: id }, true)}
                />
                <Show when={isBaseMissing(draft())}>
                  <p class="field__hint">{tr("baseMissing", { id: draft().base })}</p>
                </Show>
              </div>
              <div class="theme-editor__field">
                <label for="theme-editor-target">{tr("appliesTo")}</label>
                <Select<EditTarget>
                  id="theme-editor-target"
                  class="input"
                  value={themeEditor.target()}
                  options={TARGETS.map((option) => ({
                    value: option.value,
                    label: tr(option.label),
                  }))}
                  onChange={(target) => themeEditor.setTarget(target)}
                />
              </div>
              <div class="theme-editor__buttons">
                <button type="button" class="btn" onClick={() => void themeEditor.save(true)}>
                  {tr("saveCopy")}
                </button>
                <button
                  type="button"
                  class="btn"
                  disabled={unsaved()}
                  aria-describedby="theme-editor-export-hint"
                  onClick={() => void themeEditor.exportPlugin(draft().id)}
                >
                  {tr("exportPlugin")}
                </button>
              </div>
              <Show when={unsaved()}>
                <p class="field__hint" id="theme-editor-export-hint">
                  {tr("exportNeedsSave")}
                </p>
              </Show>
            </div>
          </Show>
        </div>
      </div>
      <Show when={asking()}>
        <Modal title={tr("unsavedTitle")} onClose={() => setAsking(false)}>
          <p>{tr("unsavedMessage", { name: draft().name })}</p>
          <div class="form__actions">
            <button type="button" class="btn" data-autofocus onClick={() => setAsking(false)}>
              {trCommon("cancel")}
            </button>
            <button
              type="button"
              class="btn btn--danger-solid"
              onClick={() => {
                setAsking(false);
                themeEditor.close();
              }}
            >
              {tr("discard")}
            </button>
            <button
              type="button"
              class="btn btn--primary"
              onClick={() => {
                setAsking(false);
                void themeEditor.save().then((ok) => {
                  if (ok) themeEditor.close();
                });
              }}
            >
              {tr("save")}
            </button>
          </div>
        </Modal>
      </Show>
    </>
  );
}
