#!/usr/bin/env bash
# Installs VeloMD for the current user (no root needed): the program, its icon and
# a launcher entry, so it shows up in the application menu and in "Open with".
#
#   ./install.sh                  install into ~/.local
#   PREFIX=/usr/local sudo -E ./install.sh      system-wide
#   ./install.sh --uninstall      remove what was installed (same PREFIX)
#
# Works from the release tarball (files next to this script) and from a source checkout
# after `npx tauri build --no-bundle`. VeloMD needs WebKitGTK 4.1 and GTK 3 at run time
# (Fedora: webkit2gtk4.1 gtk3, Debian/Ubuntu: libwebkit2gtk-4.1-0 libgtk-3-0).
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
prefix="${PREFIX:-$HOME/.local}"
bin="$prefix/bin/velomd"
apps="$prefix/share/applications"
icons="$prefix/share/icons/hicolor"

# Where a file lives: next to this script (tarball) or in the source tree.
find_file() {
    for dir in "$here" "$here/../src-tauri/icons" "$here/../packaging" "$here/../src-tauri/target/release"; do
        [[ -f "$dir/$1" ]] && { echo "$dir/$1"; return 0; }
    done
    echo "install.sh: cannot find $1 (build first: npx tauri build --no-bundle)" >&2
    return 1
}

if [[ "${1:-}" == "--uninstall" ]]; then
    rm -f "$bin" "$apps/velomd.desktop" "$icons/256x256/apps/velomd.png" "$icons/128x128/apps/velomd.png"
    echo "removed VeloMD from $prefix (settings and the session in ~/.local/share/org.velomd.app are kept)"
    exit 0
fi

install -Dm755 "$(find_file velomd)" "$bin"
install -Dm644 "$(find_file icon.png)" "$icons/256x256/apps/velomd.png"
install -Dm644 "$(find_file 128x128.png)" "$icons/128x128/apps/velomd.png"
# The launcher must name the real binary: ~/.local/bin is not always on the desktop's PATH.
mkdir -p "$apps"
sed "s|^Exec=.*|Exec=\"$bin\" %F|" "$(find_file velomd.desktop)" > "$apps/velomd.desktop"
chmod 644 "$apps/velomd.desktop"

command -v update-desktop-database >/dev/null && update-desktop-database "$apps" 2>/dev/null || true
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q -t "$icons" 2>/dev/null || true

echo "installed: $bin"
case ":$PATH:" in
    *":$prefix/bin:"*) ;;
    *) echo "note: $prefix/bin is not on your PATH - add it to run 'velomd' from a terminal" ;;
esac
