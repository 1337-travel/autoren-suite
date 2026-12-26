#!/bin/bash
# Linux-Paket (.deb) und Archiv bauen. Braucht libwebkit2gtk-4.1-dev.
set -e
R=$(cd "$(dirname "$0")/.." && pwd); V=$(python3 -c "import json;print(json.load(open('$R/app/src-tauri/tauri.conf.json'))['version'])")
cp "$R/LICENSE" "$R/NOTICES.md" "$R/installer/Lizenzen/"
cd "$R/app" && npx tsc --noEmit && npx vite build > /tmp/vite.log 2>&1
cd src-tauri && CARGO_TARGET_DIR=$R/target cargo build --locked --release
B=$R/target/release/autoren-suite; [ -f "$B" ] || B=$R/target/release/Autoren-Suite
export SUITE_TARGET=x86_64-unknown-linux-gnu
python3 "$R/installer/lizenzen.py"
python3 "$R/installer/bausteine.py" --inventory-only
D=$(mktemp -d); P=$D/autoren-suite; mkdir -p "$P"/{DEBIAN,usr/bin,usr/share/applications,usr/share/autoren-suite/Sprachdaten,usr/share/doc/autoren-suite,usr/share/icons/hicolor/128x128/apps,usr/share/icons/hicolor/256x256/apps}
install -m755 "$B" "$P/usr/bin/autoren-suite"
cp "$R"/crates/style/daten/*.sprache "$R"/crates/style/daten/*.wertung "$R"/crates/style/daten/*.synonyme "$R"/crates/style/daten/*.bin "$R"/crates/style/daten/synonyme.py "$R/crates/style/daten/LIESMICH.md" "$P/usr/share/autoren-suite/Sprachdaten/"
mkdir -p "$P/usr/share/autoren-suite/Stimme"; V0=${STIMME_DATEN:-/root/stimme-daten}; cp "$V0"/*.onnx "$V0"/{unicode_indexer,voice}.bin "$R"/installer/Stimme/*.txt "$P/usr/share/autoren-suite/Stimme/"
cp -r "$R/installer/Lizenzen" "$P/usr/share/doc/autoren-suite/"
cp "$R/app/src-tauri/icons/128x128.png" "$P/usr/share/icons/hicolor/128x128/apps/autoren-suite.png"
cp "$R/app/src-tauri/icons/128x128@2x.png" "$P/usr/share/icons/hicolor/256x256/apps/autoren-suite.png"
cat > "$P/usr/share/applications/de.autorensuite.app.desktop" <<X
[Desktop Entry]
Type=Application
Name=Autoren-Suite
Comment=Bücher schreiben, überarbeiten und setzen
Comment[en]=Write, revise and typeset books
Exec=autoren-suite
Icon=autoren-suite
Categories=Office;WordProcessor;
StartupWMClass=autoren-suite
X
cat > "$P/DEBIAN/control" <<X
Package: autoren-suite
Version: $V
Section: editors
Priority: optional
Architecture: amd64
Depends: libwebkit2gtk-4.1-0, libgtk-3-0t64 | libgtk-3-0, libc6 (>= $(objdump -T "$B" | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -1 | cut -d_ -f2))
Installed-Size: $(du -sk "$P/usr" | cut -f1)
Maintainer: Autoren-Suite <noreply@github.com>
Homepage: https://github.com/1337-travel/autoren-suite
Description: Bücher schreiben, überarbeiten und setzen
 Schreibprogramm für Romane, Sachbücher und Drehbücher. Arbeitet ohne Internet.
X
mkdir -p "$R/dist"
dpkg-deb --root-owner-group -Zxz --build "$P" "$R/dist/autoren-suite_${V}_amd64.deb"
rm -rf "$D"; ls -la "$R/dist"
