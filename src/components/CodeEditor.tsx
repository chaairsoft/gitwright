import { useEffect, useRef } from "react";
import { Compartment, EditorState, Prec, type Extension } from "@codemirror/state";
import {
  EditorView,
  crosshairCursor,
  drawSelection,
  dropCursor,
  highlightActiveLine,
  highlightActiveLineGutter,
  keymap,
  lineNumbers,
  rectangularSelection,
} from "@codemirror/view";
import {
  defaultKeymap,
  history,
  historyKeymap,
  indentWithTab,
} from "@codemirror/commands";
import {
  HighlightStyle,
  bracketMatching,
  foldGutter,
  foldKeymap,
  indentOnInput,
  syntaxHighlighting,
} from "@codemirror/language";
import { highlightSelectionMatches, searchKeymap } from "@codemirror/search";
import {
  autocompletion,
  closeBrackets,
  closeBracketsKeymap,
  completionKeymap,
} from "@codemirror/autocomplete";
import { tags as t } from "@lezer/highlight";
import { usePrefs } from "@/lib/prefs";

/**
 * CodeMirror is loaded for every language up front only as a dynamic import:
 * opening a Markdown file must not download the Rust grammar.
 */
async function languageFor(path: string): Promise<Extension> {
  const ext = path.toLowerCase().split(".").pop() ?? "";
  switch (ext) {
    case "js":
    case "jsx":
    case "mjs":
    case "cjs": {
      const { javascript } = await import("@codemirror/lang-javascript");
      return javascript({ jsx: true });
    }
    case "ts":
    case "tsx": {
      const { javascript } = await import("@codemirror/lang-javascript");
      return javascript({ jsx: true, typescript: true });
    }
    case "json": {
      const { json } = await import("@codemirror/lang-json");
      return json();
    }
    case "md":
    case "markdown": {
      const { markdown } = await import("@codemirror/lang-markdown");
      return markdown();
    }
    case "html":
    case "htm": {
      const { html } = await import("@codemirror/lang-html");
      return html();
    }
    case "css": {
      const { css } = await import("@codemirror/lang-css");
      return css();
    }
    case "rs": {
      const { rust } = await import("@codemirror/lang-rust");
      return rust();
    }
    case "py": {
      const { python } = await import("@codemirror/lang-python");
      return python();
    }
    case "yml":
    case "yaml": {
      const { yaml } = await import("@codemirror/lang-yaml");
      return yaml();
    }
    default:
      return [];
  }
}

const lightHighlight = HighlightStyle.define([
  { tag: [t.keyword, t.modifier, t.operatorKeyword], color: "#7c3aed" },
  { tag: [t.string, t.special(t.string), t.regexp], color: "#15803d" },
  {
    tag: [t.comment, t.lineComment, t.blockComment, t.docComment],
    color: "#71717a",
    fontStyle: "italic",
  },
  { tag: [t.number, t.bool, t.null, t.atom], color: "#b45309" },
  {
    tag: [t.function(t.variableName), t.function(t.propertyName)],
    color: "#1d4ed8",
  },
  { tag: [t.typeName, t.className, t.namespace], color: "#0e7490" },
  { tag: [t.propertyName, t.attributeName], color: "#a21caf" },
  { tag: [t.tagName, t.angleBracket], color: "#b91c1c" },
  { tag: [t.variableName, t.definition(t.variableName)], color: "#18181b" },
  { tag: [t.heading, t.strong], color: "#18181b", fontWeight: "600" },
  { tag: [t.emphasis], fontStyle: "italic" },
  { tag: [t.link, t.url], color: "#1d4ed8", textDecoration: "underline" },
]);

const darkHighlight = HighlightStyle.define([
  { tag: [t.keyword, t.modifier, t.operatorKeyword], color: "#c4a7ff" },
  { tag: [t.string, t.special(t.string), t.regexp], color: "#86efac" },
  {
    tag: [t.comment, t.lineComment, t.blockComment, t.docComment],
    color: "#a1a1aa",
    fontStyle: "italic",
  },
  { tag: [t.number, t.bool, t.null, t.atom], color: "#fcd34d" },
  {
    tag: [t.function(t.variableName), t.function(t.propertyName)],
    color: "#93c5fd",
  },
  { tag: [t.typeName, t.className, t.namespace], color: "#67e8f9" },
  { tag: [t.propertyName, t.attributeName], color: "#f0abfc" },
  { tag: [t.tagName, t.angleBracket], color: "#fca5a5" },
  { tag: [t.variableName, t.definition(t.variableName)], color: "#e4e4e7" },
  { tag: [t.heading, t.strong], color: "#fafafa", fontWeight: "600" },
  { tag: [t.emphasis], fontStyle: "italic" },
  { tag: [t.link, t.url], color: "#93c5fd", textDecoration: "underline" },
]);

function themeFor(dark: boolean): Extension {
  return [
    EditorView.theme(
      {
        "&": {
          height: "100%",
          backgroundColor: "transparent",
          color: "inherit",
          fontSize: "12px",
        },
        "&.cm-focused": { outline: "none" },
        ".cm-scroller": {
          fontFamily: "var(--font-mono)",
          lineHeight: "1.7",
        },
        ".cm-content": { padding: "8px 0" },
        ".cm-gutters": {
          backgroundColor: "transparent",
          border: "none",
          color: dark ? "#7f7f88" : "#a1a1aa",
        },
        ".cm-activeLine": {
          backgroundColor: dark ? "rgba(255,255,255,0.04)" : "rgba(0,0,0,0.03)",
        },
        ".cm-activeLineGutter": { backgroundColor: "transparent" },
        ".cm-selectionBackground": {
          backgroundColor: dark ? "rgba(124,92,242,0.30)" : "rgba(124,92,242,0.18)",
        },
        "&.cm-focused .cm-selectionBackground": {
          backgroundColor: dark ? "rgba(124,92,242,0.38)" : "rgba(124,92,242,0.24)",
        },
        ".cm-cursor": {
          borderLeftColor: dark ? "#e4e4e7" : "#18181b",
        },
        ".cm-panels": {
          backgroundColor: dark ? "#101012" : "#fafafa",
          color: "inherit",
        },
        ".cm-panels.cm-panels-bottom": { borderTop: "1px solid rgba(128,128,128,0.2)" },
        ".cm-searchMatch": {
          backgroundColor: dark ? "rgba(250,204,21,0.22)" : "rgba(250,204,21,0.35)",
        },
        ".cm-searchMatch.cm-searchMatch-selected": {
          backgroundColor: "rgba(124,92,242,0.35)",
        },
        ".cm-matchingBracket, &.cm-focused .cm-matchingBracket": {
          backgroundColor: "rgba(124,92,242,0.22)",
          outline: "none",
        },
      },
      { dark },
    ),
    syntaxHighlighting(dark ? darkHighlight : lightHighlight),
  ];
}

const readOnlyExtensions = [
  EditorState.readOnly.of(true),
  EditorView.editable.of(false),
];

interface CodeEditorProps {
  path: string;
  value: string;
  readOnly?: boolean;
  onChange: (text: string) => void;
  onSave: () => void;
}

/**
 * Thin CodeMirror 6 host. The panel owns the text; this component only reports
 * edits and asks the panel to save, so the save/refresh flow stays in one place.
 */
export function CodeEditor({
  path,
  value,
  readOnly = false,
  onChange,
  onSave,
}: CodeEditorProps) {
  const host = useRef<HTMLDivElement | null>(null);
  const viewRef = useRef<EditorView | null>(null);
  const callbacks = useRef({ onChange, onSave });
  callbacks.current = { onChange, onSave };

  const dark = usePrefs((s) => s.resolved) === "dark";
  const wrap = usePrefs((s) => s.wrapCode);

  const theme = useRef(new Compartment()).current;
  const language = useRef(new Compartment()).current;
  const readOnlySlot = useRef(new Compartment()).current;
  const wrapSlot = useRef(new Compartment()).current;
  const initial = useRef({ path, value, readOnly, dark, wrap }).current;

  useEffect(() => {
    const parent = host.current;
    if (!parent) return;

    const view = new EditorView({
      parent,
      state: EditorState.create({
        doc: initial.value,
        extensions: [
          lineNumbers(),
          highlightActiveLineGutter(),
          highlightActiveLine(),
          history(),
          foldGutter(),
          drawSelection(),
          dropCursor(),
          EditorState.allowMultipleSelections.of(true),
          indentOnInput(),
          bracketMatching(),
          closeBrackets(),
          autocompletion(),
          rectangularSelection(),
          crosshairCursor(),
          highlightSelectionMatches(),
          keymap.of([
            ...closeBracketsKeymap,
            ...defaultKeymap,
            ...searchKeymap,
            ...historyKeymap,
            ...foldKeymap,
            ...completionKeymap,
            indentWithTab,
          ]),
          Prec.highest(
            keymap.of([
              {
                key: "Mod-s",
                preventDefault: true,
                run: () => {
                  callbacks.current.onSave();
                  return true;
                },
              },
            ]),
          ),
          theme.of(themeFor(initial.dark)),
          language.of([]),
          readOnlySlot.of(initial.readOnly ? readOnlyExtensions : []),
          wrapSlot.of(initial.wrap ? EditorView.lineWrapping : []),
          EditorView.contentAttributes.of({ "aria-label": initial.path }),
          EditorView.updateListener.of((update) => {
            if (update.docChanged) {
              callbacks.current.onChange(update.state.doc.toString());
            }
          }),
        ],
      }),
    });
    viewRef.current = view;
    view.focus();
    return () => {
      view.destroy();
      viewRef.current = null;
    };
  }, [initial, language, readOnlySlot, theme, wrapSlot]);

  // Replacing the text from outside (file switch, discard) keeps one history.
  useEffect(() => {
    const view = viewRef.current;
    if (!view || view.state.doc.toString() === value) return;
    view.dispatch({
      changes: { from: 0, to: view.state.doc.length, insert: value },
    });
  }, [value]);

  useEffect(() => {
    let cancelled = false;
    void languageFor(path).then((extension) => {
      if (cancelled) return;
      viewRef.current?.dispatch({ effects: language.reconfigure(extension) });
    });
    return () => {
      cancelled = true;
    };
  }, [path, language]);

  useEffect(() => {
    viewRef.current?.dispatch({ effects: theme.reconfigure(themeFor(dark)) });
  }, [dark, theme]);

  useEffect(() => {
    viewRef.current?.dispatch({
      effects: readOnlySlot.reconfigure(readOnly ? readOnlyExtensions : []),
    });
  }, [readOnly, readOnlySlot]);

  useEffect(() => {
    viewRef.current?.dispatch({
      effects: wrapSlot.reconfigure(wrap ? EditorView.lineWrapping : []),
    });
  }, [wrap, wrapSlot]);

  return <div ref={host} className="min-h-0 flex-1 overflow-hidden" />;
}
