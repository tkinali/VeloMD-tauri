# VeloMD (Tauri)

A Markdown editor with a live preview. The window is a web page shown by the system's web view
(WebKitGTK on Linux); a Rust back end does the files, the fonts and the PDF. The preview is real HTML,
so selecting, copying, searching and keyboard scrolling behave like on any web page.

## Features

- Split view with a draggable divider; a click in the editor shows that line's block in the preview (with a
  marker bar), a click in the preview shows its source line in the editor. Scrolling one never moves the other.
- Preview: GitHub's layout, eight themes (GitHub Light/Dark, Solarized Light/Dark, Monokai, Dracula, Nord,
  One Dark), colored code, pictures from files and from the web, `Ctrl+F` search with marked hits.
- Editor: CodeMirror 6 with Markdown colors, a formatting toolbar, find and replace (`Ctrl+F`, `Ctrl+H`, `F3`; the
  panel speaks Turkish too), folding, undo, zoom (`Ctrl+=`, `Ctrl+-`, `Ctrl+0`, `Ctrl+wheel`).
- Several cursors: `Ctrl+click` adds one, `Ctrl+D` takes the next occurrence of the selection, `Ctrl+Shift+L` all of
  them, `Ctrl+Alt+Up` / `Down` adds a cursor on the line above / below, `Alt`+drag selects a column.
- Tabs (right click: close others / to the right / all, copy the file path, reload); **hot exit** (unsaved work, even of untitled tabs, comes back after a restart or a crash);
  **autosave**; changes made to an open file by someone else are noticed at once (inotify: reload, or keep yours); saving over
  a file that changed asks first.
- **PDF export** (`Ctrl+P`), the same A4 layout as the iced version: selectable text, outline, colored wrapped
  code, wrapping tables, pictures (web and SVG too), links, page numbers.
- The window reopens as it was left (size, place, maximized, full screen; `F11` toggles full screen).
- Turkish and English interface, light / dark / system theme, settings panel (`Ctrl+,`), one window per user
  (a second launch opens its files in the first), files can be dropped on the window.

## Layout

- `src/` — the page: `main.js` (the app), `editor.js` (CodeMirror), `md.js` (markdown-it + DOMPurify, blocks carry
  their source lines), `host.js` (everything that leaves the page), `settings.js`, `settings-ui.js`, `dialogs.js`,
  `i18n.js` (English text is the key, Turkish table), `themes.js`, `style.css`, `preview-theme.css`.
- `src-tauri/` — the Rust side: file and settings commands, font list, PDF export. `md/`, `syntax/`, `pdf/`,
  `pic.rs`, `net.rs` are the modules of `../velomd-rs` (with their tests: `cargo test` in `src-tauri`).
  The content security policy and the picture scope are in `tauri.conf.json`.
- `tools/check-i18n.mjs` — every text passed through `t('...')` has a Turkish one.

Settings and the session live in the app's data folder (`~/.local/share/org.velomd.app/`).

## Build and run

Needs Node, Rust and (Fedora) `webkit2gtk4.1-devel libsoup3-devel librsvg2-devel`.

    npm install
    npx tauri build --no-bundle        # -> src-tauri/target/release/velomd
    ./src-tauri/target/release/velomd notes.md

`npm run dev` serves the page alone on http://localhost:1420 for working on it in a browser (files and PDF
need the app; settings and the session are kept in the browser's storage then).

## Security notes

The document's HTML is sanitized (DOMPurify, no `style` attributes) and the page's content security policy
allows no scripts but its own, so a document cannot reach the Rust commands. Only web and mail links are
opened. Pictures next to the document are read through Tauri's asset protocol, limited to image file names.

## Platforms

| | Linux | Windows | macOS |
|---|---|---|---|
| Built and run by hand | yes (Fedora 44, X11) | **no** | **no** |
| Built by CI | yes | yes (first run pending) | yes (first run pending) |
| Packages | `.deb`, `.rpm`, `.AppImage`, tarball | NSIS `.exe`, `.msi` | universal `.dmg` |
| Web view | WebKitGTK 4.1 | WebView2 | WKWebView |

The Windows and macOS builds exist so far only as CI workflows (`.github/workflows/`): this code was written on
Linux and nobody has run VeloMD on the other two. What was done for them: fonts for the PDF and the font lists
come from one cross-platform font database (not fontconfig), the MSVC fix for `tree-sitter-scss` is vendored,
shortcuts are shown with Command / Option symbols on a Mac, a file opened from the Finder reaches the app
(`RunEvent::Opened`), and `tauri.windows.conf.json` / `tauri.macos.conf.json` hold the platform differences
(display name `VeloMD`, installer languages, minimum macOS 11). Expect to fix small things on the first runs.

The Windows and macOS builds are **not signed**: Windows SmartScreen shows "unknown publisher" and macOS
Gatekeeper refuses an unsigned download (open it once with right click > Open, or run
`xattr -dr com.apple.quarantine /Applications/VeloMD.app`).

## Packaging

`scripts/package.sh` (Linux) builds `release/velomd_<version>_amd64.deb`, `velomd-<version>-1.x86_64.rpm`, an
AppImage and a tarball with `install.sh` (user-level install, `--uninstall` to remove), each with a `.sha256`.
Pass `deb rpm appimage tarball` to pick some. The bundles come from Tauri's bundler (`tauri.conf.json`, the
launcher entry is `packaging/velomd.desktop.hbs`); the AppImage tools are downloaded by Tauri on first use. The
package is called `velomd`, like the iced version's, so one replaces the other. Build on the oldest distribution
you want to support (glibc and WebKitGTK of the build machine are the minimum).

On Windows and macOS `npx tauri build` makes the installers (targets per platform are in the overlay files);
`.github/workflows/release.yml` does all three platforms when a tag like `v0.2.0` is pushed (or by hand from the
Actions tab as a dry run) and publishes a GitHub release with the notes from `CHANGELOG.md`.

### Releasing

1. Change the version in `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and `package.json`, add a
   `## <version> - <date>` section to `CHANGELOG.md`, regenerate the license list
   (`python3 scripts/third_party_licenses.py`).
2. Push the tag (`git tag v0.2.0 && git push --tags`).
3. To sign: Windows needs a code-signing certificate (`bundle.windows.certificateThumbprint` or a signing
   command), macOS an Apple Developer ID and notarization (`APPLE_CERTIFICATE`, `APPLE_ID`, ... secrets, see
   <https://tauri.app/distribute/sign/>); without them the installers are unsigned.

`THIRD-PARTY-LICENSES.txt` lists the Rust crates (Linux, Windows and macOS together) and the npm packages that
are bundled, with their license texts; it ships in the deb, the rpm and the tarball.

## Not done yet (compared with ../velomd-rs)

The minimap (not wanted). The editor's find and replace panel is CodeMirror's (not VeloEdit's). Dropping files on
the window is written but was not tried. Everything under "Platforms" for Windows and macOS.
