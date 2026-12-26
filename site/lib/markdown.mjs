import { basename } from "node:path";
import { Marked } from "marked";
import { escape, raw } from "./html.mjs";
import { REPOSITORY } from "./source.mjs";

const PICTURES = /^https:\/\/raw\.githubusercontent\.com\/adamico\/pikutracker\/[^/]+\/docs\/images\//;

export function githubSlugger() {
  const seen = new Map();
  return (text) => {
    const base = text.toLowerCase().trim().replace(/[^\p{L}\p{N}\p{M}\s_-]/gu, "").replace(/\s/g, "-");
    const repeats = seen.get(base) ?? 0;
    seen.set(base, repeats + 1);
    return repeats ? `${base}-${repeats}` : base;
  };
}

function renderer({ ref, anchors, headingShift }) {
  const address = (href) => {
    if (href.startsWith("#") && !anchors.has(href.slice(1))) throw new Error(`the manual links to a missing section: ${href}`);
    if (/^(#|https?:|mailto:)/.test(href)) return href;
    if (href.startsWith("PIKUTRACKER_MANUAL.md")) return href.replace("PIKUTRACKER_MANUAL.md", "manual.html");
    return `${REPOSITORY}/blob/${ref}/${href}`;
  };
  return {
    heading(token) {
      const text = this.parser.parseInline(token.tokens);
      const level = token.depth + headingShift;
      return token.id ? `<h${level} id="${token.id}"><a href="#${token.id}">${text}</a></h${level}>` : `<h${level}>${text}</h${level}>`;
    },
    link(token) {
      return `<a href="${escape(address(token.href))}">${this.parser.parseInline(token.tokens)}</a>`;
    },
    image(token) {
      const src = PICTURES.test(token.href) ? `images/${basename(token.href)}` : token.href;
      return `<img src="${escape(src)}" alt="${escape(token.text)}">`;
    },
    code(token) {
      return `<pre tabindex="0"><code>${escape(token.text)}</code></pre>`;
    },
  };
}

function rendered(tokens, options) {
  const marked = new Marked();
  const plainTable = marked.Renderer.prototype.table;
  const overrides = renderer(options);
  overrides.table = function table(token) {
    return `<div class="scroll" tabindex="0">${plainTable.call(this, token)}</div>`;
  };
  marked.use({ renderer: overrides });
  return raw(marked.parser(tokens));
}

export function parseManual(markdown, ref) {
  const tokens = new Marked().lexer(markdown);
  const slug = githubSlugger();
  const headings = tokens.filter((token) => token.type === "heading");
  for (const heading of headings) heading.id = slug(heading.text.replaceAll("`", ""));
  const contents = [];
  for (const { id, text, depth } of headings) {
    const entry = { id, text: text.replaceAll("`", ""), parts: [] };
    if (depth === 2) contents.push(entry);
    if (depth === 3) contents.at(-1).parts.push(entry);
  }
  const anchors = new Set(headings.map((heading) => heading.id));
  return { contents, body: rendered(tokens, { ref, anchors, headingShift: 0 }) };
}

export function parseChangelog(markdown, { ref, showUnreleased }) {
  const versions = [];
  for (const token of new Marked().lexer(markdown)) {
    if (token.type === "heading" && token.depth === 2) versions.push({ name: token.text, tokens: [] });
    else versions.at(-1)?.tokens.push(token);
  }
  return versions
    .filter(({ name, tokens }) => tokens.some((token) => token.type !== "space") && (showUnreleased || name !== "Unreleased"))
    .map(({ name, tokens }) => ({ name, body: rendered(tokens, { ref, anchors: new Set(), headingShift: 0 }) }));
}
