import { createEffect, createSignal, onCleanup, onSettled, Show } from "solid-js";
import type { CssEditorHandle } from "../lib/cssEditor";

/**
 * The editor of a theme's custom CSS: CodeMirror 6 with line numbers, the Tab key, CSS syntax
 * highlighting and completion. CodeMirror loads on demand; until it has (or if it can't) a plain
 * text area with the same text stands in.
 */
export function CssEditor(props: {
  value: string;
  onChange: (text: string) => void;
  label: string;
  placeholder?: string;
}) {
  let host: HTMLDivElement | undefined;
  const [engine, setEngine] = createSignal<CssEditorHandle | null>(null);
  let disposed = false;

  onSettled(() => {
    void import("../lib/cssEditor")
      .then((module) => {
        if (disposed || !host) return;
        setEngine(
          module.createCssEditor({
            parent: host,
            doc: props.value,
            label: props.label,
            placeholder: props.placeholder,
            onChange: (text) => props.onChange(text),
          }),
        );
      })
      .catch(() => undefined);
  });
  onCleanup(() => {
    disposed = true;
    engine()?.destroy();
  });

  createEffect(
    () => [engine(), props.value] as const,
    ([editor, value]) => {
      editor?.setDoc(value);
    },
  );

  return (
    <div class="css-editor">
      <div ref={(el) => (host = el)} class="css-editor__host" hidden={engine() === null} />
      <Show when={engine() === null}>
        <textarea
          class="input css-editor__fallback"
          aria-label={props.label}
          placeholder={props.placeholder}
          spellcheck="false"
          value={props.value}
          onInput={(event) => props.onChange(event.currentTarget.value)}
        />
      </Show>
    </div>
  );
}
