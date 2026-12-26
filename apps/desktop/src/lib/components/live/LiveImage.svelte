<script lang="ts">
  // Imagem no ar (prancha 16d): a imagem grande, "Usar como fundo da Bíblia"
  // (Configurações › Bíblia), "Usar como fundo das letras" (Configurações › Texto e slides) e
  // "Usar como fundo" (papel de parede).
  import { live } from "../../live.svelte";
  import { mediaUrl } from "../../media";
  import Icon from "../Icon.svelte";

  const s = $derived(live.state!);
  const media = $derived(s.live_media!);
  const isBible = $derived(live.general?.text.bible_background === media.file);
  const isText = $derived(!!live.general?.text.text_background_on && live.general?.text.text_background === media.file);
  const isWallpaper = $derived(s.wallpaper.type === "image" && s.wallpaper.file === media.file);

  function bibleBackground() {
    live.patchGeneral({ text: { ...live.general!.text, bible_background: media.file } });
    live.showInfo("Fundo da Bíblia trocado. Para tirar: Configurações › Bíblia.");
  }
  function textBackground() {
    live.patchGeneral({ text: { ...live.general!.text, text_background_on: true, text_background: media.file } });
    live.showInfo("Fundo das letras trocado. Para tirar: Configurações › Texto e slides.");
  }
</script>

<div class="li">
  <div class="li-pic"><img src={mediaUrl(media.file)} alt="" /></div>
  <div class="li-act">
    <button onclick={bibleBackground} disabled={isBible}>
      <Icon name="book" size={15} /> {isBible ? "Já é o fundo da Bíblia" : "Usar como fundo da Bíblia"}
    </button>
    <button onclick={textBackground} disabled={isText}>
      <Icon name="music" size={15} /> {isText ? "Já é o fundo das letras" : "Usar como fundo das letras"}
    </button>
    <button onclick={() => live.send({ type: "set_wallpaper", wallpaper: { type: "image", file: media.file } })} disabled={isWallpaper}>
      <Icon name="image" size={15} /> {isWallpaper ? "Já é o papel de parede" : "Usar como fundo"}
    </button>
  </div>
</div>

<style>
  .li { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 14px; background: var(--s1); border-radius: 12px; padding: 18px; }
  .li-pic { position: relative; flex: 1; min-height: 0; border-radius: 10px; overflow: hidden; background: #000; }
  .li-pic img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: contain; display: block; }
  .li-act { display: flex; flex-wrap: wrap; gap: 10px; flex-shrink: 0; }
  .li-act button { height: 40px; padding: 0 18px; gap: 8px; }
</style>
