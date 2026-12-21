#!/usr/bin/env bash
# Compila o app Android e coloca o APK junto do programa do computador
# (apps/desktop/src-tauri/android), de onde ele é distribuído para os celulares.
#
# Com apps/android/keystore.properties: versão "release" assinada com a chave
# da igreja. Sem: versão de teste (chave de depuração deste computador).
# Os celulares só aceitam atualização assinada com a MESMA chave da versão
# instalada, então escolha uma e mantenha.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
cd apps/android
if [[ -f keystore.properties ]]; then variant=release; task=assembleRelease; else variant=debug; task=assembleDebug; fi
./gradlew "$task" --console=plain -q
out="app/build/outputs/apk/$variant"
dest="$root/apps/desktop/src-tauri/android"
mkdir -p "$dest"
rm -f "$dest"/*.apk "$dest/output-metadata.json"
cp "$out/output-metadata.json" "$dest/"
apk=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["elements"][0]["outputFile"])' "$out/output-metadata.json")
cp "$out/$apk" "$dest/"
python3 - "$dest/output-metadata.json" <<'PY'
import json, sys
e = json.load(open(sys.argv[1]))["elements"][0]
print(f"App Android {e['versionName']} (código {e['versionCode']}) pronto em apps/desktop/src-tauri/android")
PY
