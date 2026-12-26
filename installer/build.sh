#!/bin/bash
# Build Windows program and installer (runs under Linux)
set -e
R=$(cd "$(dirname "$0")/.." && pwd); P=${1:-release}; V=$(python3 -c "import json;print(json.load(open('$R/app/src-tauri/tauri.conf.json'))['version'])")
cp "$R/LICENSE" "$R/NOTICES.md" "$R/installer/licenses/"
cd $R/app && npx tsc --noEmit && npx vite build > /tmp/vite.log 2>&1
cd src-tauri && CARGO_TARGET_DIR=$R/target cargo build --locked --profile $P --target x86_64-pc-windows-gnu
python3 $R/installer/licenses.py
python3 $R/installer/inventory.py --inventory-only
B=$R/target/x86_64-pc-windows-gnu/$P; mkdir -p $R/dist
mkdir -p $B/Sprachdaten && cp $R/crates/style/data/*.language $R/crates/style/data/*.sentiment $R/crates/style/data/*.synonyms $R/crates/style/data/*.bin $R/crates/style/data/synonyms.py $R/crates/style/data/README.md $B/Sprachdaten/
# See installer/voice/README.txt for the speech model sources.
mkdir -p $B/Stimme && cp ${STIMME_DATEN:-/root/stimme-daten}/*.onnx ${STIMME_DATEN:-/root/stimme-daten}/{unicode_indexer,voice}.bin $R/installer/voice/*.txt $B/Stimme/
cd $R/installer && makensis -V2 -DVERSION=$V -DEXE=$B/autoren-suite.exe -DDLL=$B/WebView2Loader.dll -DLIZ=$R/installer/licenses -DSPR=$B/Sprachdaten -DSTIMME=$B/Stimme "-DOUT=$R/dist/Autoren-Suite Setup.exe" setup.nsi
# Updates reuse the installed voices.
makensis -V2 -DVERSION=$V -DEXE=$B/autoren-suite.exe -DDLL=$B/WebView2Loader.dll -DLIZ=$R/installer/licenses -DSPR=$B/Sprachdaten "-DOUT=$R/dist/Autoren-Suite Update.exe" setup.nsi
ls -la $R/dist
