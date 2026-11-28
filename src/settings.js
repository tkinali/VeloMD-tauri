// The user's settings: loaded once, applied everywhere, saved a moment after each change.
import * as host from './host.js';

export const DEFAULTS = {
  theme: 'system', // system | light | dark
  language: 'system', // system | en | tr
  previewTheme: null, // an id of themes.js; null until chosen (then it follows the app's shade)
  editorFont: '',
  editorFontSize: 14,
  previewFont: '',
  previewFontSize: 16,
  tabSize: 4,
  wordWrap: true,
  lineNumbers: true,
  showPreview: true,
  split: 0.5,
  autosave: false,
  autosaveDelay: 3,
  trimOnSave: false,
  remoteImages: true,
};

const FILE = 'settings.json';
export const settings = { ...DEFAULTS };
const listeners = new Set();
let timer = 0;

export async function loadSettings() {
  try {
    const raw = await host.storeRead(FILE);
    if (raw) {
      const saved = JSON.parse(raw);
      for (const k of Object.keys(DEFAULTS)) {
        if (k in saved && typeof saved[k] === typeof DEFAULTS[k] || (k === 'previewTheme' && typeof saved[k] === 'string')) settings[k] = saved[k];
      }
    }
  } catch { /* unreadable: the defaults */ }
}

/** Changes settings; everything that listens is told which keys changed. */
export function change(partial) {
  const keys = Object.keys(partial).filter((k) => settings[k] !== partial[k]);
  if (!keys.length) return;
  Object.assign(settings, partial);
  for (const f of listeners) f(keys);
  clearTimeout(timer);
  timer = setTimeout(() => host.storeWrite(FILE, JSON.stringify(settings, null, 2)).catch(() => {}), 300);
}

export const onChange = (f) => listeners.add(f);
