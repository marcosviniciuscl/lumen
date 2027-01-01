#!/usr/bin/env bash
# Coloca o ffmpeg (câmeras, celular, converter vídeo) e o poppler (PDF) em
# apps/desktop/src-tauri/vendor/windows/, de onde o instalador do Windows os leva. Assim quem
# instala o Lumen não precisa instalar nada. No Linux eles vêm do sistema que compila
# (`files` no tauri.linux.conf.json).
#
#   scripts/vendor-ffmpeg.sh windows
#
# O ffmpeg e o poppler são GPL: os avisos de licença vão junto.
set -euo pipefail

[ "${1:-}" = windows ] || { echo "uso: $0 windows" >&2; exit 1; }
cd "$(dirname "$0")/.."
OUT=apps/desktop/src-tauri/vendor/windows
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

FFMPEG_URL=https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip
POPPLER_VERSION=26.09.0-0
POPPLER_URL=https://github.com/oschwartz10612/poppler-windows/releases/download/v$POPPLER_VERSION/Release-$POPPLER_VERSION.zip

get() { # endereço arquivo
  echo "baixando $1"
  curl -fsSL --retry 3 -o "$2" "$1"
  echo "sha256 de $(basename "$1"): $(sha256sum "$2" | cut -d' ' -f1)"
}

mkdir -p "$OUT"
get "$FFMPEG_URL" "$TMP/ffmpeg.zip"
7z x -y -o"$TMP/ffmpeg" "$TMP/ffmpeg.zip" >/dev/null
cp "$(find "$TMP/ffmpeg" -name ffmpeg.exe | head -1)" "$OUT/ffmpeg.exe"
cp "$(find "$TMP/ffmpeg" -name 'LICENSE*' | head -1)" "$OUT/LICENSE-ffmpeg.txt"

# O poppler fica numa pasta só dele: as DLLs que ele traz não se misturam com as do Lumen.
get "$POPPLER_URL" "$TMP/poppler.zip"
7z x -y -o"$TMP/poppler" "$TMP/poppler.zip" >/dev/null
BIN=$(dirname "$(find "$TMP/poppler" -name pdftoppm.exe | head -1)")
rm -rf "$OUT/poppler"
mkdir -p "$OUT/poppler"
cp "$BIN"/*.dll "$BIN/pdftoppm.exe" "$BIN/pdftotext.exe" "$OUT/poppler/"
cat > "$OUT/poppler/COPYRIGHT-poppler.txt" <<'TXT'
poppler (https://poppler.freedesktop.org), compilado por https://github.com/oschwartz10612/poppler-windows
Licença: GPL-2.0-or-later.
Código-fonte: https://gitlab.freedesktop.org/poppler/poppler
TXT
echo "pronto: $OUT/ffmpeg.exe e $OUT/poppler/"
