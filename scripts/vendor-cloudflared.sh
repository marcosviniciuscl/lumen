#!/usr/bin/env bash
# Coloca o cloudflared (link público do quiz: túnel rápido da Cloudflare, sem conta) em
# apps/desktop/src-tauri/vendor/<sistema>/, de onde o empacotamento o leva para dentro do
# AppImage e do instalador do Windows. Assim quem instala o Lumen não precisa instalar nada.
#
#   scripts/vendor-cloudflared.sh linux     # cloudflared-linux-amd64
#   scripts/vendor-cloudflared.sh windows   # cloudflared-windows-amd64.exe
#
# Baixa a última versão publicada pela Cloudflare no GitHub (CLOUDFLARED_VERSION=2026.x.y fixa
# uma). O cloudflared é Apache 2.0: o aviso de licença vai junto.
set -euo pipefail

cd "$(dirname "$0")/.."
VENDOR=apps/desktop/src-tauri/vendor
REPO=https://github.com/cloudflare/cloudflared
VERSION=${CLOUDFLARED_VERSION:-}
if [ -n "$VERSION" ]; then BASE=$REPO/releases/download/$VERSION; else BASE=$REPO/releases/latest/download; fi
LICENSE_URL=https://raw.githubusercontent.com/cloudflare/cloudflared/master/LICENSE

get() { # sistema arquivo-no-github nome-local
  local out=$VENDOR/$1
  mkdir -p "$out"
  echo "baixando $BASE/$2"
  curl -fsSL -o "$out/$3.part" "$BASE/$2"
  mv "$out/$3.part" "$out/$3"
  chmod +x "$out/$3"
  echo "sha256 de $3: $(sha256sum "$out/$3" | cut -d' ' -f1)"
  curl -fsSL -o "$out/LICENSE-cloudflared.txt" "$LICENSE_URL" \
    || echo "cloudflared: Apache-2.0. Código-fonte: $REPO" > "$out/LICENSE-cloudflared.txt"
  echo "pronto: $out/$3"
}

case "${1:-}" in
  linux) get linux cloudflared-linux-amd64 cloudflared ;;
  windows) get windows cloudflared-windows-amd64.exe cloudflared.exe ;;
  *) echo "uso: $0 linux|windows" >&2; exit 1 ;;
esac
