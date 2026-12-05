import { createHighlighterCore, type HighlighterCore } from "shiki/core";
import { createOnigurumaEngine } from "shiki/engine/oniguruma";
import onigWasmUrl from "shiki/onig.wasm?url";

let highlighter: Promise<HighlighterCore> | null = null;

function load(): Promise<HighlighterCore> {
  highlighter ??= createHighlighterCore({
    themes: [
      import("shiki/themes/vitesse-dark.mjs"),
      import("shiki/themes/vitesse-light.mjs"),
    ],
    langs: [
      import("shiki/langs/javascript.mjs"),
      import("shiki/langs/typescript.mjs"),
      import("shiki/langs/python.mjs"),
      import("shiki/langs/go.mjs"),
      import("shiki/langs/bash.mjs"),
      import("shiki/langs/json.mjs"),
      import("shiki/langs/html.mjs"),
      import("shiki/langs/css.mjs"),
      import("shiki/langs/yaml.mjs"),
      import("shiki/langs/sql.mjs"),
      import("shiki/langs/rust.mjs"),
      import("shiki/langs/markdown.mjs"),
    ],
    engine: createOnigurumaEngine(fetch(onigWasmUrl)),
  });
  return highlighter;
}

/** Highlights with both themes; CSS picks the one matching the color mode. */
export async function highlight(code: string, lang: string): Promise<string> {
  const h = await load();
  const known = h.getLoadedLanguages().includes(lang) ? lang : "text";
  return h.codeToHtml(code, {
    lang: known,
    themes: { dark: "vitesse-dark", light: "vitesse-light" },
    defaultColor: false,
  });
}
