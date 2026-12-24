#!/usr/bin/env bash
# Coloca o Electron (o Chromium do navegador embutido das cenas) em
# apps/desktop/src-tauri/vendor/<sistema>/electron/, de onde o empacotamento
# o leva para dentro do AppImage, do .deb e do instalador do Windows. Assim
# quem instala o Lumen não precisa instalar navegador nenhum.
#
#   scripts/vendor-electron.sh linux
#   scripts/vendor-electron.sh windows   # Git Bash (unzip, 7-Zip ou PowerShell)
#
# O arquivo baixado é conferido com a lista oficial SHASUMS256.txt da mesma
# versão. O Electron é MIT; as licenças do Chromium vão junto
# (LICENSES.chromium.html).
set -euo pipefail

cd "$(dirname "$0")/.."
VERSION=45.8.2
VENDOR=apps/desktop/src-tauri/vendor
BASE=https://github.com/electron/electron/releases/download/v$VERSION
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

extract() { # zip destino
  if command -v unzip >/dev/null; then
    unzip -q "$1" -d "$2"
  elif command -v 7z >/dev/null; then
    7z x -y -o"$2" "$1" >/dev/null
  else
    powershell -NoProfile -Command "Expand-Archive -Force -LiteralPath '$1' -DestinationPath '$2'"
  fi
}

get() { # sistema plataforma
  local os=$1 zip="electron-v$VERSION-$2-x64.zip"
  local out=$VENDOR/$os/electron
  if [ -f "$out/LUMEN-VERSION" ] && [ "$(cat "$out/LUMEN-VERSION")" = "$VERSION" ]; then
    echo "o Electron $VERSION já está em $out"
    return
  fi
  curl -fsSL -o "$TMP/SHASUMS256.txt" "$BASE/SHASUMS256.txt"
  echo "baixando $zip"
  curl -fL --progress-bar -o "$TMP/$zip" "$BASE/$zip"
  (cd "$TMP" && grep " \*$zip\$" SHASUMS256.txt | sha256sum -c - >/dev/null) || {
    echo "SHA-256 não confere: $zip" >&2
    exit 1
  }
  rm -rf "$out"
  mkdir -p "$out"
  extract "$TMP/$zip" "$out"
  # Só os idiomas que o Lumen usa (os outros somam uns 40 MB) e sem o app de
  # exemplo do Electron.
  find "$out/locales" -name '*.pak' ! -name 'pt-BR.pak' ! -name 'en-US.pak' -delete
  rm -f "$out/resources/default_app.asar"  # o app do Lumen vai em resources/app
  echo "$VERSION" > "$out/LUMEN-VERSION"
  echo "pronto: $out"
}

case "${1:-}" in
  linux) get linux linux ;;
  windows) get windows win32 ;;
  *) echo "uso: $0 linux|windows" >&2; exit 1 ;;
esac
