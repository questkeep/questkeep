import { translator } from "../i18n";
import { gameEdit } from "../i18n/gameEdit";
import { gameSetup } from "../i18n/gameSetup";
import { scriptsText } from "../i18n/scripts";
import { createEffect, createSignal, For, Match, onSettled, Show, Switch, flush } from "solid-js";
import { Portal } from "@solidjs/web";
import { createResource } from "../lib/resource";

import type { Game } from "../bindings/Game";
import type { GameEditInfo } from "../bindings/GameEditInfo";
import type { GameLink } from "../bindings/GameLink";
import type { GameMetadata } from "../bindings/GameMetadata";
import type { ImageSlot } from "../bindings/ImageSlot";
import type { InstalledProgram } from "../bindings/InstalledProgram";
import type { GameTool } from "../bindings/GameTool";
import type { LaunchProfiles } from "../bindings/LaunchProfiles";
import type { MetadataLink } from "../bindings/MetadataLink";
import type { MetadataField } from "../bindings/MetadataField";
import type { PlayAction } from "../bindings/PlayAction";
import { refreshMetadata, updateGame } from "../lib/actions";
import * as api from "../lib/api";
import {
  buildEdits,
  copyField,
  editedCount,
  gigabytesText,
  hoursText,
  parsePlaytime,
  playtimeParts,
  LIST_FIELDS,
  parseGigabytes,
  parseHours,
  parseScore,
  SECTION_FIELDS,
  startValues,
} from "../lib/editGame";
import {
  fileAction,
  type ImageDrafts,
  newGameInfo,
  newGameProfiles,
  profilesDraft,
  cleanAction,
  sameAction,
} from "../lib/editDrafts";
import { errorMessage } from "../lib/errors";
import { pickGameImage } from "../lib/pickers";
import { isFullGame } from "../lib/gameData";
import { store } from "../lib/store";
import { EditLaunchSection } from "./EditLaunchSection";
import { DetailsSection } from "./editGame/DetailsSection";
import type { MetadataDraft } from "./editGame/draft";
import { GeneralSection } from "./editGame/GeneralSection";
import { ImagesSection } from "./editGame/ImagesSection";
import { urlOf } from "./editGame/ImageRow";
import { LinksSection } from "./editGame/LinksSection";
import { MetadataSection } from "./editGame/MetadataSection";
import { SetupSection } from "./editGame/SetupSection";
import { TrackingSection } from "./editGame/TrackingSection";
import { ImagePicker } from "./ImagePicker";
import { Modal } from "./Modal";
import { ScriptsTab } from "./ScriptsTab";
import { ProgramPicker } from "./ProgramPicker";

const tr = translator(gameEdit);
const trSetup = translator(gameSetup);
const trScripts = translator(scriptsText);

export type Section =
  | "setup"
  | "metadata"
  | "general"
  | "details"
  | "links"
  | "launch"
  | "tracking"
  | "scripts"
  | "images";

/** The sections in order; Setup only for games added by hand, Metadata only for the others. */
export const SECTIONS: {
  id: Section;
  label:
    | "secSetup"
    | "secMetadata"
    | "secGeneral"
    | "secDetails"
    | "secLinks"
    | "secLaunch"
    | "secTracking"
    | "secScripts"
    | "secImages";
}[] = [
  { id: "setup", label: "secSetup" },
  { id: "metadata", label: "secMetadata" },
  { id: "general", label: "secGeneral" },
  { id: "details", label: "secDetails" },
  { id: "links", label: "secLinks" },
  { id: "launch", label: "secLaunch" },
  { id: "tracking", label: "secTracking" },
  { id: "scripts", label: "secScripts" },
  { id: "images", label: "secImages" },
];

const RELEASE_DATE = /^\d{4}(-\d{2}(-\d{2})?)?$/;

/** Changes a game, failing like the other Save steps. */
async function patch(gameId: string, update: Parameters<typeof updateGame>[1]) {
  const failed = await updateGame(gameId, update);
  if (failed) throw new Error(failed);
}

/** The launch of a copy that the list holds with all its data (the list's entries don't). */
function listedAction(copyId: string): PlayAction | null {
  const listed = store.games().find((g) => g.id === copyId);
  return listed && isFullGame(listed) ? listed.playAction : null;
}

/** The metadata fields and number texts as one string, to see whether anything was changed. */
const snapshotOf = (meta: GameMetadata | null, texts: Record<string, string>) =>
  JSON.stringify([meta, texts]);

/**
 * The Edit game dialog: every metadata field (edits are kept through refreshes), links, launch
 * profiles, playtime tracking and images, in sections listed on the left; games added by hand
 * also have Setup (their executable and the store or IGDB game their details come from).
 * Everything is a draft until Save. With `isNew` it is Add game: `game` is a stand-in
 * ([`newGame`]) and Save adds the game, then applies the rest to it.
 */
export function EditGameDialog(props: {
  game: Game;
  onClose: () => void;
  /** Add game: the game is created on Save. */
  isNew?: boolean;
  /** Section to show first. */
  section?: Section;
  /** Dialog title (default "Edit game"). */
  title?: string;
  /** Called with the saved game after Save, before `onClose`. */
  onSaved?: (game: Game) => void;
  /** The Save button's label (default "Save"). */
  saveLabel?: string;
}) {
  const isNew = props.isNew === true;
  const game = () => props.game;
  const id = props.game.id;
  const [section, setSection] = createSignal<Section>(props.section ?? "general");
  // Setup only for games added by hand (their metadata link is part of it), Metadata for the
  // other games (they can only pick their IGDB game); scripts belong to a game that exists in
  // the library.
  const sections = () =>
    SECTIONS.filter(
      (entry) =>
        (entry.id !== "setup" || game().source === "manual") &&
        (entry.id !== "metadata" || game().source !== "manual") &&
        (entry.id !== "scripts" || !isNew),
    );
  // Asked again when the shown metadata changes (e.g. a linked game's details arrive).
  const [loadedInfo] = createResource(
    () =>
      isNew
        ? false
        : JSON.stringify([
            game().fieldSources,
            game().description,
            game().genres,
            game().releaseDate,
          ]),
    () => api.gameEditInfo(id),
  );
  // The game's scripts (own and applying), for the Scripts tab and its count.
  const [gameScripts, { refetch: reloadScripts }] = createResource(
    () => (isNew ? false : store.scriptsRevision()),
    () =>
      Promise.resolve()
        .then(() => api.gameScripts(id))
        .catch(() => null),
  );
  const blankInfo = newGameInfo();
  const info = (): GameEditInfo | undefined => (isNew ? blankInfo : loadedInfo());

  // Setup: the store or IGDB game the details come from (undefined: unchanged).
  const [metadataLink, setMetadataLink] = createSignal<MetadataLink | null | undefined>(undefined);
  const currentLink = () => {
    const chosen = metadataLink();
    return chosen === undefined ? (info()?.metadataLink ?? null) : chosen;
  };
  const linkChanged = () => {
    const chosen = metadataLink();
    if (chosen === undefined) return false;
    const saved = info()?.metadataLink ?? null;
    return JSON.stringify(chosen) !== JSON.stringify(saved);
  };
  // Launches of manual copies (the Setup fields and their own launch profile), by copy id.
  const [actions, setActions] = createSignal<ReadonlyMap<string, PlayAction>>(new Map());
  const copyAction = (copyId: string): PlayAction | null => {
    const changed = actions().get(copyId);
    if (changed) return changed;
    if (copyId === id) return game().playAction;
    return listedAction(copyId);
  };
  const setCopyAction = (copyId: string, action: PlayAction) =>
    setActions((all) => new Map(all).set(copyId, action));
  const setupAction = () => copyAction(id) ?? fileAction("", "", "");
  function changeSetup(change: Partial<PlayAction>) {
    setCopyAction(id, { ...setupAction(), ...change });
  }
  // Add game: the name follows the executable until the user types one.
  const [nameTouched, setNameTouched] = createSignal(!isNew);
  const [programs, setPrograms] = createSignal(false);
  function proposeName(value: string) {
    if (!nameTouched()) setName(value);
  }
  function useProgram(program: InstalledProgram) {
    setPrograms(false);
    setCopyAction(id, fileAction(program.executable, program.args ?? "", program.workingDir ?? ""));
    proposeName(program.name);
  }

  const [profiles, setProfiles] = createSignal<LaunchProfiles | undefined>(
    isNew ? newGameProfiles(trSetup("executableProfile")) : undefined,
  );
  const [profilesChanged, setProfilesChanged] = createSignal(false);
  onSettled(() => {
    if (isNew) return;
    Promise.resolve()
      .then(() => api.launchProfiles(id))
      .then((loaded) => {
        if (!profilesChanged()) setProfiles(loaded);
      })
      .catch(() => undefined);
  });
  function changeProfiles(next: LaunchProfiles) {
    setProfiles(next);
    setProfilesChanged(true);
  }
  // Tools: a draft saved with the rest.
  const [tools, setTools] = createSignal<GameTool[] | undefined>(isNew ? [] : undefined);
  const [toolsChanged, setToolsChanged] = createSignal(false);
  onSettled(() => {
    if (isNew) return;
    Promise.resolve()
      .then(() => api.gameTools(id))
      .then((loaded) => {
        if (!toolsChanged()) setTools(loaded ?? []);
      })
      .catch(() => setTools([]));
  });
  function changeTools(next: GameTool[]) {
    setTools(next);
    setToolsChanged(true);
  }
  // Images waiting for Save.
  const [imageDrafts, setImageDrafts] = createSignal<ImageDrafts>(new Map());
  const setImageDraft = (slot: ImageSlot, value: string | null) =>
    setImageDrafts((all) => new Map(all).set(slot, value));

  // Drafts.
  const [name, setName] = createSignal(props.game.name);
  const [sortingName, setSortingName] = createSignal<string | null>(null);
  const [metadataName, setMetadataName] = createSignal<string | null>(null);
  // Time played as typed: whole hours and minutes.
  const startPlaytime = playtimeParts(props.game.playtimeSeconds);
  const [playHours, setPlayHours] = createSignal(startPlaytime.hours);
  const [playMinutes, setPlayMinutes] = createSignal(startPlaytime.minutes);
  const playtimeSeconds = () => parsePlaytime(playHours(), playMinutes());
  const playtimeChanged = () => {
    const seconds = playtimeSeconds();
    // Seconds below a minute aren't shown, so an untouched field keeps them.
    return (
      seconds !== null && Math.floor(seconds / 60) !== Math.floor(props.game.playtimeSeconds / 60)
    );
  };
  const [values, setValues] = createSignal<GameMetadata | null>(null);
  const [edited, setEdited] = createSignal<ReadonlySet<MetadataField>>(new Set());
  const [ownLinks, setOwnLinks] = createSignal<GameLink[]>([]);
  const [hidden, setHidden] = createSignal<string[]>([]);
  const [completion, setCompletion] = createSignal(props.game.completionStatus);
  const [kind, setKind] = createSignal(props.game.kind);
  const [score, setScore] = createSignal<number | null>(props.game.userScore);
  const [notes, setNotes] = createSignal(props.game.notes ?? "");
  const [categoryNames, setCategoryNames] = createSignal(
    props.game.categories
      .map((cid) => store.categories().find((c) => c.id === cid)?.name)
      .filter((n): n is string => n !== undefined),
  );
  const startCategories = categoryNames().join("\n");
  const [detectLaunches, setDetectLaunches] = createSignal(props.game.detectLaunches);
  const [ignored, setIgnored] = createSignal(props.game.ignoredProcesses.join("\n"));
  // Number fields as typed.
  const [numbers, setNumbers] = createSignal<Record<string, string>>({});
  const [newLink, setNewLink] = createSignal({ name: "", url: "" });
  const [editingLink, setEditingLink] = createSignal<number | null>(null);

  const [picker, setPicker] = createSignal<ImageSlot | null>(null);
  const [error, setError] = createSignal<string | null>(null);
  const [saving, setSaving] = createSignal(false);

  // Start the drafts once the edit info arrives, and again when newer info arrives while the
  // user changed nothing (metadata of a game just added or linked).
  let base: GameEditInfo | undefined;
  const untouched = (prev: GameEditInfo) =>
    [...edited()].toSorted().join() === prev.edits.edited.toSorted().join() &&
    ownLinks() === prev.edits.meta.links &&
    hidden() === prev.edits.hiddenLinks &&
    sortingName() === prev.sortingName &&
    metadataName() === prev.metadataName;
  createEffect(info, (loaded) => {
    if (!loaded || loaded === base) return;
    if (base !== undefined && !untouched(base)) return;
    base = loaded;
    startDrafts(loaded);
  });
  const ready = () => info() !== undefined && values() !== null;

  // The metadata fields and number texts as the drafts started with them.
  let startSnapshot = "";
  const snapshot = () => snapshotOf(values(), numbers());

  /** Whether anything differs from what the dialog opened with (asked before Esc discards it). */
  const dirty = (): boolean => {
    if (saving()) return false;
    const g = props.game;
    return (
      name() !== g.name ||
      kind() !== g.kind ||
      completion() !== g.completionStatus ||
      score() !== g.userScore ||
      notes() !== (g.notes ?? "") ||
      playtimeChanged() ||
      detectLaunches() !== g.detectLaunches ||
      ignored() !== g.ignoredProcesses.join("\n") ||
      categoryNames().join("\n") !== startCategories ||
      actions().size > 0 ||
      linkChanged() ||
      profilesChanged() ||
      toolsChanged() ||
      imageDrafts().size > 0 ||
      (base !== undefined && !untouched(base)) ||
      (startSnapshot !== "" && snapshot() !== startSnapshot)
    );
  };

  function startDrafts(loaded: GameEditInfo) {
    const start = startValues(loaded);
    {
      setValues(start);
      setEdited(new Set(loaded.edits.edited));
      setOwnLinks(loaded.edits.meta.links);
      setHidden(loaded.edits.hiddenLinks);
      setSortingName(loaded.sortingName);
      setMetadataName(loaded.metadataName);
      const startNumbers = {
        criticScore: start.criticScore ? String(start.criticScore.value) : "",
        communityScore: start.communityScore ? String(start.communityScore.value) : "",
        ttbMain: hoursText(start.timeToBeat?.main),
        ttbExtra: hoursText(start.timeToBeat?.extra),
        ttbComplete: hoursText(start.timeToBeat?.complete),
        installSize: gigabytesText(start.installSize),
      };
      setNumbers(startNumbers);
      startSnapshot = snapshotOf(start, startNumbers);
      for (const f of LIST_FIELDS) void store.loadValues(f.values);
    }
  }

  function setField<K extends MetadataField>(field: K, value: GameMetadata[K]) {
    setValues((current) => (current ? { ...current, [field]: value } : current));
    setEdited((current) => new Set([...current, field]));
  }

  const setNumber = (key: string, text: string) => setNumbers((n) => ({ ...n, [key]: text }));

  function resetField(field: MetadataField) {
    const loaded = info();
    const current = values();
    if (!loaded || !current) return;
    const next = { ...current };
    copyField(field, loaded.automatic, next);
    setValues(next);
    setEdited((all) => new Set([...all].filter((f) => f !== field)));
    const auto = loaded.automatic;
    const set = setNumber;
    if (field === "criticScore")
      set("criticScore", auto.criticScore ? String(auto.criticScore.value) : "");
    if (field === "communityScore")
      set("communityScore", auto.communityScore ? String(auto.communityScore.value) : "");
    if (field === "installSize") set("installSize", gigabytesText(auto.installSize));
    if (field === "timeToBeat") {
      set("ttbMain", hoursText(auto.timeToBeat?.main));
      set("ttbExtra", hoursText(auto.timeToBeat?.extra));
      set("ttbComplete", hoursText(auto.timeToBeat?.complete));
    }
  }

  const isEdited = (field: MetadataField) => edited().has(field);
  const metadata: MetadataDraft = {
    info,
    values,
    isEdited,
    setField,
    resetField,
    numbers,
    typeNumber: (key, text, field) => {
      setNumbers((n) => ({ ...n, [key]: text }));
      setEdited((all) => new Set([...all, field]));
    },
  };

  /** Reads the number fields into the draft; returns an error message for bad input. */
  function readNumbers(): string | null {
    const n = numbers();
    const current = values();
    if (!current) return null;
    const scoreOf = (key: "criticScore" | "communityScore", title: string) => {
      if (!isEdited(key)) return null;
      const value = parseScore(n[key] ?? "");
      if (value === undefined) return tr("scoreError", { title });
      const old = current[key];
      setField(key, value === null ? null : { value, source: old?.source ?? "Your score" });
      return null;
    };
    const failed =
      scoreOf("criticScore", tr("criticScore")) ?? scoreOf("communityScore", tr("communityScore"));
    if (failed) return failed;
    if (isEdited("timeToBeat")) {
      const main = parseHours(n.ttbMain ?? "");
      const extra = parseHours(n.ttbExtra ?? "");
      const complete = parseHours(n.ttbComplete ?? "");
      if (main === undefined || extra === undefined || complete === undefined) {
        return tr("ttbError");
      }
      const empty = main === null && extra === null && complete === null;
      setField("timeToBeat", empty ? null : { main, extra, complete });
    }
    if (isEdited("installSize")) {
      const size = parseGigabytes(n.installSize ?? "");
      if (size === undefined) return tr("sizeError");
      setField("installSize", size);
    }
    const date = current.releaseDate?.trim() ?? "";
    if (isEdited("releaseDate") && date !== "" && !RELEASE_DATE.test(date)) {
      return tr("dateError");
    }
    return null;
  }

  /** Changes plain fields of a game row; throws the error message. */
  /** Add game: creates the game from the Setup fields; returns its id. */
  async function create(gameName: string): Promise<string> {
    const action = cleanAction(setupAction());
    const created = await api.addManualGame({
      name: gameName,
      executable: action.target,
      args: action.args,
      workingDir: action.workingDir,
      coverImage: null,
    });
    return created.id;
  }

  /** Set by "Save and open": Settings › Scripts opens once the save went through. */
  let openSettingsAfter = false;

  async function save() {
    const trimmed = name().trim();
    if (isNew && setupAction().target.trim() === "") {
      setSection("setup");
      setError(trSetup("exeRequired"));
      return;
    }
    if (trimmed === "") {
      setSection(isNew ? "setup" : "general");
      setError(tr("nameError"));
      return;
    }
    if (playtimeSeconds() === null) {
      setSection("general");
      setError(tr("playtimeError"));
      return;
    }
    const failedInput = readNumbers();
    // `values()` below includes what the number fields said.
    flush();
    if (failedInput) {
      setError(failedInput);
      return;
    }
    setError(null);
    setSaving(true);
    try {
      const gameId = isNew ? await create(trimmed) : id;
      // The draft's ids (Add game's stand-in) become the new game's.
      const real = (draftId: string) => (draftId === id ? gameId : draftId);
      const current = values();
      const steps: (() => Promise<unknown>)[] = [];
      if (!isNew && trimmed !== props.game.name) {
        steps.push(() => patch(gameId, { name: trimmed }));
      }
      if (!isNew) {
        for (const [copyId, typed] of actions()) {
          const action = cleanAction(typed);
          const before = copyId === id ? props.game.playAction : listedAction(copyId);
          if (!sameAction(action, before)) {
            steps.push(() => patch(copyId, { playAction: action }));
          }
        }
      }
      if (linkChanged() || (isNew && currentLink() !== null)) {
        steps.push(() => api.setMetadataLink(gameId, currentLink()));
      }
      if (kind() !== props.game.kind) steps.push(() => patch(gameId, { kind: kind() }));
      if (
        detectLaunches() !== props.game.detectLaunches ||
        ignoredList().join("\n") !== props.game.ignoredProcesses.join("\n")
      ) {
        steps.push(() =>
          patch(gameId, { detectLaunches: detectLaunches(), ignoredProcesses: ignoredList() }),
        );
      }
      if (current) {
        const date = current.releaseDate?.trim() ?? "";
        const meta = {
          ...current,
          releaseDate: date === "" ? null : date,
          version: current.version?.trim() || null,
          manual: current.manual?.trim() || null,
        };
        const edits = {
          edits: buildEdits(meta, edited(), ownLinks(), hidden()),
          sortingName: sortingName(),
          userScore: score(),
          notes: notes(),
          metadataName: metadataName(),
          playtimeSeconds: playtimeChanged() ? playtimeSeconds() : null,
        };
        const nothing =
          edits.edits.edited.length === 0 &&
          ownLinks().length === 0 &&
          sortingName() === null &&
          metadataName() === null &&
          edits.playtimeSeconds === null &&
          score() === null &&
          notes().trim() === "";
        if (!isNew || !nothing) steps.push(() => api.saveGameEdits(gameId, edits));
        // Metadata and images are looked up again under the new name.
        if ((info()?.metadataName ?? null) !== (metadataName()?.trim() || null)) {
          steps.push(() => refreshMetadata(gameId));
        }
      }
      if (kind() === "game" && completion() !== props.game.completionStatus) {
        steps.push(() => store.setCompletionStatus([gameId], completion()));
      }
      const wanted = await categoryIds();
      if (wanted.toSorted().join() !== props.game.categories.toSorted().join()) {
        steps.push(() => store.setGameCategories(gameId, wanted));
      }
      for (const [slot, value] of imageDrafts()) {
        steps.push(() =>
          value === null
            ? api.removeUserImage(gameId, slot)
            : api.setUserImage(gameId, slot, value),
        );
      }
      const draftProfiles = profiles();
      if (profilesChanged() && draftProfiles) {
        steps.push(() => api.replaceLaunchProfiles(gameId, profilesDraft(draftProfiles, real)));
      }
      const draftTools = tools();
      if (toolsChanged() && draftTools) {
        steps.push(() => api.replaceGameTools(gameId, draftTools));
      }
      // In order: a failing step stops the rest.
      await steps
        .reduce<Promise<unknown>>((previous, step) => previous.then(step), Promise.resolve())
        .catch((failure: unknown) => {
          // Add game: the game exists now, so the dialog can't stay open as a new one.
          if (isNew) store.pushToast("error", errorMessage(failure));
          else throw failure;
        });
      if (isNew) await store.refresh();
      const saved = await api.getGame(gameId);
      store.upsertGame(saved);
      props.onSaved?.(saved);
      props.onClose();
      if (openSettingsAfter) store.showSettingsSection("scripts");
    } catch (failure) {
      openSettingsAfter = false;
      setError(errorMessage(failure));
    } finally {
      setSaving(false);
    }
  }

  const ignoredList = () =>
    ignored()
      .split("\n")
      .map((line) => line.trim())
      .filter((line) => line !== "");

  /** The chosen categories as ids; new names become new categories. */
  async function categoryIds(): Promise<string[]> {
    const found = await Promise.all(
      categoryNames().map(async (categoryName) => {
        const key = categoryName.toLocaleLowerCase();
        const known = store.categories().find((c) => c.name.toLocaleLowerCase() === key);
        return known ?? (await store.createCategory(categoryName));
      }),
    );
    return found.flatMap((category) => (category ? [category.id] : []));
  }

  async function chooseFile(slot: ImageSlot) {
    const path = await pickGameImage(slot === "icon");
    if (path !== null) setImageDraft(slot, path);
  }

  const pathOf = (slot: ImageSlot) =>
    ({
      cover: game().coverPath,
      background: game().backgroundPath,
      logo: game().logoPath,
      icon: game().iconPath,
    })[slot];
  /** Whether the image is (or will be on Save) one the user chose. */
  const userImage = (slot: ImageSlot) => {
    const draft = imageDrafts();
    if (draft.has(slot)) return draft.get(slot) !== null || slot !== "icon";
    return info()?.userImages[slot] ?? false;
  };

  const [askOpen, setAskOpen] = createSignal(false);
  /** Open in Settings: closes the dialog first, asking when there are unsaved changes. */
  function openSettings() {
    if (dirty()) {
      setAskOpen(true);
      return;
    }
    props.onClose();
    store.showSettingsSection("scripts");
  }

  const sectionCount = (s: Section): string | null => {
    if (s === "general" || s === "details") {
      const count = editedCount(SECTION_FIELDS[s], edited());
      return count > 0 ? tr("edited", { count }) : null;
    }
    if (s === "scripts") {
      const count = gameScripts()?.own.length ?? 0;
      return count > 0 ? String(count) : null;
    }
    if (s === "launch") {
      const count = profiles()?.profiles.length ?? 0;
      return count > 1 ? String(count) : null;
    }
    return null;
  };

  const links = () => {
    const loaded = info();
    if (!loaded) return [];
    return loaded.links.filter((l) => l.source !== "user");
  };
  const isHidden = (url: string) => hidden().includes(url);

  function addLink(event: SubmitEvent) {
    event.preventDefault();
    event.stopPropagation();
    const link = newLink();
    if (link.url.trim() === "") return;
    const index = editingLink();
    if (index === null) setOwnLinks((all) => [...all, { name: link.name, url: link.url }]);
    else setOwnLinks((all) => all.map((l, i) => (i === index ? { ...link } : l)));
    setNewLink({ name: "", url: "" });
    setEditingLink(null);
  }

  return (
    <Modal
      title={props.title ?? tr("editGame")}
      wide
      onClose={() => props.onClose()}
      dirty={dirty}
      onSave={() => void save()}
    >
      <div class="edit-game">
        <div class="edit-game__main">
          <nav class="edit-game__nav" aria-label={tr("sections")}>
            <For each={sections()}>
              {(entry) => (
                <button
                  type="button"
                  class="edit-game__tab"
                  aria-current={section() === entry.id ? "page" : undefined}
                  onClick={() => setSection(entry.id)}
                >
                  {tr(entry.label)}
                  <Show when={sectionCount(entry.id)}>
                    <small>{sectionCount(entry.id)}</small>
                  </Show>
                </button>
              )}
            </For>
          </nav>
          <div class="edit-game__pane">
            <Switch>
              <Match when={section() === "setup"}>
                <SetupSection
                  isNew={isNew}
                  action={setupAction()}
                  onChange={changeSetup}
                  name={name()}
                  onNameInput={(value) => {
                    setNameTouched(true);
                    setName(value);
                  }}
                  onProposeName={proposeName}
                  onShowPrograms={() => setPrograms(true)}
                  link={currentLink()}
                  linkPending={isNew || linkChanged()}
                  onLinkChange={setMetadataLink}
                />
              </Match>
              <Match when={section() === "metadata"}>
                <MetadataSection
                  name={name()}
                  link={currentLink()}
                  pending={linkChanged()}
                  onChange={setMetadataLink}
                />
              </Match>
              <Match when={section() === "launch"}>
                <EditLaunchSection
                  game={game()}
                  profiles={profiles()}
                  onChange={changeProfiles}
                  copyAction={copyAction}
                  onCopyAction={setCopyAction}
                  tools={tools()}
                  onToolsChange={changeTools}
                />
              </Match>
              <Match when={section() === "tracking"}>
                <TrackingSection
                  detectLaunches={detectLaunches()}
                  onDetectLaunches={setDetectLaunches}
                  ignored={ignored()}
                  onIgnored={setIgnored}
                />
              </Match>
              <Match when={section() === "scripts"}>
                <ScriptsTab
                  game={game()}
                  scripts={gameScripts()}
                  reload={() => void reloadScripts()}
                  onOpenSettings={openSettings}
                />
              </Match>
              <Match when={section() === "images"}>
                <ImagesSection
                  game={game()}
                  drafts={imageDrafts()}
                  userImage={userImage}
                  onChoose={(slot) => void chooseFile(slot)}
                  onPick={setPicker}
                  onRemove={(slot) => setImageDraft(slot, null)}
                />
              </Match>
              <Match when={!ready()}>
                <p class="muted">{tr("loading")}</p>
              </Match>
              <Match when={section() === "general"}>
                <GeneralSection
                  draft={metadata}
                  name={name()}
                  onName={setName}
                  sortingName={sortingName()}
                  onSortingName={setSortingName}
                  metadataName={metadataName()}
                  onMetadataName={setMetadataName}
                  kind={kind()}
                  onKind={setKind}
                  completion={completion()}
                  onCompletion={setCompletion}
                  score={score()}
                  onScore={setScore}
                  playHours={playHours()}
                  onPlayHours={setPlayHours}
                  playMinutes={playMinutes()}
                  onPlayMinutes={setPlayMinutes}
                  playtimeValid={playtimeSeconds() !== null}
                  categoryNames={categoryNames()}
                  onCategoryNames={setCategoryNames}
                  notes={notes()}
                  onNotes={setNotes}
                />
              </Match>
              <Match when={section() === "details"}>
                <DetailsSection draft={metadata} />
              </Match>
              <Match when={section() === "links"}>
                <LinksSection
                  ownLinks={ownLinks()}
                  onEditOwn={(index, link) => {
                    setEditingLink(index);
                    setNewLink({ name: link.name, url: link.url });
                  }}
                  onRemoveOwn={(index) => setOwnLinks((all) => all.filter((_, i) => i !== index))}
                  links={links()}
                  isHidden={isHidden}
                  onToggleHidden={(url) =>
                    setHidden((all) =>
                      isHidden(url) ? all.filter((u) => u !== url) : [...all, url],
                    )
                  }
                  newLink={newLink()}
                  onNewLink={setNewLink}
                  editing={editingLink()}
                  onSubmit={addLink}
                />
              </Match>
            </Switch>
          </div>
        </div>
        <Show when={error()}>
          <p class="error-text edit-game__error" role="alert">
            {error()}
          </p>
        </Show>
        <div class="edit-game__footer">
          <Show when={!isNew} fallback={<span />}>
            <button
              type="button"
              class="btn btn--ghost"
              onClick={() =>
                void refreshMetadata(id).then((failure) =>
                  failure ? setError(failure) : store.pushToast("info", tr("refreshing")),
                )
              }
            >
              {tr("refreshMetadata")}
            </button>
          </Show>
          <span class="edit-game__buttons">
            <button type="button" class="btn" onClick={() => props.onClose()}>
              {tr("cancel")}
            </button>
            <button
              type="button"
              class="btn btn--primary"
              disabled={saving() || !ready()}
              onClick={() => void save()}
            >
              {props.saveLabel ?? tr("save")}
            </button>
          </span>
        </div>
      </div>
      <Show when={picker()}>
        {(slot) => (
          <Portal>
            {/* Outside the dialog, so its focus trap doesn't fight the picker's. */}
            <ImagePicker
              gameId={isNew ? null : id}
              gameName={name() || game().name}
              slot={slot()}
              current={imageDrafts().get(slot()) ?? urlOf(game(), slot()) ?? pathOf(slot())}
              onClose={() => setPicker(null)}
              onPick={(url) => {
                setImageDraft(slot(), url);
                setPicker(null);
              }}
            />
          </Portal>
        )}
      </Show>
      <Show when={askOpen()}>
        <Portal>
          {/* Outside the dialog, so its focus trap doesn't fight the prompt's. */}
          <Modal title={trScripts("openUnsavedTitle")} narrow onClose={() => setAskOpen(false)}>
            <p class="confirm__message">{trScripts("openUnsavedMessage")}</p>
            <div class="form__actions">
              <button type="button" class="btn" onClick={() => setAskOpen(false)}>
                {trScripts("cancel")}
              </button>
              <button
                type="button"
                class="btn btn--danger"
                onClick={() => {
                  setAskOpen(false);
                  props.onClose();
                  store.showSettingsSection("scripts");
                }}
              >
                {trScripts("discardAndOpen")}
              </button>
              <button
                type="button"
                class="btn btn--primary"
                data-autofocus
                onClick={() => {
                  setAskOpen(false);
                  openSettingsAfter = true;
                  void save();
                }}
              >
                {trScripts("saveAndOpen")}
              </button>
            </div>
          </Modal>
        </Portal>
      </Show>
      <Show when={programs()}>
        <Portal>
          <ProgramPicker onClose={() => setPrograms(false)} onPick={useProgram} />
        </Portal>
      </Show>
    </Modal>
  );
}
