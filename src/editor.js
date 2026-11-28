// The editor: CodeMirror 6 with Markdown colors in VeloEdit's palette, and the toolbar's commands.
import { EditorState, EditorSelection, Compartment } from '@codemirror/state';
import {
  EditorView, keymap, lineNumbers, highlightActiveLine, highlightActiveLineGutter, drawSelection, dropCursor,
  rectangularSelection, crosshairCursor,
} from '@codemirror/view';
import { defaultKeymap, history, historyKeymap, indentWithTab } from '@codemirror/commands';
import { markdown, markdownLanguage } from '@codemirror/lang-markdown';
import { languages } from '@codemirror/language-data';
import { syntaxHighlighting, HighlightStyle, bracketMatching, indentOnInput, foldGutter, foldKeymap, indentUnit } from '@codemirror/language';
import { searchKeymap, highlightSelectionMatches, openSearchPanel } from '@codemirror/search';
import { language } from './i18n.js';
import { tags as t } from '@lezer/highlight';

const colors = HighlightStyle.define([
  { tag: [t.heading, t.heading1, t.heading2, t.heading3, t.heading4, t.heading5, t.heading6], color: 'var(--ed-heading)', fontWeight: 'normal' },
  { tag: t.strong, color: 'var(--ed-strong)', fontWeight: 'bold' },
  { tag: t.emphasis, color: 'var(--ed-em)', fontStyle: 'italic' },
  { tag: t.strikethrough, textDecoration: 'line-through', color: 'var(--dim)' },
  { tag: t.link, color: 'var(--accent)' },
  { tag: t.url, color: 'var(--ed-url)' },
  { tag: t.monospace, color: 'var(--ed-code)' },
  { tag: t.quote, color: 'var(--dim)' },
  { tag: [t.processingInstruction, t.contentSeparator, t.meta], color: 'var(--dim)' },
  { tag: [t.keyword, t.operatorKeyword, t.modifier, t.controlKeyword], color: 'var(--ed-kw)' },
  { tag: [t.string, t.special(t.string), t.regexp], color: 'var(--ed-str)' },
  { tag: [t.number, t.bool, t.null, t.atom], color: 'var(--ed-num)' },
  { tag: [t.comment, t.lineComment, t.blockComment], color: 'var(--ed-com)', fontStyle: 'italic' },
  { tag: [t.function(t.variableName), t.function(t.propertyName), t.definition(t.variableName)], color: 'var(--ed-fn)' },
  { tag: [t.typeName, t.className, t.tagName], color: 'var(--ed-strong)' },
  { tag: [t.propertyName, t.attributeName], color: 'var(--ed-kw)' },
]);

// ------------------------------------------------------------------ commands for the toolbar

/** Wraps the selection in `l` .. `r`, or takes the markers off when they are already there. */
export function toggleWrap(view, l, r = l) {
  const spec = view.state.changeByRange((range) => {
    const { doc } = view.state;
    const { from, to } = range;
    const before = doc.sliceString(Math.max(0, from - l.length), from);
    const after = doc.sliceString(to, Math.min(doc.length, to + r.length));
    if (before === l && after === r) {
      return {
        changes: [{ from: from - l.length, to: from }, { from: to, to: to + r.length }],
        range: EditorSelection.range(from - l.length, to - l.length),
      };
    }
    const inner = doc.sliceString(from, to);
    if (inner.length >= l.length + r.length && inner.startsWith(l) && inner.endsWith(r)) {
      return {
        changes: { from, to, insert: inner.slice(l.length, inner.length - r.length) },
        range: EditorSelection.range(from, to - l.length - r.length),
      };
    }
    return {
      changes: [{ from, insert: l }, { from: to, insert: r }],
      range: from === to ? EditorSelection.cursor(from + l.length) : EditorSelection.range(from + l.length, to + l.length),
    };
  });
  view.dispatch(view.state.update(spec, { scrollIntoView: true, userEvent: 'input' }));
  view.focus();
}

const MARKS = /^(#{1,6}[ \t]+|>[ \t]?|[-*+][ \t]+(\[[ xX]\][ \t]+)?|\d+[.)][ \t]+)/;

/** Gives every selected line the block mark `kind` (heading 1-5, quote, bullets, numbers, tasks), or removes it. */
export function setLines(view, kind) {
  const { doc } = view.state;
  const first = doc.lineAt(view.state.selection.main.from).number;
  const last = doc.lineAt(view.state.selection.main.to).number;
  const lines = [];
  for (let n = first; n <= last; n++) lines.push(doc.line(n));
  const mark = (i) => {
    if (kind[0] === 'h') return `${'#'.repeat(Number(kind[1]))} `;
    if (kind === 'quote') return '> ';
    if (kind === 'ul') return '- ';
    if (kind === 'task') return '- [ ] ';
    return `${i + 1}. `;
  };
  const has = lines.every((l, i) => l.text.startsWith(mark(i)));
  const changes = lines.map((l, i) => {
    const old = l.text.match(MARKS)?.[0] ?? '';
    return { from: l.from, to: l.from + old.length, insert: has ? '' : mark(i) };
  });
  view.dispatch({ changes, userEvent: 'input' });
  view.focus();
}

export function insertAround(view, before, after, placeholder) {
  const spec = view.state.changeByRange((range) => {
    const inner = range.empty ? placeholder : view.state.doc.sliceString(range.from, range.to);
    const text = before + inner + after;
    return {
      changes: { from: range.from, to: range.to, insert: text },
      range: EditorSelection.range(range.from + before.length, range.from + before.length + inner.length),
    };
  });
  view.dispatch(view.state.update(spec, { scrollIntoView: true, userEvent: 'input' }));
  view.focus();
}

export const codeBlock = (view) => insertAround(view, '\n```\n', '\n```\n', 'code');
export const link = (view) => insertAround(view, '[', '](https://)', 'text');
export const image = (view) => insertAround(view, '![', '](image.png)', 'alt text');
export function rule(view) {
  const { head } = view.state.selection.main;
  view.dispatch({ changes: { from: head, insert: '\n\n---\n\n' }, selection: { anchor: head + 7 }, userEvent: 'input' });
  view.focus();
}

// ------------------------------------------------------------------ the editor itself

const theme = EditorView.theme({});

// CodeMirror's own texts (the find panel, folding) in Turkish.
const TR_PHRASES = {
  Find: 'Bul', Replace: 'De\u011fi\u015ftir', next: 'sonraki', previous: '\u00f6nceki', all: 't\u00fcm\u00fc',
  'match case': 'b\u00fcy\u00fck/k\u00fc\u00e7\u00fck harf', 'by word': 'tam s\u00f6zc\u00fck', regexp: 'd\u00fczenli ifade',
  replace: 'de\u011fi\u015ftir', 'replace all': 't\u00fcm\u00fcn\u00fc de\u011fi\u015ftir', close: 'kapat',
  'current match': 'ge\u00e7erli e\u015fle\u015fme', 'on line': 'sat\u0131rda', 'Go to line': 'Sat\u0131ra git', go: 'git',
  'replaced match on line $': '$. sat\u0131rdaki e\u015fle\u015fme de\u011fi\u015ftirildi', 'replaced $ matches': '$ e\u015fle\u015fme de\u011fi\u015ftirildi',
  'Folded lines': 'Kapat\u0131lm\u0131\u015f sat\u0131rlar', 'Unfolded lines': 'A\u00e7\u0131lm\u0131\u015f sat\u0131rlar', to: '\u2192',
  'folded code': 'kapat\u0131lm\u0131\u015f kod', unfold: 'a\u00e7', 'Fold line': 'Sat\u0131r\u0131 kapat', 'Unfold line': 'Sat\u0131r\u0131 a\u00e7',
};

/** Adds a cursor on the line above / below the main one, at the same column (and again from there). */
const addCursor = (dir) => (view) => {
  const { state } = view;
  const head = state.selection.main.head;
  const line = state.doc.lineAt(head);
  const n = line.number + dir;
  if (n < 1 || n > state.doc.lines) return true;
  const target = state.doc.line(n);
  const pos = target.from + Math.min(head - line.from, target.length);
  const ranges = [...state.selection.ranges, EditorSelection.cursor(pos)];
  view.dispatch({ selection: EditorSelection.create(ranges, ranges.length - 1), scrollIntoView: true });
  return true;
};

/** `Ctrl+H`: the find panel with the cursor in its replace field. */
export const replacePanel = (view) => {
  openSearchPanel(view);
  setTimeout(() => view.dom.querySelector('.cm-search input[name=replace]')?.focus(), 0);
  return true;
};

/** The parts of the editor the settings decide (gutter, wrapping, tabs); swapped when they change. */
export const cfg = new Compartment();
export function configExtensions(s) {
  return [
    s.lineNumbers ? [lineNumbers(), highlightActiveLineGutter()] : [],
    s.wordWrap ? EditorView.lineWrapping : [],
    EditorState.tabSize.of(s.tabSize),
    indentUnit.of(' '.repeat(s.tabSize)),
    EditorState.phrases.of(language() === 'tr' ? TR_PHRASES : {}),
  ];
}

/** Takes spaces and tabs off the line ends; how many lines changed. */
export function trimTrailing(view) {
  const { doc } = view.state;
  const changes = [];
  for (let i = 1; i <= doc.lines; i++) {
    const l = doc.line(i);
    const m = l.text.match(/[ \t]+$/);
    if (m) changes.push({ from: l.to - m[0].length, to: l.to });
  }
  if (changes.length) view.dispatch({ changes, userEvent: 'input' });
  return changes.length;
}

/** An editor state for `doc`. `onUpdate` hears every change; `onClick` a plain click (no selection). */
export function makeState(doc, { onUpdate, onClick, settings }) {
  return EditorState.create({
    doc,
    extensions: [
      cfg.of(configExtensions(settings)),
      foldGutter(),
      history(),
      drawSelection(),
      dropCursor(),
      // several cursors: Ctrl+click, Ctrl+D, Ctrl+Alt+Up / Down; Alt+drag makes a column selection
      EditorState.allowMultipleSelections.of(true),
      EditorView.clickAddsSelectionRange.of((e) => e.ctrlKey || e.metaKey),
      rectangularSelection(),
      crosshairCursor({ key: 'Alt' }),
      indentOnInput(),
      bracketMatching(),
      highlightActiveLine(),
      highlightSelectionMatches(),
      markdown({ base: markdownLanguage, codeLanguages: languages }),
      syntaxHighlighting(colors),
      theme,
      keymap.of([
        { key: 'Mod-b', run: (v) => (toggleWrap(v, '**'), true) },
        { key: 'Mod-i', run: (v) => (toggleWrap(v, '*'), true) },
        { key: 'Mod-k', run: (v) => (link(v), true) },
        { key: 'Mod-h', run: replacePanel },
        { key: 'Mod-Alt-ArrowUp', run: addCursor(-1) },
        { key: 'Mod-Alt-ArrowDown', run: addCursor(1) },
        ...searchKeymap,
        ...historyKeymap,
        ...foldKeymap,
        indentWithTab,
        ...defaultKeymap,
      ]),
      EditorView.updateListener.of(onUpdate),
      EditorView.domEventHandlers({
        mouseup(e, view) {
          // (after the click has moved the caret)
          setTimeout(() => {
            if (view.state.selection.main.empty) onClick(view.state.doc.lineAt(view.state.selection.main.head).number - 1);
          }, 0);
        },
      }),
    ],
  });
}

export function createView(parent) {
  return new EditorView({ parent, state: EditorState.create({ doc: '' }) });
}
