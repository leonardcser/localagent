import { createHighlighterCore, type HighlighterCore } from "shiki/core";
import { createOnigurumaEngine } from "shiki/engine/oniguruma";
import onigWasmUrl from "shiki/onig.wasm?url";

let highlighter: HighlighterCore | null = null;
let initPromise: Promise<HighlighterCore> | null = null;

const THEME_DARK = "vitesse-dark";
const THEME_LIGHT = "vitesse-light";

function getHighlighter(): Promise<HighlighterCore> {
  if (highlighter) return Promise.resolve(highlighter);
  if (initPromise) return initPromise;

  initPromise = createHighlighterCore({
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
  }).then((h) => {
    highlighter = h;
    return h;
  });

  return initPromise;
}

export async function highlightCode(
  code: string,
  lang?: string,
): Promise<string> {
  const h = await getHighlighter();
  const resolvedLang =
    lang && h.getLoadedLanguages().includes(lang) ? lang : "text";
  const isLight = document.documentElement.classList.contains("light");
  const theme = isLight ? THEME_LIGHT : THEME_DARK;
  return h.codeToHtml(code, { lang: resolvedLang, theme });
}
