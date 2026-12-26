#!/usr/bin/env bash
# Arruma o AppImage feito pelo Tauri e o recomprime. Rode depois do `tauri build`
# e antes de assinar a atualização:
#
#   scripts/finalizar-appimage.sh target/release/bundle/appimage/Lumen_0.2.1_amd64.AppImage
#
# 1. Tira os plugins do GStreamer que derrubam a tela (veja abaixo).
# 2. O AppRun passa a valer também extraído (o Lumen instalado).
# 3. Recomprime no máximo do zstd (nível 22, blocos de 1 MB): uns 6% menor que o
#    padrão do appimagetool (nível 15, blocos de 128 KB), e extrai tão rápido
#    quanto. O runtime (o começo do arquivo) fica o mesmo. Usa o mksquashfs que
#    vem dentro do linuxdeploy-plugin-appimage que o Tauri já baixou (nada de fora).
set -euo pipefail

img=${1:?uso: scripts/finalizar-appimage.sh Lumen.AppImage [Lumen.AppDir]}
img=$(realpath "$img")
dir=$(realpath "${2:-$(dirname "$img")/Lumen.AppDir}")
[ -x "$dir/AppRun" ] || { echo "não achei a pasta do pacote ($dir)" >&2; exit 1; }

plugin=""
for p in "$(dirname "$img")"/tools/linuxdeploy-plugin-appimage*.AppImage \
         "${XDG_CACHE_HOME:-$HOME/.cache}"/tauri/linuxdeploy-plugin-appimage*/*.AppImage; do
  if [ -f "$p" ]; then plugin=$p; break; fi
done
[ -n "$plugin" ] || { echo "não achei o linuxdeploy-plugin-appimage do Tauri" >&2; exit 1; }

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
(cd "$work" && "$plugin" --appimage-extract >/dev/null)
mksquashfs=$work/squashfs-root/appimagetool-prefix/usr/bin/mksquashfs
[ -x "$mksquashfs" ] || { echo "o plugin não trouxe o mksquashfs" >&2; exit 1; }

# O linuxdeploy copia todos os plugins do GStreamer do sistema. Estes abrem, no
# processo da tela (WebKit, GTK 3), coisas que derrubam o processo: o `ges`
# carrega um Python embutido (sem a biblioteca do Python, ele aborta: o telão
# caía ao tocar um vídeo) e o `gtk4` põe o GTK 4 junto do GTK 3. Nenhum serve
# para tocar vídeo. Saem eles e as bibliotecas que só eles usavam.
lib=$dir/usr/lib
for p in libgstges.so libgstgtk4.so libgstpython.so; do
  rm -f "$lib/gstreamer-1.0/$p"
done
for l in "$lib"/libges-1.0.so* "$lib"/libpython3*.so* "$lib"/libgtk-4.so*; do
  [ -e "$l" ] || continue
  name=$(basename "$l")
  users=$(find "$dir" -type f \( -name '*.so*' -o -perm -u+x \) ! -path "$l" -print0 \
    | xargs -0 grep -l --binary-files=binary -F "$name" 2>/dev/null | head -1 || true)
  if [ -z "$users" ]; then rm -f "$l"; else echo "fica $name (usado por $users)"; fi
done

# O AppRun do linuxdeploy roda os ganchos (GStreamer, GTK) contando com o APPDIR
# que o runtime define; extraído (o Lumen instalado), ninguém define. O AppRun
# passa a definir pela própria pasta, antes dos ganchos.
if grep -q '^this_dir=' "$dir/AppRun" && ! grep -q '^export APPDIR="$this_dir"$' "$dir/AppRun"; then
  sed -i '/^this_dir=/a export APPDIR="$this_dir"' "$dir/AppRun"
fi

before=$(stat -c %s "$img")
offset=$("$img" --appimage-offset)
head -c "$offset" "$img" > "$work/runtime"
"$mksquashfs" "$dir" "$work/fs" -comp zstd -Xcompression-level 22 -b 1M \
  -root-owned -noappend -no-progress -quiet >/dev/null
cat "$work/runtime" "$work/fs" > "$work/novo"
chmod 755 "$work/novo"

# Confere: o runtime acha e lê o pacote novo.
mkdir "$work/teste"
(cd "$work/teste" && "$work/novo" --appimage-extract AppRun >/dev/null)
[ -x "$work/teste/squashfs-root/AppRun" ] || { echo "o pacote recomprimido não abre" >&2; exit 1; }

mv "$work/novo" "$img"
after=$(stat -c %s "$img")
echo "AppImage: $((before / 1048576)) MB → $((after / 1048576)) MB"
