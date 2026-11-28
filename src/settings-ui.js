// The settings panel: every change takes effect at once and is saved.
import { t } from './i18n.js';
import { settings, change } from './settings.js';
import { THEMES } from './themes.js';
import * as host from './host.js';

let fonts = null;
const loadFonts = async () => (fonts ??= await host.listFonts().catch(() => []));

function el(tag, props = {}, ...kids) {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...kids);
  return e;
}

function row(label, control, sub) {
  const lbl = el('div', { className: 'lbl' }, label);
  if (sub) lbl.append(el('small', { textContent: sub }));
  return el('div', { className: 'row' }, lbl, control);
}

function toggle(key) {
  const input = el('input', { type: 'checkbox', checked: settings[key] });
  input.addEventListener('change', () => change({ [key]: input.checked }));
  return el('label', { className: 'switch' }, input, el('span'));
}

function select(key, options, parse = (v) => v) {
  const s = el('select');
  for (const [value, label] of options) s.append(el('option', { value, textContent: label, selected: String(settings[key] ?? '') === String(value) }));
  s.addEventListener('change', () => change({ [key]: parse(s.value) }));
  return s;
}

function number(key, min, max) {
  const input = el('input', { type: 'number', min, max, value: settings[key] });
  input.addEventListener('change', () => {
    const v = Math.min(max, Math.max(min, Math.round(Number(input.value)) || settings[key]));
    input.value = v;
    change({ [key]: v });
  });
  return input;
}

function fontSelect(key, all) {
  const list = (fonts ?? []).filter((f) => all || f.mono).map((f) => f.name);
  const current = settings[key];
  if (current && !list.includes(current)) list.unshift(current);
  return select(key, [['', t('System default')], ...list.map((n) => [n, n])]);
}

export async function openSettings() {
  if (document.querySelector('.settings')) return;
  await loadFonts();
  const back = el('div', { className: 'modal-back' });
  const box = el('div', { className: 'modal settings', role: 'dialog' });
  back.append(box);

  const close = () => { document.removeEventListener('keydown', onKey, true); back.remove(); };
  function onKey(e) { if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); close(); } }
  document.addEventListener('keydown', onKey, true);
  back.addEventListener('mousedown', (e) => { if (e.target === back) close(); });

  function fill() {
    const closeBtn = el('button', { className: 'btn', textContent: t('Close') });
    closeBtn.addEventListener('click', close);
    const body = el('div', { className: 'body' });
    const sec = (name) => body.append(el('h3', { textContent: name }));

    sec(t('APP'));
    const lang = select('language', [['system', t('System')], ['en', 'English'], ['tr', 'Türkçe']]);
    lang.addEventListener('change', () => queueMicrotask(fill)); // (the panel speaks the new language)
    body.append(
      row(t('Language'), lang),
      row(t('Theme'), select('theme', [['system', t('System')], ['dark', t('Dark')], ['light', t('Light')]])),
      row(t('Autosave'), toggle('autosave')),
      row(t('Autosave delay'), select('autosaveDelay', [1, 2, 3, 5, 10, 30].map((s) => [s, t('{} s', s)]), Number)),
      row(t('Trim on save'), toggle('trimOnSave'), t('Remove spaces and tabs at line ends')),
    );

    sec(t('EDITOR'));
    body.append(
      row(t('Editor font'), fontSelect('editorFont', false)),
      row(t('Font size'), number('editorFontSize', 8, 40)),
      row(t('Tab size'), select('tabSize', [2, 3, 4, 8].map((n) => [n, String(n)]), Number)),
      row(t('Line numbers'), toggle('lineNumbers')),
      row(t('Word wrap'), toggle('wordWrap')),
    );

    sec(t('PREVIEW'));
    const current = settings.previewTheme ?? (document.documentElement.dataset.theme === 'dark' ? 'github-dark' : 'github-light');
    const themeSel = select('previewTheme', THEMES.map((th) => [th.id, th.name]));
    themeSel.value = current;
    body.append(
      row(t('Show preview'), toggle('showPreview')),
      row(t('Preview theme'), themeSel),
      row(t('Preview font'), fontSelect('previewFont', true)),
      row(t('Preview font size'), number('previewFontSize', 10, 32)),
      row(t('Web pictures'), toggle('remoteImages'), t('Fetched from the web, kept a week on disk')),
    );

    box.replaceChildren(
      el('header', {}, el('h2', { textContent: t('Settings...').replace('...', '') }), closeBtn),
      body,
    );
  }
  fill();
  document.body.append(back);
  box.querySelector('select')?.focus();
}
