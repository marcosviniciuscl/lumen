<script lang="ts">
  // Camada "Foto de fundo" de uma cena, dentro da caixa da fonte (px do quadro 1920×1080).
  // As mesmas contas do telão nativo (`photo_rect`, output/scene.rs).
  import { mediaUrl } from "../media";
  import { photoRect, type Layer, type PhotoKind } from "../scenes";
  import Icon from "./Icon.svelte";

  let { l, w, h, placeholder = false }: { l: Layer & PhotoKind; w: number; h: number; placeholder?: boolean } = $props();

  // Tamanho da foto em pé (o navegador já acerta a posição anotada pelo celular).
  let size = $state<{ w: number; h: number } | null>(null);
  let failed = $state<string | null>(null);
  const url = $derived(mediaUrl(l.file));
  function loaded(e: Event) {
    const img = e.currentTarget as HTMLImageElement;
    size = { w: img.naturalWidth, h: img.naturalHeight };
    failed = null;
  }
  const odd = $derived((l.turn ?? 0) % 2 === 1);
  const r = $derived(size ? photoRect(w, h, odd ? size.h : size.w, odd ? size.w : size.h, l) : null);
</script>

{#if failed !== url}
  <img class="ph-img" src={url} alt="" decoding="async" draggable="false"
    onload={loaded}
    onerror={() => (failed = url)}
    style:visibility={r ? "visible" : "hidden"}
    style:left={`${r ? r.x + r.w / 2 : 0}px`} style:top={`${r ? r.y + r.h / 2 : 0}px`}
    style:width={`${r ? (odd ? r.h : r.w) : 0}px`} style:height={`${r ? (odd ? r.w : r.h) : 0}px`}
    style:transform={`translate(-50%, -50%) scaleX(${l.mirror ? -1 : 1}) rotate(${(l.turn ?? 0) * 90}deg)`} />
  {#if r && l.dark}
    <div class="ph-dark" style:left={`${r.x}px`} style:top={`${r.y}px`} style:width={`${r.w}px`} style:height={`${r.h}px`} style:opacity={l.dark / 100}></div>
  {/if}
{:else if placeholder}
  <div class="ph-none"><Icon name="image" size={64} /><span>Foto não encontrada</span><small>escolha outra em “Trocar foto”</small></div>
{/if}

<style>
  .ph-img { position: absolute; max-width: none; display: block; }
  .ph-dark { position: absolute; background: #000; }
  .ph-none { position: absolute; inset: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 10px;
    background: #14161d; color: rgba(255, 255, 255, 0.55); font-size: 40px; font-weight: 700; }
  .ph-none small { font-size: 26px; font-weight: 500; }
</style>
