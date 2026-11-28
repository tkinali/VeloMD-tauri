#!/usr/bin/env bash
# Builds everything a release needs into release/ (dist/ is the page's own build folder): the .deb, the .rpm, the AppImage and a tarball with
# an installer, each with a .sha256 file.
#
#   scripts/package.sh                 all of them
#   scripts/package.sh deb rpm         only these (deb, rpm, appimage, tarball)
#
# Build on the *oldest* distribution you want to support: the binary needs at least the glibc and
# the WebKitGTK of the machine that built it. The AppImage tools are downloaded by Tauri on first use;
# NO_STRIP is set because the `strip` inside them is too old for binaries of recent toolchains.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

want=("$@")
[ ${#want[@]} -eq 0 ] && want=(deb rpm appimage tarball)
has() { for w in "${want[@]}"; do [ "$w" = "$1" ] && return 0; done; return 1; }

version="$(sed -n 's/^  "version": "\(.*\)",/\1/p' src-tauri/tauri.conf.json | head -1)"
arch="$(uname -m)"
mkdir -p release
export NO_STRIP=true APPIMAGE_EXTRACT_AND_RUN=1

bundles=()
has deb && bundles+=(deb)
has rpm && bundles+=(rpm)
has appimage && bundles+=(appimage)
if [ ${#bundles[@]} -gt 0 ]; then
    npx tauri build --bundles "$(IFS=,; echo "${bundles[*]}")"
    # (only this version's files: the bundle folders may still hold older ones)
    has deb && cp -f "src-tauri/target/release/bundle/deb/velomd_${version}_"*.deb release/
    has rpm && cp -f "src-tauri/target/release/bundle/rpm/velomd-${version}-"*.rpm release/
    has appimage && cp -f "src-tauri/target/release/bundle/appimage/velomd_${version}_"*.AppImage release/
else
    npx tauri build --no-bundle
fi

if has tarball; then
    name="velomd-$version-$arch-linux"
    rm -rf "release/$name" "release/$name.tar.gz"
    mkdir -p "release/$name"
    cp src-tauri/target/release/velomd packaging/install.sh packaging/velomd.desktop \
       src-tauri/icons/icon.png src-tauri/icons/128x128.png LICENSE THIRD-PARTY-LICENSES.txt README.md "release/$name/"
    tar -C release -czf "release/$name.tar.gz" "$name"
    rm -rf "release/$name"
fi

(cd release && for f in *.deb *.rpm *.AppImage *.tar.gz; do [ -f "$f" ] && sha256sum "$f" > "$f.sha256"; done) 2>/dev/null || true
ls -la release
