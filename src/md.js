// Markdown -> sanitized HTML, every block remembering its source lines.
import MarkdownIt from 'markdown-it';
import taskLists from 'markdown-it-task-lists';
import hljs from 'highlight.js/lib/common';
import DOMPurify from 'dompurify';

const md = new MarkdownIt({
  html: true,
  linkify: true,
  highlight(code, lang) {
    if (lang && hljs.getLanguage(lang)) {
      try {
        return hljs.highlight(code, { language: lang, ignoreIllegals: true }).value;
      } catch { /* fall through: plain */ }
    }
    return ''; // markdown-it escapes it
  },
});
md.use(taskLists, { enabled: false });

// Which source lines a block came from (`data-line` .. `data-end`, end exclusive).
md.core.ruler.push('source_lines', (state) => {
  for (const t of state.tokens) {
    if (t.map && t.type !== 'inline' && t.nesting >= 0) {
      t.attrSet('data-line', String(t.map[0]));
      t.attrSet('data-end', String(t.map[1]));
    }
  }
});

// GitHub-style ids on headings, so `[x](#some-heading)` works.
const slug = (s) => s.trim().toLowerCase().replace(/[^\p{L}\p{N}\s_-]/gu, '').replace(/\s/g, '-');
md.core.ruler.push('heading_ids', (state) => {
  const seen = new Map();
  const toks = state.tokens;
  for (let i = 0; i < toks.length; i++) {
    if (toks[i].type !== 'heading_open') continue;
    const text = toks[i + 1]?.children?.map((c) => (c.type === 'text' || c.type === 'code_inline' ? c.content : '')).join('') ?? '';
    let id = slug(text);
    const n = seen.get(id) ?? 0;
    seen.set(id, n + 1);
    if (n) id += `-${n}`;
    if (id) toks[i].attrSet('id', id);
  }
});

/** The rendered, sanitized page for `source` as an HTML string. */
export function render(source) {
  // (a document's raw HTML is sanitized like GitHub does; scripts and handlers never survive)
  return DOMPurify.sanitize(md.render(source), { ADD_ATTR: ['data-line', 'data-end'], FORBID_ATTR: ['style'] });
}
