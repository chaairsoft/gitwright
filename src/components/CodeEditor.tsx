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
  StreamLanguage,
  syntaxHighlighting,
  type StreamParser,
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
 * Every language is a dynamic import: opening a Markdown file must not
 * download every grammar the editor knows.
 */
function baseName(path: string): string {
  return path.toLowerCase().split(/[\\/]/).pop() ?? "";
}

async function legacyLanguage(
  load: () => Promise<unknown>,
  name: string,
): Promise<Extension> {
  const module = (await load()) as Record<string, unknown>;
  const parser = module[name] as StreamParser<unknown>;
  return StreamLanguage.define(parser);
}

async function languageFor(path: string): Promise<Extension> {
  const base = baseName(path);

  // Files whose name, not extension, selects the grammar.
  if (base === ".env" || base.startsWith(".env.")) {
    return legacyLanguage(
      () => import("@codemirror/legacy-modes/mode/properties"),
      "properties",
    );
  }
  if (
    base === "dockerfile" ||
    base.startsWith("dockerfile.") ||
    base === "containerfile"
  ) {
    return legacyLanguage(
      () => import("@codemirror/legacy-modes/mode/dockerfile"),
      "dockerFile",
    );
  }
  if (base === "cmakelists.txt") {
    return legacyLanguage(
      () => import("@codemirror/legacy-modes/mode/cmake"),
      "cmake",
    );
  }
  if (base === "nginx.conf") {
    return legacyLanguage(
      () => import("@codemirror/legacy-modes/mode/nginx"),
      "nginx",
    );
  }
  if (
    base === "gemfile" ||
    base === "rakefile" ||
    base === "podfile" ||
    base === "vagrantfile"
  ) {
    return legacyLanguage(
      () => import("@codemirror/legacy-modes/mode/ruby"),
      "ruby",
    );
  }
  if (base === "cargo.lock" || base === "pipfile") {
    return legacyLanguage(
      () => import("@codemirror/legacy-modes/mode/toml"),
      "toml",
    );
  }
  if (base === ".editorconfig" || base === ".gitconfig") {
    return legacyLanguage(
      () => import("@codemirror/legacy-modes/mode/properties"),
      "properties",
    );
  }

  const ext = base.split(".").pop() ?? "";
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
    case "json":
    case "jsonc":
    case "json5": {
      const { json } = await import("@codemirror/lang-json");
      return json();
    }
    case "md":
    case "markdown":
    case "mdx": {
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
    case "xml":
    case "svg":
    case "plist":
    case "csproj":
    case "fsproj":
    case "vbproj":
    case "props":
    case "targets":
    case "xaml":
    case "xsl":
    case "xslt":
    case "rss":
    case "atom":
    case "nuspec": {
      const { xml } = await import("@codemirror/lang-xml");
      return xml();
    }
    case "vue": {
      const { vue } = await import("@codemirror/lang-vue");
      return vue();
    }
    case "sql": {
      const { sql } = await import("@codemirror/lang-sql");
      return sql();
    }
    case "java": {
      const { java } = await import("@codemirror/lang-java");
      return java();
    }
    case "c":
    case "h":
    case "cc":
    case "cpp":
    case "cxx":
    case "hpp":
    case "hh":
    case "hxx": {
      const { cpp } = await import("@codemirror/lang-cpp");
      return cpp();
    }
    case "php": {
      const { php } = await import("@codemirror/lang-php");
      return php();
    }
    case "go": {
      const { go } = await import("@codemirror/lang-go");
      return go();
    }
    case "scss": {
      const { sass } = await import("@codemirror/lang-sass");
      return sass();
    }
    case "sass": {
      const { sass } = await import("@codemirror/lang-sass");
      return sass({ indented: true });
    }
    case "toml": {
      return legacyLanguage(
        () => import("@codemirror/legacy-modes/mode/toml"),
        "toml",
      );
    }
    case "ini":
    case "cfg":
    case "conf":
    case "properties":
    case "env":
    case "editorconfig":
    case "npmrc":
    case "yarnrc": {
      return legacyLanguage(
        () => import("@codemirror/legacy-modes/mode/properties"),
        "properties",
      );
    }
    case "sh":
    case "bash":
    case "zsh": {
      return legacyLanguage(
        () => import("@codemirror/legacy-modes/mode/shell"),
        "shell",
      );
    }
    case "diff":
    case "patch": {
      return legacyLanguage(
        () => import("@codemirror/legacy-modes/mode/diff"),
        "diff",
      );
    }
    case "cmake": {
      return legacyLanguage(
        () => import("@codemirror/legacy-modes/mode/cmake"),
        "cmake",
      );
    }
    case "rb":
    case "gemspec": {
      return legacyLanguage(
        () => import("@codemirror/legacy-modes/mode/ruby"),
        "ruby",
      );
    }
    case "pl":
    case "pm": {
      return legacyLanguage(
        () => import("@codemirror/legacy-modes/mode/perl"),
        "perl",
      );
    }
    case "r": {
      return legacyLanguage(
        () => import("@codemirror/legacy-modes/mode/r"),
        "r",
      );
    }
    case "swift": {
      return legacyLanguage(
        () => import("@codemirror/legacy-modes/mode/swift"),
        "swift",
      );
    }
    case "lua": {
      return legacyLanguage(
        () => import("@codemirror/legacy-modes/mode/lua"),
        "lua",
      );
    }
    case "hs": {
      return legacyLanguage(
        () => import("@codemirror/legacy-modes/mode/haskell"),
        "haskell",
      );
    }
    case "clj":
    case "cljs":
    case "cljc":
    case "edn": {
      return legacyLanguage(
        () => import("@codemirror/legacy-modes/mode/clojure"),
        "clojure",
      );
    }
    case "coffee": {
      return legacyLanguage(
        () => import("@codemirror/legacy-modes/mode/coffeescript"),
        "coffeeScript",
      );
    }
    case "groovy": {
      return legacyLanguage(
        () => import("@codemirror/legacy-modes/mode/groovy"),
        "groovy",
      );
    }
    case "jl": {
      return legacyLanguage(
        () => import("@codemirror/legacy-modes/mode/julia"),
        "julia",
      );
    }
    case "f":
    case "f90":
    case "f95":
    case "f03":
    case "f08": {
      return legacyLanguage(
        () => import("@codemirror/legacy-modes/mode/fortran"),
        "fortran",
      );
    }
    case "erl":
    case "hrl": {
      return legacyLanguage(
        () => import("@codemirror/legacy-modes/mode/erlang"),
        "erlang",
      );
    }
    case "ps1":
    case "psm1": {
      return legacyLanguage(
        () => import("@codemirror/legacy-modes/mode/powershell"),
        "powerShell",
      );
    }
    case "proto": {
      return legacyLanguage(
        () => import("@codemirror/legacy-modes/mode/protobuf"),
        "protobuf",
      );
    }
    case "tcl": {
      return legacyLanguage(
        () => import("@codemirror/legacy-modes/mode/tcl"),
        "tcl",
      );
    }
    case "v":
    case "sv": {
      return legacyLanguage(
        () => import("@codemirror/legacy-modes/mode/verilog"),
        "verilog",
      );
    }
    case "vhd":
    case "vhdl": {
      return legacyLanguage(
        () => import("@codemirror/legacy-modes/mode/vhdl"),
        "vhdl",
      );
    }
    case "vb": {
      return legacyLanguage(
        () => import("@codemirror/legacy-modes/mode/vb"),
        "vb",
      );
    }
    case "vbs": {
      return legacyLanguage(
        () => import("@codemirror/legacy-modes/mode/vbscript"),
        "vbScript",
      );
    }
    case "styl": {
      return legacyLanguage(
        () => import("@codemirror/legacy-modes/mode/stylus"),
        "stylus",
      );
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
    void languageFor(path)
      .then((extension) => {
        if (cancelled) return;
        viewRef.current?.dispatch({ effects: language.reconfigure(extension) });
      })
      .catch(() => undefined);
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
