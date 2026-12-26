#!/usr/bin/env bash
# Muda a versão do Lumen em todos os lugares de uma vez: Cargo.toml (e as
# crates do Lumen no Cargo.lock), package.json, package-lock.json e
# tauri.conf.json. O workflow confere que a tag bate com eles.
#
#   scripts/versao.sh             mostra a versão de agora
#   scripts/versao.sh correcao    sobe o último número  (0.2.0 → 0.2.1)
#   scripts/versao.sh novidade    sobe o do meio        (0.2.1 → 0.3.0)
#   scripts/versao.sh 1.0.0       põe esta
set -euo pipefail
cd "$(dirname "$0")/.."

now=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"$/\1/p' Cargo.toml)
[ -n "$now" ] || { echo "não achei a versão no Cargo.toml" >&2; exit 1; }
if [ $# -eq 0 ]; then
  echo "$now"
  exit 0
fi

IFS=. read -r major minor patch <<< "${now%%-*}"
case $1 in
  correcao) new="$major.$minor.$((patch + 1))" ;;
  novidade) new="$major.$((minor + 1)).0" ;;
  *) new=$1 ;;
esac
[[ $new =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "versão inválida: $new (use 1.2.3)" >&2; exit 1; }
[ "$new" != "$now" ] || { echo "já é a $now"; exit 0; }

# Cargo.toml: só a do [workspace.package].
sed -i "/^\[workspace.package\]/,/^\[/s/^version = \"$now\"$/version = \"$new\"/" Cargo.toml
# Cargo.lock: as crates do Lumen (as que não vêm de fora, sem "source").
awk -v old="$now" -v new="$new" '
  function flush() { if (block !~ /\nsource = / && block !~ /^source = /) gsub("\nversion = \"" old "\"\n", "\nversion = \"" new "\"\n", block); printf "%s", block; block = "" }
  /^\[\[package\]\]$/ { flush() }
  { block = block $0 "\n" }
  END { flush() }
' Cargo.lock > Cargo.lock.novo && mv Cargo.lock.novo Cargo.lock
# package.json e tauri.conf.json: o primeiro "version" é o do programa.
for f in apps/desktop/package.json apps/desktop/src-tauri/tauri.conf.json; do
  sed -i "0,/\"version\": \"$now\"/s//\"version\": \"$new\"/" "$f"
done
# package-lock.json: os dois primeiros (o arquivo e o pacote "").
sed -i "0,/\"version\": \"$now\"/s//\"version\": \"$new\"/; 0,/\"version\": \"$now\"/s//\"version\": \"$new\"/" apps/desktop/package-lock.json

left=$(grep -l "\"version\": \"$now\"" apps/desktop/package.json apps/desktop/src-tauri/tauri.conf.json || true)
[ -z "$left" ] || { echo "ficou a versão antiga em: $left" >&2; exit 1; }
echo "$now → $new"
