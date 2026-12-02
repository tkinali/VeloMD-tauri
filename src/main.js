import './style.css';
import 'github-markdown-css/github-markdown-light.css';
import './preview-theme.css';
import { EditorState } from '@codemirror/state';
import { EditorView } from '@codemirror/view';
import { undo, redo } from '@codemirror/commands';
import { openSearchPanel, findNext, findPrevious } from '@codemirror/search';
import { render } from './md.js';
import * as ed from './editor.js';
import * as host from './host.js';
import { t, keys, setLanguage, language, onLanguage } from './i18n.js';
import { settings, loadSettings, change, onChange } from './settings.js';
import { byId as themeById, variant } from './themes.js';
import { ask, message } from './dialogs.js';
import { openSettings } from './settings-ui.js';

const $ = (s) => document.querySelector(s);
const pane = $('#pane');
const preview = $('#preview');
const main = $('#main');
let view;

// ------------------------------------------------------------------ icons
const svg = (body) => `<svg viewBox="0 0 24 24">${body}</svg>`;
const ICONS = {
  open: svg('<path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/>'),
  save: svg('<path d="M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z"/><polyline points="17 21 17 13 7 13 7 21"/><polyline points="7 3 7 8 15 8"/>'),
  pdf: svg('<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/>'),
  split: svg('<path d="M12 3h7a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2h-7m0-18H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h7m0-18v18"/>'),
  settings: svg('<line x1="4" y1="21" x2="4" y2="14"/><line x1="4" y1="10" x2="4" y2="3"/><line x1="12" y1="21" x2="12" y2="12"/><line x1="12" y1="8" x2="12" y2="3"/><line x1="20" y1="21" x2="20" y2="16"/><line x1="20" y1="12" x2="20" y2="3"/><line x1="1" y1="14" x2="7" y2="14"/><line x1="9" y1="8" x2="15" y2="8"/><line x1="17" y1="16" x2="23" y2="16"/>'),
  info: svg('<circle cx="12" cy="12" r="10"/><line x1="12" y1="16" x2="12" y2="12"/><line x1="12" y1="8" x2="12.01" y2="8"/>'),
  ul: svg('<line x1="8" y1="6" x2="21" y2="6"/><line x1="8" y1="12" x2="21" y2="12"/><line x1="8" y1="18" x2="21" y2="18"/><line x1="3" y1="6" x2="3.01" y2="6"/><line x1="3" y1="12" x2="3.01" y2="12"/><line x1="3" y1="18" x2="3.01" y2="18"/>'),
  code: svg('<polyline points="16 18 22 12 16 6"/><polyline points="8 6 2 12 8 18"/>'),
  link: svg('<path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71"/><path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"/>'),
  image: svg('<rect x="3" y="3" width="18" height="18" rx="2"/><circle cx="8.5" cy="8.5" r="1.5"/><polyline points="21 15 16 10 5 21"/>'),
  rule: svg('<line x1="5" y1="12" x2="19" y2="12"/>'),
  quote: svg('<path d="M4 6h16M4 12h10M4 18h16"/><path d="M4 6v12" stroke-width="3"/>'),
  task: svg('<rect x="3" y="4" width="6" height="6" rx="1"/><path d="m4.5 7 1.2 1.2L8 5.8"/><line x1="13" y1="7" x2="21" y2="7"/><rect x="3" y="14" width="6" height="6" rx="1"/><line x1="13" y1="17" x2="21" y2="17"/>'),
};

// ------------------------------------------------------------------ themes
const dark = matchMedia('(prefers-color-scheme: dark)');
const isDark = () => document.documentElement.dataset.theme === 'dark';

function applyTheme() {
  const was = document.documentElement.dataset.theme;
  const now = settings.theme === 'system' ? (dark.matches ? 'dark' : 'light') : settings.theme;
  document.documentElement.dataset.theme = now;
  // A chosen GitHub / Solarized preview theme moves to its other shade with the app; the others stay.
  if (was && was !== now && settings.previewTheme) {
    change({ previewTheme: variant(settings.previewTheme, now === 'dark') });
  }
  applyPreviewTheme();
}
dark.addEventListener('change', applyTheme);

function applyPreviewTheme() {
  const th = themeById(settings.previewTheme ?? (isDark() ? 'github-dark' : 'github-light'));
  const s = document.documentElement.style;
  const vars = {
    bg: th.bg, text: th.text, heading: th.heading, 'heading-rule': th.heading_rule, link: th.link, quote: th.quote_text,
    'quote-bar': th.quote_bar, 'code-bg': th.code_bg, 'code-text': th.code_text, 'pre-bg': th.pre_bg, 'pre-text': th.pre_text,
    'table-border': th.table_border, 'table-head': th.table_head, 'table-stripe': th.table_stripe, rule: th.rule,
  };
  for (const [k, v] of Object.entries(vars)) s.setProperty(`--pv-${k}`, v);
  th.syntax.forEach((c, i) => s.setProperty(`--syn-${i}`, c));
  pane.dataset.dark = String(th.dark);
}

const FONT_FALLBACK = {
  preview: '-apple-system, BlinkMacSystemFont, "Segoe UI", "Noto Sans", Helvetica, Arial, sans-serif, "Apple Color Emoji", "Segoe UI Emoji"',
  editor: '"JetBrains Mono", "Fira Code", "Cascadia Mono", "Consolas", "Menlo", "Noto Sans Mono", "DejaVu Sans Mono", ui-monospace, monospace',
};
function applyFonts() {
  const s = document.documentElement.style;
  const fam = (name, fb) => (name ? `"${name.replace(/"/g, '')}", ${fb}` : fb);
  s.setProperty('--pv-font', fam(settings.previewFont, FONT_FALLBACK.preview));
  s.setProperty('--pv-size', `${settings.previewFontSize}px`);
  s.setProperty('--mono', fam(settings.editorFont, FONT_FALLBACK.editor));
  s.setProperty('--ed-size', `${settings.editorFontSize}px`);
  view?.requestMeasure();
}

// ------------------------------------------------------------------ notices
let noticeTimer = 0;
function notice(text, error = false, ms = 4500) {
  const el = $('#st-notice');
  el.textContent = text;
  el.className = error ? 'err' : '';
  clearTimeout(noticeTimer);
  noticeTimer = setTimeout(() => { el.textContent = ''; }, ms);
}

// ------------------------------------------------------------------ documents and tabs
const docs = [];
let active = null;
let seq = 0;
const emptyDoc = EditorState.create({ doc: '' }).doc;

const docOf = (d) => (d === active ? view.state.doc : d.state.doc);
const isDirty = (d) => !docOf(d).eq(d.saved);
const baseName = (d) => d.path ? host.basename(d.path) : d.name;

function onUpdate(u) {
  if (u.docChanged) {
    active.lastEdit = Date.now();
    scheduleRender();
    renderTabs();
    scheduleSession();
    updateTitle();
  }
  if (u.docChanged || u.selectionSet) updateStatus();
}

function addDoc({ path = null, name = null, text = '', mtime = 0, savedText = null, caret = 0 }) {
  const d = { id: ++seq, path, mtime, lastEdit: 0, conflictFor: 0 };
  d.name = name ?? (path ? host.basename(path) : `${t('Untitled')}-${d.id}.md`);
  d.state = ed.makeState(text, { onUpdate, onClick: editorClicked, settings });
  d.saved = savedText === null ? d.state.doc : EditorState.create({ doc: savedText }).doc;
  if (caret > 0) d.state = d.state.update({ selection: { anchor: Math.min(caret, d.state.doc.length) } }).state;
  docs.push(d);
  activate(d);
  syncWatch();
  return d;
}

function activate(d) {
  const prev = active;
  if (prev && docs.includes(prev)) {
    // Leaving a tab with unsaved changes: autosave takes them along.
    if (settings.autosave && prev.path && prev !== d && isDirty(prev)) saveDoc(prev, { auto: true });
    prev.state = view.state;
  }
  active = d;
  view.setState(d.state);
  view.dispatch({ effects: ed.cfg.reconfigure(ed.configExtensions(settings)) });
  renderNow(true);
  renderTabs();
  updateStatus();
  updateTitle();
  view.focus();
  scheduleSession();
  checkConflict(d);
}

function renderTabs() {
  const box = $('#tabs');
  box.replaceChildren(...docs.map((d) => {
    const el = document.createElement('div');
    el.className = `tab${d === active ? ' active' : ''}`;
    el.title = d.path ?? d.name;
    el.innerHTML = '<span class="name"></span><span class="dot"></span><span class="x"></span>';
    el.querySelector('.name').textContent = d.name;
    el.querySelector('.dot').textContent = isDirty(d) ? '●' : '';
    const x = el.querySelector('.x');
    x.textContent = '×';
    x.title = `${t('Close tab')} (Ctrl+W)`;
    el.addEventListener('click', () => d !== active && activate(d));
    x.addEventListener('click', (e) => { e.stopPropagation(); closeDoc(d); });
    el.addEventListener('auxclick', (e) => e.button === 1 && closeDoc(d));
    el.addEventListener('contextmenu', (e) => tabMenu(e, d));
    return el;
  }));
  box.querySelector('.active')?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
}

async function closeDoc(d) {
  if (!docs.includes(d)) return true;
  if (isDirty(d)) {
    const answer = await ask({
      title: t('Save changes to "{}"?', d.name),
      body: t("Your changes will be lost if you don't save them."),
      buttons: [
        { label: t('Cancel'), value: 'cancel' },
        { label: t("Don't Save"), value: 'discard', danger: true },
        { label: t('Save'), value: 'save', primary: true },
      ],
    });
    if (answer === 'save') { if (!(await saveDoc(d))) return false; }
    else if (answer !== 'discard') return false;
  }
  const i = docs.indexOf(d);
  if (d === active) active = null; // (its state is not kept)
  docs.splice(i, 1);
  if (!docs.length) addDoc({});
  else if (!active) activate(docs[Math.min(i, docs.length - 1)]);
  else { renderTabs(); scheduleSession(); }
  syncWatch();
  return true;
}

/** Closes these tabs one after the other; a Cancel on a question stops the rest. */
async function closeMany(list) {
  for (const d of list) if (!(await closeDoc(d))) return;
}

async function copyText(text) {
  try { await navigator.clipboard.writeText(text); } catch {
    const ta = document.createElement('textarea');
    ta.value = text;
    document.body.append(ta);
    ta.select();
    document.execCommand('copy');
    ta.remove();
  }
  notice(t('Copied {}', host.basename(text)));
}

/** The menu of a tab (right click). */
function tabMenu(e, d) {
  e.preventDefault();
  const i = docs.indexOf(d);
  showContextMenu(e.clientX, e.clientY, [
    [t('Close'), '', () => closeDoc(d)],
    [t('Close Others'), '', () => closeMany(docs.filter((x) => x !== d)), docs.length < 2],
    [t('Close Tabs to the Right'), '', () => closeMany(docs.slice(i + 1)), i === docs.length - 1],
    [t('Close All'), '', () => closeMany([...docs])],
    '-',
    [t('Copy File Path'), '', () => copyText(d.path), !d.path],
    [t('Reload from Disk'), '', () => reloadDoc(d), !d.path],
  ]);
}

function openFile(f) {
  const again = f.path && docs.find((d) => d.path === f.path);
  if (again) { activate(again); return again; }
  // an untouched empty tab is replaced
  if (docs.length === 1 && !docs[0].path && docOf(docs[0]).length === 0 && !isDirty(docs[0])) { active = null; docs.length = 0; }
  return addDoc({ path: f.path, name: f.name, text: f.text, mtime: f.mtime });
}

async function openPaths(paths) {
  let last = null;
  for (const path of paths) {
    try { last = openFile(await host.readPath(path)); } catch (e) { notice(String(e), true); }
  }
  if (last) window.focus();
}

async function openDialog() {
  try { for (const f of await host.pickOpen()) openFile(f); } catch (e) { notice(String(e), true); }
}

// ------------------------------------------------------------------ saving
const suggestName = (d) => (d.path ?? (d.name.endsWith('.md') ? d.name : `${d.name}.md`));

/** Writes the document to its file. `as`: ask for a new place. `auto`: quiet, never asks anything. */
async function saveDoc(d = active, { as = false, auto = false } = {}) {
  if (!d) return false;
  let path = as ? null : d.path;
  if (!path) {
    if (auto) return false;
    path = await host.chooseSavePath(suggestName(d));
    if (!path) return false;
  }
  if (path === d.path && host.isTauri && d.mtime) {
    // Someone else wrote the file after it was opened: saving would replace their version.
    const now = await host.statFile(path);
    if (now && now !== d.mtime) {
      if (auto) { d.conflictFor = 0; checkConflict(d); return false; }
      const a = await ask({
        title: t('"{}" changed on disk', baseName(d)),
        body: t('Someone else modified this file after you opened it. Saving now replaces their version.'),
        buttons: [{ label: t('Cancel'), value: 'cancel' }, { label: t('Overwrite'), value: 'overwrite', danger: true, primary: true }],
      });
      if (a !== 'overwrite') return false;
    }
  }
  let trimmed = 0;
  if (settings.trimOnSave && !auto && d === active) trimmed = ed.trimTrailing(view);
  const doc = docOf(d);
  d.saving = true; // (the watcher must not take our own write for somebody else's)
  try {
    const mtime = await host.writeText(path, doc.toString());
    d.path = path;
    d.name = host.basename(path);
    d.mtime = mtime;
    d.saved = doc;
    d.conflictFor = 0;
  } catch (e) {
    notice(t('Save failed: {}', e), true, 8000);
    return false;
  } finally {
    d.saving = false;
  }
  syncWatch();
  renderTabs();
  updateStatus();
  updateTitle();
  scheduleSession();
  if (d === active) renderNow(true); // (relative pictures resolve against the new place)
  if (!auto) {
    notice(trimmed
      ? t(trimmed === 1 ? 'Saved {} — trimmed {} line' : 'Saved {} — trimmed {} lines', d.name, trimmed)
      : t('Saved {}', d.name));
  }
  return true;
}

// Autosave: a changed document with a file is written a few seconds after the last edit.
setInterval(() => {
  if (!settings.autosave || !active?.path || !isDirty(active)) return;
  if (Date.now() - active.lastEdit >= settings.autosaveDelay * 1000) saveDoc(active, { auto: true });
}, 1000);

// ------------------------------------------------------------------ changes on disk
function replaceContent(d, text, mtime) {
  const tr = { changes: { from: 0, to: docOf(d).length, insert: text }, userEvent: 'input' };
  if (d === active) view.dispatch(tr);
  else d.state = d.state.update(tr).state;
  d.saved = docOf(d);
  d.mtime = mtime;
  d.conflictFor = 0;
}

async function reloadDoc(d, quiet = false) {
  if (!d.path) return;
  try {
    const f = await host.readPath(d.path);
    replaceContent(d, f.text, f.mtime);
    renderTabs();
    updateStatus();
    if (!quiet) notice(t('Reloaded {} (changed on disk) - Ctrl+Z undoes it', d.name));
  } catch (e) { notice(String(e), true); }
}

/** An active document that changed under its unsaved edits: reload it or keep mine. */
async function checkConflict(d) {
  if (d !== active || !d.conflictFor || d.asking) return;
  d.asking = true;
  const seen = d.conflictFor;
  const a = await ask({
    title: t('"{}" changed on disk', baseName(d)),
    body: t('The file was changed outside VeloMD. Reload it and lose your unsaved edits, or keep your version?'),
    buttons: [{ label: t('Keep My Version'), value: 'keep' }, { label: t('Reload'), value: 'reload', danger: true }],
  });
  d.asking = false;
  if (a === 'reload') await reloadDoc(d, true);
  else { d.mtime = seen; d.conflictFor = 0; updateStatus(); } // (saving later overwrites on purpose)
}

/** Looks at one file: gone, unchanged, or changed (reloaded when untouched, asked about when edited). */
async function checkDisk(d) {
  if (!d.path || d.saving || !docs.includes(d)) return;
  const m = await host.statFile(d.path);
  if (d.saving || !docs.includes(d)) return;
  if (m === null) {
    if (!d.gone) { d.gone = true; notice(t('{} was deleted on disk', d.name), true, 8000); }
  } else if (m && d.mtime && m !== d.mtime) {
    d.gone = false;
    if (!isDirty(d)) await reloadDoc(d);
    else if (d.conflictFor !== m) { d.conflictFor = m; renderTabs(); updateStatus(); checkConflict(d); }
  } else d.gone = false;
}

// The Rust side watches the folders of the open files (inotify) and says which files changed; a slow
// check of all of them stays as a safety net (network folders, too many watches).
const syncWatch = () => host.watchFiles(docs.filter((d) => d.path).map((d) => d.path));
host.onFilesChanged((paths) => {
  const set = new Set(paths);
  for (const d of docs) if (set.has(d.path)) checkDisk(d);
});
setInterval(() => { if (host.isTauri) docs.forEach(checkDisk); }, 10000);

// ------------------------------------------------------------------ session (hot exit)
let sessionTimer = 0;
const scheduleSession = () => { clearTimeout(sessionTimer); sessionTimer = setTimeout(saveSession, 500); };

function sessionSnapshot() {
  return {
    v: 1,
    active: Math.max(0, docs.indexOf(active)),
    tabs: docs.map((d) => {
      const st = d === active ? view.state : d.state;
      const dirty = isDirty(d);
      return {
        path: d.path, name: d.name, mtime: d.mtime, dirty,
        text: dirty || !d.path ? st.doc.toString() : undefined,
        caret: st.selection.main.head,
      };
    }),
  };
}

async function saveSession() {
  clearTimeout(sessionTimer);
  if (!active) return;
  try { await host.storeWrite('session.json', JSON.stringify(sessionSnapshot())); } catch { /* disk full, read-only: nothing to do */ }
}

async function restoreSession() {
  let snap;
  try { snap = JSON.parse((await host.storeRead('session.json')) ?? 'null'); } catch { snap = null; }
  if (!snap?.tabs?.length) return false;
  let restored = 0;
  let dirtyBack = false;
  for (const tab of snap.tabs) {
    if (tab.path) {
      let disk = null;
      try { disk = await host.readPath(tab.path); } catch { /* gone */ }
      if (tab.dirty && tab.text !== undefined) {
        addDoc({ path: tab.path, name: tab.name, text: tab.text, savedText: disk?.text ?? '', mtime: disk?.mtime ?? 0, caret: tab.caret });
        dirtyBack = true;
        restored++;
      } else if (disk) {
        addDoc({ path: tab.path, name: disk.name, text: disk.text, mtime: disk.mtime, caret: tab.caret });
        restored++;
      }
    } else if (tab.text) {
      addDoc({ name: tab.name, text: tab.text, savedText: '', caret: tab.caret });
      dirtyBack = true;
      restored++;
    }
  }
  if (!restored) return false;
  const want = docs[Math.min(snap.active, docs.length - 1)];
  if (want && want !== active) activate(want);
  if (dirtyBack) notice(t('Restored your unsaved work'));
  return true;
}

// ------------------------------------------------------------------ status bar and title
function updateStatus() {
  if (!active) return;
  const doc = view.state.doc;
  const sel = view.state.selection.main;
  const line = doc.lineAt(sel.head);
  const text = doc.toString();
  const words = (text.match(/\S+/g) ?? []).length;
  $('#st-path').textContent = active.path ?? active.name;
  $('#st-words').textContent = t('{} words · {} chars', words, text.length);
  $('#st-pos').textContent = sel.empty ? t('Ln {}, Col {}', line.number, sel.head - line.from + 1) : t('{} selected', Math.abs(sel.to - sel.from));
  const s = $('#st-saved');
  if (active.conflictFor) { s.textContent = t('Changed on disk'); s.className = 'dirty'; }
  else if (isDirty(active)) { s.textContent = `● ${t('Unsaved')}`; s.className = 'dirty'; }
  else { s.textContent = t('✓ Saved'); s.className = 'ok'; }
}

function updateTitle() {
  if (!active) return;
  host.setWindowTitle(`${isDirty(active) ? '● ' : ''}${active.name} — VeloMD`);
}

// ------------------------------------------------------------------ the preview
let timer = 0;
const scheduleRender = () => { clearTimeout(timer); timer = setTimeout(renderNow, 60); };
const shown = { src: null, dir: null, remote: null };

function renderNow(force = false) {
  clearTimeout(timer);
  const src = view.state.doc.toString();
  const dir = active?.path ? host.dirname(active.path) : null;
  // (the same text again keeps what the user selected in the page)
  if (!force && shown.src === src && shown.dir === dir && shown.remote === settings.remoteImages) return;
  const sameDoc = shown.docId === active?.id;
  shown.src = src; shown.dir = dir; shown.remote = settings.remoteImages; shown.docId = active?.id;
  const top = sameDoc ? pane.scrollTop : 0;
  preview.innerHTML = render(src);
  for (const img of preview.querySelectorAll('img[src]')) {
    const raw = img.getAttribute('src');
    if (!settings.remoteImages && /^https?:/i.test(raw)) {
      const stub = document.createElement('span');
      stub.className = 'pv-noimg';
      stub.title = t('Web picture not loaded');
      stub.textContent = img.getAttribute('alt') || raw;
      img.replaceWith(stub);
    } else img.src = host.localSrc(dir, raw);
  }
  pane.scrollTop = top;
  if (pv.open && pv.input.value) runSearch(true);
}

const markbar = document.createElement('div');
markbar.id = 'markbar';
pane.append(markbar);

/** The innermost block that holds source line `line` (the smaller range; the later one on a tie). */
function blockAt(line) {
  let best = null;
  let size = Infinity;
  for (const el of preview.querySelectorAll('[data-line]')) {
    const a = +el.dataset.line;
    const b = +el.dataset.end;
    if (a <= line && line < b && b - a <= size) { best = el; size = b - a; }
  }
  return best;
}

/** A click in the editor: the preview shows that line's block, near the upper middle, with a marker bar. */
function editorClicked(line) {
  const el = blockAt(line);
  if (!el) return;
  const a = +el.dataset.line;
  const b = +el.dataset.end;
  const box = el.getBoundingClientRect();
  const paneBox = pane.getBoundingClientRect();
  const top = box.top - paneBox.top + pane.scrollTop;
  const y = top + ((line - a) / Math.max(1, b - a)) * box.height;
  pane.scrollTo({ top: Math.max(0, y - pane.clientHeight * 0.4) });
  const block = el.closest('pre') ?? el;
  const r = block.getBoundingClientRect();
  Object.assign(markbar.style, {
    left: `${r.left - paneBox.left + pane.scrollLeft - 14}px`,
    top: `${r.top - paneBox.top + pane.scrollTop}px`,
    height: `${r.height}px`,
  });
  markbar.classList.remove('show');
  void markbar.offsetWidth; // restart the animation
  markbar.classList.add('show');
}

/** A click in the preview: the editor shows the source line of what was clicked. */
function previewClicked(e) {
  const a = e.target.closest('a[href]');
  if (a) return linkClicked(e, a);
  if (!getSelection().isCollapsed) return; // (selecting text, not clicking)
  const el = e.target.closest('[data-line]');
  if (!el) return;
  const s = +el.dataset.line;
  const en = +el.dataset.end;
  const r = el.getBoundingClientRect();
  const frac = r.height > 0 ? (e.clientY - r.top) / r.height : 0;
  const line = Math.min(en - 1, s + Math.floor(frac * (en - s)));
  const l = view.state.doc.line(Math.min(line + 1, view.state.doc.lines));
  view.dispatch({ selection: { anchor: l.from }, effects: EditorView.scrollIntoView(l.from, { y: 'center' }) });
}

function linkClicked(e, a) {
  e.preventDefault();
  const href = a.getAttribute('href');
  if (href.startsWith('#')) {
    const id = decodeURIComponent(href.slice(1));
    const el = preview.querySelector(`[id="${CSS.escape(id)}"]`);
    if (el) pane.scrollTo({ top: el.getBoundingClientRect().top - pane.getBoundingClientRect().top + pane.scrollTop - 16 });
  } else if (/^(https?:|mailto:)/i.test(href)) {
    host.openExternal(href);
  } else if (host.isTauri && active?.path && /\.(md|markdown)(#.*)?$/i.test(href)) {
    openPaths([`${host.dirname(active.path)}/${decodeURIComponent(href.split('#')[0])}`]);
  }
}
preview.addEventListener('click', previewClicked);

// ------------------------------------------------------------------ search in the preview
const pv = { open: false, hits: [], cur: -1 };
pv.bar = document.createElement('div');
pv.bar.id = 'pvsearch';
pv.bar.hidden = true;
pv.bar.innerHTML = '<div class="box"><input spellcheck="false" /><span class="count"></span><button data-b="prev">↑</button><button data-b="next">↓</button><button data-b="close">×</button></div>';
pane.prepend(pv.bar);
pv.input = pv.bar.querySelector('input');
pv.count = pv.bar.querySelector('.count');

function clearMarks() {
  for (const m of preview.querySelectorAll('mark.hit')) m.replaceWith(...m.childNodes);
  preview.normalize();
  pv.hits = [];
}
function runSearch(keep = false) {
  const keepAt = keep ? pv.cur : 0;
  clearMarks();
  const q = pv.input.value;
  if (q) {
    const re = new RegExp(q.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'), 'gi');
    const walker = document.createTreeWalker(preview, NodeFilter.SHOW_TEXT);
    const nodes = [];
    while (walker.nextNode()) nodes.push(walker.currentNode);
    for (const node of nodes) {
      const text = node.nodeValue;
      re.lastIndex = 0;
      let m;
      let last = 0;
      const frag = document.createDocumentFragment();
      while ((m = re.exec(text))) {
        if (!m[0]) { re.lastIndex++; continue; }
        frag.append(text.slice(last, m.index));
        const mark = document.createElement('mark');
        mark.className = 'hit';
        mark.textContent = m[0];
        frag.append(mark);
        last = m.index + m[0].length;
      }
      if (last) { frag.append(text.slice(last)); node.replaceWith(frag); }
    }
    pv.hits = [...preview.querySelectorAll('mark.hit')];
  }
  step(0, Math.min(keepAt, pv.hits.length - 1));
}
function step(by, at = pv.cur + by) {
  pv.hits[pv.cur]?.classList.remove('cur');
  pv.cur = pv.hits.length ? (at + pv.hits.length) % pv.hits.length : -1;
  const m = pv.hits[pv.cur];
  m?.classList.add('cur');
  m?.scrollIntoView({ block: 'center' });
  pv.count.textContent = !pv.input.value ? '' : pv.hits.length ? t('{} of {}', pv.cur + 1, pv.hits.length) : t('No results');
}
function openPvSearch() {
  if (!settings.showPreview) change({ showPreview: true });
  pv.open = true;
  pv.bar.hidden = false;
  const sel = getSelection().toString();
  if (sel && !sel.includes('\n')) pv.input.value = sel;
  pv.input.focus();
  pv.input.select();
  runSearch();
}
function closePvSearch() {
  pv.open = false;
  pv.bar.hidden = true;
  clearMarks();
  pane.focus();
}
pv.input.addEventListener('input', () => runSearch());
pv.input.addEventListener('keydown', (e) => {
  if (e.key === 'Enter') { e.preventDefault(); step(e.shiftKey ? -1 : 1); }
  else if (e.key === 'Escape') { e.preventDefault(); closePvSearch(); }
});
pv.bar.addEventListener('click', (e) => {
  const b = e.target.closest('button')?.dataset.b;
  if (b === 'prev') step(-1); else if (b === 'next') step(1); else if (b === 'close') closePvSearch();
});
pane.addEventListener('keydown', (e) => {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f') { e.preventDefault(); openPvSearch(); }
  // (WebKit scrolls for Home / End / Page keys but not for their Ctrl forms)
  else if ((e.ctrlKey || e.metaKey) && !e.altKey && e.target === pane && (e.key === 'Home' || e.key === 'End')) {
    e.preventDefault();
    pane.scrollTo({ top: e.key === 'Home' ? 0 : pane.scrollHeight });
  }
});

// ------------------------------------------------------------------ split view
function setSplit(frac) {
  frac = Math.min(0.85, Math.max(0.2, frac));
  main.style.setProperty('--split', `${(frac * 100).toFixed(2)}%`);
  return frac;
}
$('#divider').addEventListener('pointerdown', (e) => {
  const div = e.currentTarget;
  div.setPointerCapture(e.pointerId);
  div.classList.add('drag');
  const move = (ev) => { const r = main.getBoundingClientRect(); setSplit((ev.clientX - r.left) / r.width); };
  const up = (ev) => {
    div.classList.remove('drag');
    div.removeEventListener('pointermove', move);
    div.removeEventListener('pointerup', up);
    const r = main.getBoundingClientRect();
    change({ split: setSplit((ev.clientX - r.left) / r.width) });
  };
  div.addEventListener('pointermove', move);
  div.addEventListener('pointerup', up);
});

function applyPreviewVisible() {
  main.classList.toggle('no-preview', !settings.showPreview);
  $('#quick [data-id=split]')?.classList.toggle('on', settings.showPreview);
}

// ------------------------------------------------------------------ PDF
async function exportPdf() {
  const d = active;
  const stem = d.name.replace(/\.[^.]*$/, '');
  const suggested = d.path ? `${host.dirname(d.path)}/${stem}.pdf` : `${stem}.pdf`;
  const out = await host.chooseSavePath(suggested, [{ name: 'PDF', extensions: ['pdf'] }]);
  if (!out) return;
  notice(t('Exporting PDF...'), false, 60000);
  try {
    await host.exportPdf({
      path: out,
      source: view.state.doc.toString(),
      title: stem,
      baseDir: d.path ? host.dirname(d.path) : null,
      bodyFont: settings.previewFont || null,
      monoFont: settings.editorFont || null,
      language: language(),
      remoteImages: settings.remoteImages,
    });
    notice(t('Saved {}', host.basename(out)));
  } catch (e) {
    notice(t('PDF export failed: {}', e), true, 9000);
  }
}

// ------------------------------------------------------------------ toolbar and menus (rebuilt when the language changes)
const fmt = {
  bold: () => ed.toggleWrap(view, '**'),
  italic: () => ed.toggleWrap(view, '*'),
  strike: () => ed.toggleWrap(view, '~~'),
  code: () => ed.toggleWrap(view, '`'),
  h1: () => ed.setLines(view, 'h1'), h2: () => ed.setLines(view, 'h2'), h3: () => ed.setLines(view, 'h3'),
  h4: () => ed.setLines(view, 'h4'), h5: () => ed.setLines(view, 'h5'),
  quote: () => ed.setLines(view, 'quote'), ul: () => ed.setLines(view, 'ul'), ol: () => ed.setLines(view, 'ol'),
  task: () => ed.setLines(view, 'task'),
  block: () => ed.codeBlock(view), link: () => ed.link(view), image: () => ed.image(view), rule: () => ed.rule(view),
};

function buildToolbar() {
  const items = [
    ['bold', 'B', t('Bold (Ctrl+B)'), ''], ['italic', 'I', t('Italic (Ctrl+I)'), 'i'], ['strike', 'S', t('Strikethrough'), 's'], ['code', ICONS.code, t('Inline code')],
    '|', ['h1', 'H1', t('Heading 1')], ['h2', 'H2', t('Heading 2')], ['h3', 'H3', t('Heading 3')], ['h4', 'H4', t('Heading 4')], ['h5', 'H5', t('Heading 5')],
    '|', ['quote', ICONS.quote, t('Quote')], ['ul', ICONS.ul, t('Bulleted list')], ['ol', '1.', t('Numbered list'), 'm'], ['task', ICONS.task, t('Task list')], ['block', '{ }', t('Code block'), 'm'],
    '|', ['link', ICONS.link, t('Link (Ctrl+K)')], ['image', ICONS.image, t('Image')], ['rule', ICONS.rule, t('Horizontal rule')],
  ];
  $('#toolbar').replaceChildren(...items.map((it) => {
    if (it === '|') { const s = document.createElement('span'); s.className = 'sep'; return s; }
    const [id, label, title, cls = ''] = it;
    const b = document.createElement('button');
    b.className = `t ${cls}`;
    b.title = title;
    b.setAttribute('aria-label', title);
    b.innerHTML = label;
    b.addEventListener('mousedown', (e) => e.preventDefault()); // (keeps the editor's selection)
    b.addEventListener('click', fmt[id]);
    return b;
  }));
}

function buildQuick() {
  const items = [
    ['open', t('Open file (Ctrl+O)'), openDialog], ['save', t('Save (Ctrl+S)'), () => saveDoc()],
    ['pdf', t('Save the preview as PDF (Ctrl+P)'), exportPdf], ['split', t('Show / hide the preview'), () => change({ showPreview: !settings.showPreview })],
    ['settings', t('Settings (Ctrl+,)'), () => openSettings()], ['info', t('About VeloMD'), about],
  ];
  $('#quick').replaceChildren(...items.map(([id, title, run]) => {
    const b = document.createElement('button');
    b.className = 'icon';
    b.dataset.id = id;
    b.title = title;
    b.setAttribute('aria-label', title);
    b.innerHTML = ICONS[id];
    b.addEventListener('click', run);
    return b;
  }));
  applyPreviewVisible();
}

function about() {
  message(t('About VeloMD'), `VeloMD 0.1.0\n\n${t('A featherweight Markdown editor with a live preview.')}\n${t('Selecting, copying and searching in the preview work like on a web page.')}`);
}

const radio = (label, on, run) => [`${on ? '● ' : '    '}${label}`, '', run];
const menus = () => [
  [t('File'), [
    [t('New File'), 'Ctrl+N', () => addDoc({})], [t('Open File...'), 'Ctrl+O', openDialog], [t('Save'), 'Ctrl+S', () => saveDoc()],
    [t('Save As...'), 'Ctrl+Shift+S', () => saveDoc(active, { as: true })], [t('Reload from Disk'), '', () => reloadDoc(active)],
    '-', [t('Save as PDF...'), 'Ctrl+P', exportPdf], '-', [t('Close Tab'), 'Ctrl+W', () => closeDoc(active)],
    [t('Close All Tabs'), '', () => closeMany([...docs])], '-', [t('Quit'), 'Ctrl+Q', () => host.quit()],
  ]],
  [t('Edit'), [
    [t('Undo'), 'Ctrl+Z', () => undo(view)], [t('Redo'), 'Ctrl+Shift+Z', () => redo(view)], '-',
    [t('Find...'), 'Ctrl+F', () => { view.focus(); openSearchPanel(view); }], [t('Replace...'), 'Ctrl+H', () => { view.focus(); ed.replacePanel(view); }],
    [t('Find Next'), 'F3', () => { view.focus(); findNext(view); }], [t('Find Previous'), 'Shift+F3', () => { view.focus(); findPrevious(view); }],
    [t('Find in Preview...'), '', openPvSearch],
  ]],
  [t('Format'), [
    [t('Bold'), 'Ctrl+B', fmt.bold], [t('Italic'), 'Ctrl+I', fmt.italic], [t('Strikethrough'), '', fmt.strike], [t('Inline code'), '', fmt.code], '-',
    [t('Heading 1'), '', fmt.h1], [t('Heading 2'), '', fmt.h2], [t('Heading 3'), '', fmt.h3], '-',
    [t('Quote'), '', fmt.quote], [t('Bulleted list'), '', fmt.ul], [t('Numbered list'), '', fmt.ol], [t('Task list'), '', fmt.task], [t('Code block'), '', fmt.block], '-',
    [t('Link'), 'Ctrl+K', fmt.link], [t('Image'), '', fmt.image], [t('Horizontal rule'), '', fmt.rule],
  ]],
  [t('View'), [
    [t('Show / Hide Preview'), '', () => change({ showPreview: !settings.showPreview })], [t('Full Screen'), 'F11', () => host.toggleFullscreen()], '-',
    [t('Increase Font Size'), 'Ctrl+=', () => zoom(1)], [t('Decrease Font Size'), 'Ctrl+-', () => zoom(-1)], [t('Reset Font Size'), 'Ctrl+0', () => zoom(0)],
    [t('Next Tab'), 'Ctrl+Tab', () => nextTab(1)], [t('Previous Tab'), 'Ctrl+Shift+Tab', () => nextTab(-1)], '-',
    radio(t('Theme: System'), settings.theme === 'system', () => change({ theme: 'system' })),
    radio(t('Theme: Light'), settings.theme === 'light', () => change({ theme: 'light' })),
    radio(t('Theme: Dark'), settings.theme === 'dark', () => change({ theme: 'dark' })),
  ]],
  [t('Preferences'), [[t('Settings...'), 'Ctrl+,', () => openSettings()]]],
  [t('Help'), [[t('About VeloMD'), '', about]]],
];

let openMenu = null;
let openIndex = -1;
function closeMenu() {
  document.querySelector('.dropdown')?.remove();
  openMenu?.classList.remove('open');
  openMenu = null;
}
function showMenu(btn, index) {
  closeMenu();
  openMenu = btn;
  openIndex = index;
  btn.classList.add('open');
  const box = document.createElement('div');
  box.className = 'dropdown';
  for (const it of menus()[index][1]) {
    if (it === '-') { box.append(document.createElement('hr')); continue; }
    const [label, key, run] = it;
    const b = document.createElement('button');
    b.innerHTML = '<span></span><kbd></kbd>';
    b.firstChild.textContent = label;
    b.lastChild.textContent = keys(key);
    b.addEventListener('click', () => { closeMenu(); run(); });
    box.append(b);
  }
  const r = btn.getBoundingClientRect();
  Object.assign(box.style, { left: `${r.left}px`, top: `${r.bottom + 1}px` });
  document.body.append(box);
}
/** A menu at a point (a tab's right click). Items: `[label, key, run, disabled?]` or '-'. */
function showContextMenu(x, y, items) {
  closeMenu();
  const box = document.createElement('div');
  box.className = 'dropdown';
  for (const it of items) {
    if (it === '-') { box.append(document.createElement('hr')); continue; }
    const [label, key, run, disabled] = it;
    const b = document.createElement('button');
    b.innerHTML = '<span></span><kbd></kbd>';
    b.firstChild.textContent = label;
    b.lastChild.textContent = keys(key);
    b.disabled = !!disabled;
    b.addEventListener('click', () => { closeMenu(); run(); });
    box.append(b);
  }
  document.body.append(box);
  const r = box.getBoundingClientRect();
  Object.assign(box.style, { left: `${Math.max(4, Math.min(x, innerWidth - r.width - 4))}px`, top: `${Math.max(4, Math.min(y, innerHeight - r.height - 4))}px` });
}

function buildMenus() {
  closeMenu();
  $('#menus').replaceChildren(...menus().map(([name], i) => {
    const b = document.createElement('button');
    b.textContent = name;
    b.addEventListener('click', (e) => { e.stopPropagation(); openMenu === b ? closeMenu() : showMenu(b, i); });
    b.addEventListener('mouseenter', () => openMenu && openMenu !== b && showMenu(b, i));
    return b;
  }));
}
document.addEventListener('click', closeMenu);

function buildChrome() {
  buildMenus();
  buildToolbar();
  buildQuick();
  $('#newtab').title = `${t('New File')} (Ctrl+N)`;
  $('#divider').title = t('Drag to resize');
  pv.input.placeholder = t('Search in the preview...');
  const [prev, next, close] = pv.bar.querySelectorAll('button');
  prev.title = t('Previous (Shift+Enter)');
  next.title = t('Next (Enter)');
  close.title = t('Close (Esc)');
  renderTabs();
  updateStatus();
}

// ------------------------------------------------------------------ keys
/** Zooms the editor's text: +1 / -1 steps, 0 back to the default. */
function zoom(delta) {
  change({ editorFontSize: delta === 0 ? 14 : Math.min(40, Math.max(8, settings.editorFontSize + delta)) });
}
function nextTab(by) {
  if (docs.length < 2) return;
  activate(docs[(docs.indexOf(active) + by + docs.length) % docs.length]);
}
$('#editor').addEventListener('wheel', (e) => {
  if (e.ctrlKey) { e.preventDefault(); zoom(e.deltaY < 0 ? 1 : -1); }
}, { passive: false });

document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') closeMenu();
  if (e.key === 'F11') { e.preventDefault(); host.toggleFullscreen(); return; }
  if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
  if (document.querySelector('.modal-back')) return;
  const k = e.key.toLowerCase();
  const run = {
    n: () => addDoc({}), t: () => addDoc({}), o: openDialog, s: () => saveDoc(active, { as: e.shiftKey }), w: () => closeDoc(active),
    p: exportPdf, ',': () => openSettings(), q: () => host.quit(),
    '=': () => zoom(1), '+': () => zoom(1), '-': () => zoom(-1), 0: () => zoom(0),
  }[k];
  if (run) { e.preventDefault(); run(); return; }
  if (e.key === 'Tab') { e.preventDefault(); nextTab(e.shiftKey ? -1 : 1); }
});

// ------------------------------------------------------------------ settings take effect
onChange((keys) => {
  for (const k of keys) {
    if (k === 'theme') applyTheme();
    else if (k === 'language') setLanguage(settings.language);
    else if (k === 'previewTheme') applyPreviewTheme();
    else if (['previewFont', 'previewFontSize', 'editorFont', 'editorFontSize'].includes(k)) applyFonts();
    else if (['tabSize', 'wordWrap', 'lineNumbers'].includes(k)) view.dispatch({ effects: ed.cfg.reconfigure(ed.configExtensions(settings)) });
    else if (k === 'showPreview') applyPreviewVisible();
    else if (k === 'remoteImages') renderNow(true);
  }
  if (keys.includes('showPreview') && settings.showPreview) renderNow(true);
  if (keys.includes('theme') || keys.includes('language')) buildMenus();
});
onLanguage(() => {
  buildChrome();
  updateTitle();
  view?.dispatch({ effects: ed.cfg.reconfigure(ed.configExtensions(settings)) }); // (the find panel's texts)
});

// ------------------------------------------------------------------ start
const WELCOME = {
  en: `# Welcome to VeloMD

A **Markdown** editor with a *live preview*. The preview is a real web view, so you can **select**, **copy** and **search** its text the way you do on any web page. Try double-clicking a word.

## What to try

- Click a line on the left: the preview shows its block.
- Click a block on the right: the editor shows its source line.
- \`Ctrl+F\` in the preview searches the rendered page.
- \`Ctrl+P\` saves the document as a PDF.
- [ ] a task you have not done
- [x] a task you have

> A quote runs over more than one line so that the left bar and the spacing can be judged properly.

\`\`\`rust
fn main() {
    let name = "velo";
    println!("Hello, {name}!"); // greets
}
\`\`\`

| Shortcut | Action | Notes |
|----------|--------|-------|
| \`Ctrl+S\` | Save | Writes the file |
| \`Ctrl+F\` | Find | In the editor or the preview |

---

The last paragraph, after a rule. It has a [link](https://example.com) and some **bold text** next to *italic text*.
`,
  tr: `# VeloMD'ye hoş geldiniz

Canlı önizlemeli bir **Markdown** editörü. Önizleme gerçek bir web görünümü; bu yüzden metnini bir web sayfasındaki gibi **seçebilir**, **kopyalayabilir** ve **arayabilirsiniz**. Bir kelimeye çift tıklamayı deneyin.

## Deneyin

- Soldaki bir satıra tıklayın: önizleme o bloğu gösterir.
- Sağdaki bir bloğa tıklayın: editör kaynak satırını gösterir.
- Önizlemede \`Ctrl+F\` oluşturulmuş sayfada arar.
- \`Ctrl+P\` belgeyi PDF olarak kaydeder.
- [ ] yapmadığınız bir iş
- [x] yaptığınız bir iş

> Sol çizginin ve boşlukların doğru görünüp görünmediğini anlamak için bu alıntı birden fazla satıra yayılıyor.

\`\`\`rust
fn main() {
    let name = "velo";
    println!("Merhaba, {name}!"); // selamlar
}
\`\`\`

| Kestirme | İşlem | Not |
|----------|-------|-----|
| \`Ctrl+S\` | Kaydet | Dosyayı yazar |
| \`Ctrl+F\` | Bul | Editörde ya da önizlemede |

---

Çizgiden sonraki son paragraf. Bir [bağlantı](https://example.com) ile **kalın** ve *eğik* yazı içerir.
`,
};

(async () => {
  await loadSettings();
  setLanguage(settings.language);
  view = ed.createView($('#editor'));
  setSplit(settings.split);
  applyTheme();
  applyFonts();
  buildChrome();

  const restored = await restoreSession();
  let files = [];
  try { files = await host.launchFiles(); } catch { /* not in the app */ }
  if (files.length) await openPaths(files);
  if (!docs.length) addDoc({ name: language() === 'tr' ? 'Hoşgeldiniz.md' : 'Welcome.md', text: WELCOME[language()] ?? WELCOME.en });
  if (!restored && !files.length) saveSession();

  host.onFilesToOpen((paths) => openPaths(paths));
  host.onCloseRequested(async () => { await saveSession(); });
  view.focus();
})();
