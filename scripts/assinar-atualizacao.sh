#!/usr/bin/env bash
# Gera e assina o lumen-atualizacao.json de uma versão: o que o launcher do Lumen
# baixa para saber se há versão nova (src/bin/lumen-launcher/update.rs).
# O workflow Pacotes roda ao publicar uma tag v*.
#
# Uso: scripts/assinar-atualizacao.sh <versão> <arquivo .AppImage> <pasta de saída> [novidades]
# A chave secreta vem da variável LUMEN_UPDATE_KEY (o conteúdo do .pem de
# scripts/chave-atualizacao.sh).
set -euo pipefail

VERSION=$1
APPIMAGE=$2
OUT=$3
NOTES=${4:-}
REPO=${GITHUB_REPOSITORY:-marcosviniciuscl/lumen}
: "${LUMEN_UPDATE_KEY:?falta a variável LUMEN_UPDATE_KEY (chave secreta)}"

NAME=$(basename "$APPIMAGE")
SHA=$(sha256sum "$APPIMAGE" | cut -d' ' -f1)
SIZE=$(stat -c %s "$APPIMAGE")
URL="https://github.com/$REPO/releases/download/v$VERSION/$NAME"
PLATFORM="linux-$(uname -m)"
mkdir -p "$OUT"
JSON="$OUT/lumen-atualizacao.json"

jq -n --arg v "$VERSION" --arg n "$NOTES" --arg p "$PLATFORM" --arg u "$URL" --arg s "$SHA" --argjson z "$SIZE" \
  '{version: $v, notes: $n, platforms: {($p): {url: $u, sha256: $s, size: $z}}}' > "$JSON"

KEY=$(mktemp)
trap 'rm -f "$KEY"' EXIT
(umask 077 && printf '%s\n' "$LUMEN_UPDATE_KEY" > "$KEY")
openssl pkeyutl -sign -inkey "$KEY" -rawin -in "$JSON" | base64 -w0 > "$JSON.sig"
echo "Assinado: $JSON ($PLATFORM, $SIZE bytes)"
