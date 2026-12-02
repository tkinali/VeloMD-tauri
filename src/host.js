// What the app needs from the outside: files, dialogs, links, the window. In the Tauri window these
// are the Rust side's commands; in a plain browser (for developing the page) they fall back to the
// web's own, so the page can be worked on without the app.
import { invoke, convertFileSrc } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { open as openDialog, save as saveDialog } from '@tauri-apps/plugin-dialog';

export const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

const FILTERS = [{ name: 'Markdown', extensions: ['md', 'markdown', 'mdown', 'mkd', 'txt'] }];
const TEXT_EXT = /\.(md|markdown|mdown|mkd|txt|text)$/i;

export const basename = (p) => p.split(/[\\/]/).pop();
export const dirname = (p) => p.replace(/[\\/][^\\/]*$/, '');
export const isTextName = (p) => TEXT_EXT.test(p);

// ------------------------------------------------------------------ small files of the app's own
export async function storeRead(name) {
  if (isTauri) return invoke('store_read', { name });
  try { return localStorage.getItem(`velomd.store.${name}`); } catch { return null; }
}
export async function storeWrite(name, text) {
  if (isTauri) return invoke('store_write', { name, contents: text });
  try { localStorage.setItem(`velomd.store.${name}`, text); } catch { /* private window */ }
  return undefined;
}

// ------------------------------------------------------------------ documents
/** Lets the user pick files; `[{ path, name, text, mtime }]`. */
export async function pickOpen() {
  if (isTauri) {
    const picked = await openDialog({ multiple: true, filters: FILTERS });
    const paths = Array.isArray(picked) ? picked : picked ? [picked] : [];
    return Promise.all(paths.map(readPath));
  }
  return new Promise((resolve) => {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = '.md,.markdown,.txt';
    input.onchange = async () => {
      const f = input.files?.[0];
      resolve(f ? [{ path: null, name: f.name, text: await f.text(), mtime: 0 }] : []);
    };
    input.click();
  });
}

export async function readPath(path) {
  const { text, mtime } = await invoke('read_file', { path });
  return { path, name: basename(path), text, mtime };
}

/** The file's modification time (ms), `null` when it is gone. Always `undefined` outside the app. */
export async function statFile(path) {
  return isTauri ? invoke('stat_file', { path }) : undefined;
}

/** Asks where to save a new document; `null` if the user cancelled. */
export async function chooseSavePath(suggested, filters = FILTERS) {
  if (!isTauri) return suggested;
  return (await saveDialog({ defaultPath: suggested, filters })) ?? null;
}

/** Writes `text` to `path`; the new modification time. Outside the app it is a download. */
export async function writeText(path, text) {
  if (isTauri) return invoke('write_file', { path, contents: text });
  const a = document.createElement('a');
  a.href = URL.createObjectURL(new Blob([text], { type: 'text/markdown' }));
  a.download = basename(path);
  a.click();
  URL.revokeObjectURL(a.href);
  return 0;
}

export async function launchFiles() {
  return isTauri ? invoke('launch_files') : [];
}

export async function listFonts() {
  return isTauri ? invoke('list_fonts') : [{ name: 'monospace', mono: true }, { name: 'sans-serif', mono: false }];
}

/** Lays the document out as a PDF at `path` (the Rust side does it). */
export async function exportPdf(args) {
  if (!isTauri) throw new Error('PDF export needs the VeloMD app');
  return invoke('export_pdf', { args });
}

/** A picture's `src` as the page can load it: a file next to the document goes through Tauri's asset protocol. */
export function localSrc(dir, src) {
  if (!isTauri || !dir || /^([a-z][a-z0-9+.-]*:|\/\/|#)/i.test(src)) return src;
  // (forward slashes are fine on Windows too, and keep `C:\dir` + `pics/a.png` from mixing)
  const abs = (src.startsWith('/') ? src : `${dir}/${decodeURIComponent(src)}`).replace(/\\/g, '/');
  return convertFileSrc(abs);
}

export async function openExternal(url) {
  if (isTauri) await invoke('open_url', { url });
  else window.open(url, '_blank', 'noopener');
}

// ------------------------------------------------------------------ the window
export const setWindowTitle = (title) => {
  document.title = title;
  if (isTauri) getCurrentWindow().setTitle(title).catch(() => {});
};

/** `handler()` runs when the window is asked to close; the window closes once it has finished. */
export function onCloseRequested(handler) {
  if (!isTauri) { window.addEventListener('beforeunload', () => { handler(); }); return; }
  getCurrentWindow().onCloseRequested(async (event) => {
    event.preventDefault();
    try { await handler(); } finally { await getCurrentWindow().destroy(); }
  });
}

/** Tells the Rust side which files are open, so it can watch their folders (inotify). */
export async function watchFiles(paths) {
  if (isTauri) await invoke('watch_files', { paths }).catch(() => {});
}

/** `handler(paths)` runs when watched files changed on disk. */
export function onFilesChanged(handler) {
  if (isTauri) listen('files-changed', (e) => handler(e.payload)).catch(() => {});
}

/** Full screen on / off. The app sets it itself, so that the window comes back the same way (the system's
 *  own full-screen shortcuts are invisible to the app on Linux). */
export async function toggleFullscreen() {
  if (isTauri) {
    const w = getCurrentWindow();
    await w.setFullscreen(!(await w.isFullscreen())).catch(() => {});
  } else if (document.fullscreenElement) document.exitFullscreen();
  else document.documentElement.requestFullscreen?.();
}

/** Asks the window to close (the close handler saves the session first). */
export function quit() {
  if (isTauri) getCurrentWindow().close().catch(() => {});
  else window.close();
}

/** Files named by a second launch, and files dropped on the window. */
export function onFilesToOpen(handler) {
  if (!isTauri) return;
  listen('open-files', (e) => handler(e.payload)).catch(() => {});
  getCurrentWebview().onDragDropEvent((e) => {
    if (e.payload.type === 'drop') handler(e.payload.paths.filter(isTextName));
  }).catch(() => {});
}
