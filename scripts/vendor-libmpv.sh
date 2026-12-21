#!/usr/bin/env bash
# Coloca a libmpv (vídeo do telão nativo) em apps/desktop/src-tauri/vendor/,
# de onde o empacotamento a leva para dentro do AppImage e do instalador do
# Windows. Assim quem instala o Lumen não precisa instalar mais nada.
#
#   scripts/vendor-libmpv.sh linux     # a do sistema, se houver; senão baixa a do Debian 13
#   scripts/vendor-libmpv.sh windows   # baixa a libmpv-2.dll (mpv-winbuild-cmake)
#
# A libmpv é GPL: o pacote que a contém segue a GPL (o código do Lumen
# continua MIT). O aviso de licença vai junto, em vendor/<sistema>/.
set -euo pipefail

cd "$(dirname "$0")/.."
VENDOR=apps/desktop/src-tauri/vendor
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

DEB_URL=https://deb.debian.org/debian/pool/main/m/mpv/libmpv2_0.40.0-3+deb13u1_amd64.deb
DEB_SHA256=62e6dca41f7b28a6d5e28ce9e15ebb7c27dae0f0b194df4715816ab0720e49a4
WIN_URL=https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/20261210/mpv-dev-x86_64-20261210-git-afd386480c.7z
# Opcional: confere a DLL baixada (exporte LIBMPV_WIN_SHA256=...).
WIN_SHA256=${LIBMPV_WIN_SHA256:-}

check() { # arquivo sha256
  [ -z "$2" ] && { echo "sha256 de $(basename "$1"): $(sha256sum "$1" | cut -d' ' -f1)"; return; }
  echo "$2  $1" | sha256sum -c - >/dev/null || { echo "SHA-256 não confere: $1" >&2; exit 1; }
}

linux() {
  local out=$VENDOR/linux
  mkdir -p "$out"
  rm -f "$out"/libmpv.so*
  # A do sistema combina com as outras bibliotecas desta máquina (e o
  # AppImage leva todas juntas). Ex.: Ubuntu 22.04 → apt install libmpv1.
  local sys
  sys=$(ldconfig -p 2>/dev/null | grep -oE '/[^ ]*libmpv\.so\.[12]$' | sort -r | head -1 || true)
  if [ -n "$sys" ]; then
    echo "usando a libmpv do sistema: $sys"
    cp -L "$sys" "$out/libmpv.so"
    local doc
    doc=$(ls /usr/share/doc/libmpv*/copyright 2>/dev/null | head -1 || true)
    [ -n "$doc" ] && cp "$doc" "$out/COPYRIGHT-libmpv.txt"
  else
    echo "baixando $DEB_URL"
    curl -fsSL -o "$TMP/libmpv.deb" "$DEB_URL"
    check "$TMP/libmpv.deb" "$DEB_SHA256"
    mkdir -p "$TMP/x"
    (cd "$TMP" && ar x libmpv.deb && tar -xf data.tar.* -C x)
    cp -L "$TMP"/x/usr/lib/x86_64-linux-gnu/libmpv.so.2 "$out/libmpv.so"
    cp "$TMP/x/usr/share/doc/libmpv2/copyright" "$out/COPYRIGHT-libmpv.txt"
  fi
  [ -f "$out/COPYRIGHT-libmpv.txt" ] || echo "libmpv: GPL-2.0-or-later. Código-fonte: https://github.com/mpv-player/mpv" > "$out/COPYRIGHT-libmpv.txt"
  # As bibliotecas de que ela precisa têm que estar nesta máquina para o
  # AppImage levá-las junto.
  if ldd "$out/libmpv.so" | grep -q "not found"; then
    echo "faltam bibliotecas da libmpv nesta máquina:" >&2
    ldd "$out/libmpv.so" | grep "not found" >&2
    exit 1
  fi
  echo "pronto: $out/libmpv.so"
}

windows() {
  local out=$VENDOR/windows
  mkdir -p "$out"
  echo "baixando $WIN_URL"
  curl -fsSL -o "$TMP/mpv.7z" "$WIN_URL"
  check "$TMP/mpv.7z" "$WIN_SHA256"
  7z x -y -o"$TMP/x" "$TMP/mpv.7z" >/dev/null
  local dll
  dll=$(find "$TMP/x" -iname 'libmpv-2.dll' | head -1)
  [ -n "$dll" ] || { echo "libmpv-2.dll não está no pacote" >&2; exit 1; }
  cp "$dll" "$out/libmpv-2.dll"
  cat > "$out/COPYRIGHT-libmpv.txt" <<'EOF'
libmpv (https://mpv.io), compilada por https://github.com/shinchiro/mpv-winbuild-cmake
Licença: GPL-3.0-or-later (inclui FFmpeg e outras bibliotecas GPL).
Código-fonte: https://github.com/mpv-player/mpv e https://github.com/shinchiro/mpv-winbuild-cmake
EOF
  echo "pronto: $out/libmpv-2.dll"
}

case "${1:-}" in
  linux) linux ;;
  windows) windows ;;
  *) echo "uso: $0 linux|windows" >&2; exit 2 ;;
esac
