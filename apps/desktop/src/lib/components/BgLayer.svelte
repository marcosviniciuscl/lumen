<script lang="ts">
  import { recovery } from "../recovery.svelte";
  // Uma camada de fundo (cor, degradê, imagem ou vídeo) ocupando o quadro.
  // Vídeo só toca com `motion`; parado, mostra a miniatura.
  import type { Background } from "../api";
  import { mediaUrl } from "../media";

  let { background, motion = false }: { background: Background; motion?: boolean } = $props();

  const css = $derived(
    background.type === "gradient"
      ? `linear-gradient(135deg, ${background.from}, ${background.to})`
      : background.type === "color"
        ? background.color
        : "#000",
  );
</script>

<div class="bg" style:background={css}>
  {#if background.type === "image"}
    <img src={mediaUrl(background.file)} alt="" decoding="async" />
  {:else if background.type === "video" && motion && !recovery.safe}
    <!-- svelte-ignore a11y_media_has_caption -->
    <video src={mediaUrl(background.file)} autoplay muted loop playsinline></video>
  {:else if background.type === "video" && background.thumb}
    <img src={mediaUrl(background.thumb)} alt="" decoding="async" />
  {/if}
</div>

<style>
  .bg { position: absolute; inset: 0; }
  img, video { width: 100%; height: 100%; object-fit: cover; display: block; }
</style>
