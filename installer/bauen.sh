#!/bin/bash
# Windows-Programm und Installer bauen (läuft unter Linux)
set -e
R=$(cd "$(dirname "$0")/.." && pwd); P=${1:-release}; V=$(python3 -c "import json;print(json.load(open('$R/app/src-tauri/tauri.conf.json'))['version'])")
cp "$R/LICENSE" "$R/NOTICES.md" "$R/installer/Lizenzen/"
cd $R/app && npx tsc --noEmit && npx vite build > /tmp/vite.log 2>&1
cd src-tauri && CARGO_TARGET_DIR=$R/target cargo build --locked --profile $P --target x86_64-pc-windows-gnu
python3 $R/installer/lizenzen.py
python3 $R/installer/bausteine.py --inventory-only
B=$R/target/x86_64-pc-windows-gnu/$P; mkdir -p $R/dist
mkdir -p $B/Sprachdaten && cp $R/crates/style/daten/*.sprache $R/crates/style/daten/*.wertung $R/crates/style/daten/*.synonyme $R/crates/style/daten/*.bin $R/crates/style/daten/synonyme.py $R/crates/style/daten/LIESMICH.md $B/Sprachdaten/
# Modelle der Vorlesestimme, siehe installer/Stimme/LIESMICH.txt
mkdir -p $B/Stimme && cp ${STIMME_DATEN:-/root/stimme-daten}/*.onnx ${STIMME_DATEN:-/root/stimme-daten}/{unicode_indexer,voice}.bin $R/installer/Stimme/*.txt $B/Stimme/
cd $R/installer && makensis -V2 -DVERSION=$V -DEXE=$B/autoren-suite.exe -DDLL=$B/WebView2Loader.dll -DLIZ=$R/installer/Lizenzen -DSPR=$B/Sprachdaten -DSTIMME=$B/Stimme "-DOUT=$R/dist/Autoren-Suite Setup.exe" setup.nsi
# Update für bestehende Installationen: ohne die Stimme, sonst gleich
makensis -V2 -DVERSION=$V -DEXE=$B/autoren-suite.exe -DDLL=$B/WebView2Loader.dll -DLIZ=$R/installer/Lizenzen -DSPR=$B/Sprachdaten "-DOUT=$R/dist/Autoren-Suite Update.exe" setup.nsi
ls -la $R/dist
