// The CodeMirror 6 setup of the theme editor's custom CSS. Loaded on demand by
// components/CssEditor.tsx; the colors and the shared look come from lib/codeMirror.ts.
import { autocompletion, closeBrackets, closeBracketsKeymap } from "@codemirror/autocomplete";
import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { css } from "@codemirror/lang-css";
import {
  bracketMatching,
  HighlightStyle,
  indentOnInput,
  syntaxHighlighting,
} from "@codemirror/language";
import { EditorState } from "@codemirror/state";
import {
  EditorView,
  highlightActiveLine,
  highlightActiveLineGutter,
  keymap,
  lineNumbers,
  placeholder as placeholderText,
} from "@codemirror/view";
import { tags } from "@lezer/highlight";
import { editorHighlight, editorTheme } from "./codeMirror";

/** What CSS adds to the shared colors: properties, selectors, units and variables. */
const cssHighlight = HighlightStyle.define([
  { tag: [tags.propertyName], color: "var(--qk-color-play)" },
  { tag: [tags.tagName, tags.className, tags.labelName], color: "var(--qk-color-accent)" },
  { tag: [tags.unit, tags.color], color: "var(--qk-color-warn)" },
  { tag: [tags.atom, tags.keyword], color: "var(--qk-color-accent)" },
  { tag: [tags.variableName], color: "var(--qk-color-play)" },
]);

const lookTheme = EditorView.theme({
  "&": { height: "100%" },
  ".cm-scroller": { overflow: "auto" },
  ".cm-activeLine, .cm-activeLineGutter": { backgroundColor: "var(--qk-color-surface-hover)" },
  ".cm-gutters": { borderRight: "1px solid var(--qk-color-border)" },
  ".cm-lineNumbers .cm-gutterElement": { padding: "0 var(--qk-space-2)" },
});

export interface CssEditorOptions {
  parent: HTMLElement;
  doc: string;
  label: string;
  placeholder?: string;
  onChange: (text: string) => void;
}

export interface CssEditorHandle {
  setDoc: (text: string) => void;
  focus: () => void;
  destroy: () => void;
}

export function createCssEditor(options: CssEditorOptions): CssEditorHandle {
  const view = new EditorView({
    parent: options.parent,
    state: EditorState.create({
      doc: options.doc,
      extensions: [
        lineNumbers(),
        highlightActiveLineGutter(),
        highlightActiveLine(),
        history(),
        closeBrackets(),
        bracketMatching(),
        indentOnInput(),
        // Tab indents instead of leaving the field; Escape then Tab leaves it (CodeMirror's rule).
        keymap.of([...closeBracketsKeymap, ...defaultKeymap, ...historyKeymap, indentWithTab]),
        css(),
        syntaxHighlighting(editorHighlight),
        syntaxHighlighting(cssHighlight),
        editorTheme,
        lookTheme,
        autocompletion(),
        EditorView.contentAttributes.of({ "aria-label": options.label }),
        ...(options.placeholder ? [placeholderText(options.placeholder)] : []),
        EditorView.updateListener.of((update) => {
          if (update.docChanged) options.onChange(update.state.doc.toString());
        }),
      ],
    }),
  });

  return {
    setDoc(text) {
      if (text === view.state.doc.toString()) return;
      view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: text } });
    },
    focus: () => view.focus(),
    destroy: () => view.destroy(),
  };
}
