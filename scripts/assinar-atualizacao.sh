#!/usr/bin/env bash
# Gera e assina o lumen-atualizacao.json de uma versão: o que o launcher do Lumen
# baixa para saber se há versão nova (src/bin/lumen-launcher/update.rs).
# O workflow Pacotes roda ao publicar uma tag v*.
#
# Uso: scripts/assinar-atualizacao.sh <versão> <pasta de saída> <novidades> <pacotes...>
# Cada pacote vira um sistema no JSON: .AppImage é o Linux, .exe é o Windows.
# A chave secreta vem da variável LUMEN_UPDATE_KEY (o conteúdo do .pem de
# scripts/chave-atualizacao.sh).
set -euo pipefail

VERSION=$1
OUT=$2
NOTES=$3
shift 3
REPO=${GITHUB_REPOSITORY:-marcosviniciuscl/lumen}
: "${LUMEN_UPDATE_KEY:?falta a variável LUMEN_UPDATE_KEY (chave secreta)}"

mkdir -p "$OUT"
JSON="$OUT/lumen-atualizacao.json"
jq -n --arg v "$VERSION" --arg n "$NOTES" '{version: $v, notes: $n, platforms: {}}' > "$JSON"

for FILE in "$@"; do
  case "$FILE" in
    *.AppImage) PLATFORM=linux-x86_64 ;;
    *.exe) PLATFORM=windows-x86_64 ;;
    *) echo "não sei de que sistema é: $FILE" >&2; exit 1 ;;
  esac
  URL="https://github.com/$REPO/releases/download/v$VERSION/$(basename "$FILE")"
  jq --arg p "$PLATFORM" --arg u "$URL" --arg s "$(sha256sum "$FILE" | cut -d' ' -f1)" --argjson z "$(stat -c %s "$FILE")" \
    '.platforms[$p] = {url: $u, sha256: $s, size: $z}' "$JSON" > "$JSON.novo"
  mv "$JSON.novo" "$JSON"
done

KEY=$(mktemp)
trap 'rm -f "$KEY"' EXIT
(umask 077 && printf '%s\n' "$LUMEN_UPDATE_KEY" > "$KEY")
openssl pkeyutl -sign -inkey "$KEY" -rawin -in "$JSON" | base64 -w0 > "$JSON.sig"
echo "Assinado: $JSON ($(jq -r '.platforms | keys | join(", ")' "$JSON"))"
