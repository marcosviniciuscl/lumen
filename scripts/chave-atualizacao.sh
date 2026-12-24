#!/usr/bin/env bash
# Cria a chave das atualizações automáticas (uma vez só, por quem publica o Lumen).
#
# - A chave SECRETA fica fora do repositório (padrão: ~/.config/lumen/chave-atualizacao.pem).
#   Guarde uma cópia: sem ela, quem já instalou o Lumen não recebe mais atualizações.
# - A chave pública vai para apps/desktop/src-tauri/chave-atualizacao.pub e entra no programa:
#   o launcher só aceita atualizações assinadas por ela.
#
# Depois, ponha a secreta no GitHub (o workflow Pacotes assina com ela):
#   gh secret set LUMEN_UPDATE_KEY < ~/.config/lumen/chave-atualizacao.pem
set -euo pipefail
cd "$(dirname "$0")/.."

SECRET="${1:-$HOME/.config/lumen/chave-atualizacao.pem}"
PUB=apps/desktop/src-tauri/chave-atualizacao.pub

if [ -e "$SECRET" ]; then
  echo "Já existe $SECRET: não vou trocar (com outra chave, quem já instalou não atualiza mais)."
  exit 1
fi
command -v openssl >/dev/null || { echo "Precisa do openssl."; exit 1; }

mkdir -p "$(dirname "$SECRET")"
(umask 077 && openssl genpkey -algorithm ed25519 -out "$SECRET")
KEY=$(openssl pkey -in "$SECRET" -pubout -outform DER | tail -c 32 | base64 -w0)

cat > "$PUB" <<FIM
# Chave pública das atualizações automáticas (Ed25519, em base64).
# Quem cria é scripts/chave-atualizacao.sh; a chave secreta fica fora do
# repositório (no GitHub, como o segredo LUMEN_UPDATE_KEY).
# Sem chave aqui, o Lumen não procura atualizações.
$KEY
FIM

echo "Pronto."
echo "  Chave secreta: $SECRET (guarde uma cópia; nunca no repositório)"
echo "  Chave pública: $PUB (vai no próximo commit)"
echo
echo "Agora ponha a secreta no GitHub:"
echo "  gh secret set LUMEN_UPDATE_KEY < $SECRET"
