import { Marked } from "marked";
import { parseRef } from "#lib/domain/mentions.ts";

// Markdown for agent messages and project descriptions. Raw HTML in the source
// is shown as text, links open in a new tab, mentions of a task, note or
// project are buttons that Prose opens, and fenced code is highlighted by
// Shiki, which is only downloaded the first time a message contains a code
// block.

const COPY_ICON =
  '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect width="14" height="14" x="8" y="8" rx="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/></svg>';

function escapeHtml(s: string): string {
  return s
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

type Block = { code: string; lang: string };

let pending: Block[] = [];

const marked = new Marked({
  gfm: true,
  breaks: true,
  renderer: {
    html({ text }) {
      return escapeHtml(text);
    },
    link({ href, tokens }) {
      const label = this.parser.parseInline(tokens);
      if (parseRef(href))
        return `<button type="button" class="mention" data-mention="${escapeHtml(href)}">${label}</button>`;
      return `<a href="${escapeHtml(href)}" target="_blank" rel="noopener noreferrer">${label}</a>`;
    },
    code({ text, lang }) {
      pending.push({ code: text, lang: (lang ?? "").split(/\s/)[0] });
      return `<!--code-${pending.length - 1}-->`;
    },
    table(token) {
      const cell = (t: { tokens: never[] }) =>
        this.parser.parseInline(t.tokens);
      const head = token.header
        .map((h) => `<th>${cell(h as never)}</th>`)
        .join("");
      const rows = token.rows
        .map(
          (r) =>
            `<tr>${r.map((c) => `<td>${cell(c as never)}</td>`).join("")}</tr>`,
        )
        .join("");
      return `<div class="table-wrapper"><table><thead><tr>${head}</tr></thead><tbody>${rows}</tbody></table></div>`;
    },
  },
});

const cache = new Map<string, string>();

function codeBlock(html: string, block: Block): string {
  const label = block.lang ? escapeHtml(block.lang) : "";
  return `<div class="code-block"><div class="code-header"><span>${label}</span><button type="button" class="copy-btn" data-code="${escapeHtml(block.code)}" aria-label="Copy code">${COPY_ICON}</button></div>${html}</div>`;
}

/** Renders markdown to HTML. Results are cached by source. */
export async function renderMarkdown(source: string): Promise<string> {
  const hit = cache.get(source);
  if (hit) return hit;
  pending = [];
  let html = marked.parse(source, { async: false }) as string;
  const blocks = pending;
  if (blocks.length > 0) {
    const { highlight } = await import("./highlight.ts");
    for (const [i, block] of blocks.entries()) {
      html = html.replace(
        `<!--code-${i}-->`,
        codeBlock(await highlight(block.code, block.lang), block),
      );
    }
  }
  cache.set(source, html);
  return html;
}

/** Synchronous render for text without code blocks (no layout shift). */
export function renderMarkdownSync(source: string): string | null {
  const hit = cache.get(source);
  if (hit) return hit;
  if (source.includes("```") || source.includes("~~~")) return null;
  pending = [];
  const html = marked.parse(source, { async: false }) as string;
  cache.set(source, html);
  return html;
}
