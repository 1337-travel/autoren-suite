#!/usr/bin/env bash
set -euo pipefail
name=sherpa-onnx-supertonic-3-tts-int8-2026-05-11
tmp=$(mktemp -d)
curl -fLsS --retry 3 "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/$name.tar.bz2" -o "$tmp/model.tar.bz2"
echo "82fa96f91c4ef8abaae3a14a3f4153facf88bed821d1f7331cec2700f432c427  $tmp/model.tar.bz2" | sha256sum -c -
tar -xjf "$tmp/model.tar.bz2" -C "$tmp"
mkdir -p "$STIMME_DATEN"
cp installer/Stimme/{voice,unicode_indexer}.bin "$STIMME_DATEN/"
find "$tmp" -name '*.int8.onnx' -exec cp -t "$STIMME_DATEN/" {} +
checks="$PWD/installer/Stimme/checksums.sha256"
(cd "$STIMME_DATEN" && sha256sum -c "$checks")
