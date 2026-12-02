# Changelog

## 0.1.1 - 2026-12-02

- The window comes back the way it was left: its size and place, and whether it was maximized or full screen.
- `F11` (View > Full Screen) toggles full screen; the app sets it itself so that it can be remembered (a
  full screen made by the window manager is invisible to the app on Linux).

## 0.1.0 - 2026-11-27

VeloMD as a Tauri app: the iced version's editor rebuilt as a web page (CodeMirror 6) around a real web view
preview, with the Rust code for PDF export carried over.

- Preview in the system web view with GitHub's layout: select, copy, search, links, pictures and keyboard
  scrolling like on any web page; eight themes; clicking jumps between editor and preview.
- Editor with Markdown colors, toolbar, find and replace, folding; several cursors (Ctrl+click, Ctrl+D,
  Ctrl+Shift+L, Ctrl+Alt+Up / Down, Alt+drag); zoom.
- Tabs with a context menu, hot exit, autosave, inotify watching of the open files, a guard against saving
  over a file somebody else changed.
- PDF export on A4 (outline, colored wrapped code, tables, pictures, links, page numbers).
- Turkish and English interface, light / dark / system theme, settings panel, one window per user, drag and
  drop of files.
- .deb, .rpm, AppImage and a tarball with an installer (`scripts/package.sh`); `THIRD-PARTY-LICENSES.txt`
  (Rust crates and npm packages) ships with them.
- Prepared for Windows (NSIS .exe, .msi) and macOS (universal .dmg), built by CI (`.github/workflows/`): fonts for
  the PDF and the font lists come from one cross-platform database, shortcuts show Command / Option on a Mac, files
  opened from the Finder reach the app, a macOS menu that leaves Cmd+W and Cmd+Z to the page. Not yet built or run
  on either system.
