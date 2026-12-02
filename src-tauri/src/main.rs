// No console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// (ported unchanged from the iced version; not all of their functions are needed here)
#[allow(dead_code)]
mod fsx;
#[allow(dead_code)]
mod highlighted;
#[allow(dead_code)]
mod md;
#[allow(dead_code)]
mod net;
#[allow(dead_code)]
mod pdf;
#[allow(dead_code)]
mod pic;
#[allow(dead_code)]
mod syntax;
#[allow(dead_code)]
mod theme;

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::{mpsc, Arc, Mutex},
    time::{Duration, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use tauri::{Emitter, Manager};

fn mtime_ms(path: &Path) -> Option<u64> {
    let t = fs::metadata(path).ok()?.modified().ok()?;
    Some(t.duration_since(UNIX_EPOCH).ok()?.as_millis() as u64)
}

#[derive(Serialize)]
struct FileData {
    text: String,
    mtime: u64,
}

/// A text file, read as UTF-8 (invalid bytes become U+FFFD rather than an error).
#[tauri::command]
fn read_file(path: String) -> Result<FileData, String> {
    let p = Path::new(&path);
    let bytes = fs::read(p).map_err(|e| format!("{path}: {e}"))?;
    Ok(FileData { text: String::from_utf8_lossy(&bytes).into_owned(), mtime: mtime_ms(p).unwrap_or(0) })
}

/// Writes through a temporary file next to the target, so a crash never leaves half a document.
/// Returns the file's new modification time.
#[tauri::command]
fn write_file(path: String, contents: String) -> Result<u64, String> {
    fsx::atomic_write(Path::new(&path), contents.as_bytes()).map_err(|e| format!("{path}: {e}"))?;
    Ok(mtime_ms(Path::new(&path)).unwrap_or(0))
}

/// The modification time of a file (milliseconds), `None` when it is gone.
#[tauri::command]
fn stat_file(path: String) -> Option<u64> {
    mtime_ms(Path::new(&path))
}

/// Files the system handed us before the page was listening (macOS gives a double-clicked file to
/// the running app as an event, not on the command line).
#[derive(Default)]
struct Pending(Mutex<Vec<String>>);

/// The files named on the command line, and those the system opened with us.
#[tauri::command]
fn launch_files(pending: tauri::State<Pending>) -> Vec<String> {
    let mut files: Vec<String> = std::env::args().skip(1).filter(|a| !a.starts_with('-') && Path::new(a).is_file()).collect();
    if let Ok(mut p) = pending.0.lock() {
        files.append(&mut p);
    }
    files
}

/// Opens a web address or a mail link in the default program (nothing else is ever opened).
#[tauri::command]
fn open_url(app: tauri::AppHandle, url: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let lower = url.to_ascii_lowercase();
    if !(lower.starts_with("https://") || lower.starts_with("http://") || lower.starts_with("mailto:")) {
        return Err("only web and mail links are opened".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

// ------------------------------------------------------------------ settings and session

fn store_path(app: &tauri::AppHandle, name: &str) -> Result<PathBuf, String> {
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')) || name.starts_with('.') {
        return Err("bad name".into());
    }
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join(name))
}

/// A small file of the app's own (settings, the session), `None` when there is none yet.
#[tauri::command]
fn store_read(app: tauri::AppHandle, name: String) -> Result<Option<String>, String> {
    match fs::read_to_string(store_path(&app, &name)?) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
fn store_write(app: tauri::AppHandle, name: String, contents: String) -> Result<(), String> {
    let path = store_path(&app, &name)?;
    fsx::atomic_write(&path, contents.as_bytes()).map_err(|e| e.to_string())
}

// ------------------------------------------------------------------ fonts

#[derive(Serialize)]
struct Family {
    name: String,
    mono: bool,
}

/// The installed font families, each told monospace or not (the same list on every platform).
fn font_families() -> Vec<Family> {
    let db = pic::fonts();
    let mut map: std::collections::BTreeMap<String, bool> = std::collections::BTreeMap::new();
    for face in db.faces() {
        if let Some((name, _)) = face.families.first() {
            let e = map.entry(name.clone()).or_insert(false);
            *e |= face.monospaced;
        }
    }
    map.into_iter().map(|(name, mono)| Family { name, mono }).collect()
}

/// (loading the fonts takes a moment the first time: off the main thread)
#[tauri::command]
async fn list_fonts() -> Vec<Family> {
    tauri::async_runtime::spawn_blocking(font_families).await.unwrap_or_default()
}

// ------------------------------------------------------------------ PDF

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PdfArgs {
    /// Where to write.
    path: String,
    source: String,
    title: String,
    /// The document's folder (relative pictures start there).
    base_dir: Option<String>,
    body_font: Option<String>,
    mono_font: Option<String>,
    language: String,
    remote_images: bool,
}

/// Lays the document out on A4 pages and writes the PDF. Web pictures are fetched first (when the
/// user allows it), the pages are made on a worker thread.
#[tauri::command]
async fn export_pdf(args: PdfArgs) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let doc = md::Doc::parse(&args.source);
        let mut web: std::collections::HashMap<String, Arc<Vec<u8>>> = std::collections::HashMap::new();
        if args.remote_images {
            let urls: Vec<String> = doc.images().into_iter().filter(|u| matches!(pic::classify(u, None), Some(pic::Source::Web(_)))).collect();
            let handles: Vec<_> = urls
                .into_iter()
                .map(|u| std::thread::spawn(move || net::fetch(&u).ok().map(|b| (u, Arc::new(b)))))
                .collect();
            for h in handles {
                if let Ok(Some((u, b))) = h.join() {
                    web.insert(u, b);
                }
            }
        }
        let opts = pdf::Options {
            title: args.title,
            base_dir: args.base_dir.map(PathBuf::from),
            body_font: args.body_font,
            mono_font: args.mono_font,
            language: args.language,
            web_images: web,
        };
        let bytes = pdf::render(&doc, &opts)?;
        fsx::atomic_write(Path::new(&args.path), &bytes).map_err(|e| format!("{}: {e}", args.path))?;
        Ok(args.path)
    })
    .await
    .map_err(|e| e.to_string())?
}

// ------------------------------------------------------------------ watching the open files

/// inotify (through `notify`) on the folders of the open files: the page is told which files changed,
/// a moment after the last event (an editor that saves through a temporary file makes several).
#[derive(Default)]
struct Watching {
    watcher: Mutex<Option<notify::RecommendedWatcher>>,
    dirs: Mutex<HashSet<PathBuf>>,
}

fn start_watcher(app: tauri::AppHandle) -> Result<notify::RecommendedWatcher, String> {
    use notify::EventKind;
    let (tx, rx) = mpsc::channel::<PathBuf>();
    std::thread::spawn(move || {
        while let Ok(first) = rx.recv() {
            let mut paths: HashSet<PathBuf> = HashSet::from([first]);
            while let Ok(more) = rx.recv_timeout(Duration::from_millis(120)) {
                paths.insert(more);
            }
            let list: Vec<String> = paths.into_iter().map(|p| p.to_string_lossy().into_owned()).collect();
            let _ = app.emit("files-changed", list);
        }
    });
    notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if let Ok(ev) = res {
            if matches!(ev.kind, EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_)) {
                for p in ev.paths {
                    let _ = tx.send(p);
                }
            }
        }
    })
    .map_err(|e| e.to_string())
}

/// Watches the folders of these files (and stops watching the folders no file needs any more).
#[tauri::command]
fn watch_files(app: tauri::AppHandle, state: tauri::State<Watching>, paths: Vec<String>) -> Result<(), String> {
    use notify::{RecursiveMode, Watcher};
    let wanted: HashSet<PathBuf> = paths.iter().filter_map(|p| Path::new(p).parent().map(Path::to_path_buf)).collect();
    let mut guard = state.watcher.lock().map_err(|e| e.to_string())?;
    if guard.is_none() {
        *guard = Some(start_watcher(app)?);
    }
    let watcher = guard.as_mut().expect("just made");
    let mut dirs = state.dirs.lock().map_err(|e| e.to_string())?;
    for gone in dirs.difference(&wanted).cloned().collect::<Vec<_>>() {
        let _ = watcher.unwatch(&gone);
        dirs.remove(&gone);
    }
    for new in wanted.difference(&dirs.clone()) {
        // (a folder that cannot be watched is simply left to the slow check the page also does)
        if watcher.watch(new, RecursiveMode::NonRecursive).is_ok() {
            dirs.insert(new.clone());
        }
    }
    Ok(())
}

/// macOS: the app menu and a small Edit menu. The default menu would bind Cmd+W (close the window) and
/// Cmd+Z / Cmd+Shift+Z (the web view's own undo) before the page sees them; the page closes tabs with Cmd+W
/// and CodeMirror keeps the undo history. (Compiled on every system so that it is checked, used on macOS.)
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn mac_menu(app: &tauri::AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{Menu, PredefinedMenuItem, Submenu};
    let app_menu = Submenu::with_items(
        app,
        "VeloMD",
        true,
        &[
            &PredefinedMenuItem::about(app, None, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::services(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::hide(app, None)?,
            &PredefinedMenuItem::hide_others(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::quit(app, None)?,
        ],
    )?;
    let edit = Submenu::with_items(
        app,
        "Edit",
        true,
        &[
            &PredefinedMenuItem::cut(app, None)?,
            &PredefinedMenuItem::copy(app, None)?,
            &PredefinedMenuItem::paste(app, None)?,
            &PredefinedMenuItem::select_all(app, None)?,
        ],
    )?;
    Menu::with_items(app, &[&app_menu, &edit])
}

fn main() {
    let app = tauri::Builder::default()
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_menu(mac_menu(app.handle())?)?;
            let _ = app;
            Ok(())
        })
        .manage(Watching::default())
        .manage(Pending::default())
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            // A second launch: its files open here, and this window comes forward.
            let files: Vec<String> = argv.into_iter().skip(1).filter(|a| !a.starts_with('-') && Path::new(a).is_file()).collect();
            let _ = app.emit("open-files", files);
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        // The window comes back as it was left: size, place, maximized or full screen.
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(
                    tauri_plugin_window_state::StateFlags::SIZE
                        | tauri_plugin_window_state::StateFlags::POSITION
                        | tauri_plugin_window_state::StateFlags::MAXIMIZED
                        | tauri_plugin_window_state::StateFlags::FULLSCREEN,
                )
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            read_file, write_file, stat_file, launch_files, open_url, store_read, store_write, list_fonts, export_pdf, watch_files
        ])
        .build(tauri::generate_context!())
        .expect("VeloMD could not start");

    app.run(|app, event| {
        // macOS: "Open with VeloMD" / a double click in the Finder arrives as an event.
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Opened { urls } = &event {
            let files: Vec<String> = urls
                .iter()
                .filter_map(|u| u.to_file_path().ok())
                .filter(|p| p.is_file())
                .map(|p| p.to_string_lossy().into_owned())
                .collect();
            if !files.is_empty() {
                if let Ok(mut p) = app.state::<Pending>().0.lock() {
                    p.extend(files.iter().cloned());
                }
                let _ = app.emit("open-files", files);
            }
        }
        let _ = (app, &event);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_font_list_has_families_and_knows_which_are_monospace() {
        let fonts = font_families();
        assert!(!fonts.is_empty(), "no fonts found");
        assert!(fonts.windows(2).all(|w| w[0].name <= w[1].name), "sorted by name");
        assert!(fonts.iter().any(|f| f.mono), "at least one monospace family (DejaVu Sans Mono, Consolas, Menlo ...)");
        assert!(fonts.iter().any(|f| !f.mono));
    }
}
