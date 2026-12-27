<script lang="ts">
  // A cópia do telão aberto (o que ele está mostrando de verdade), como no OBS: a janela não
  // decodifica o vídeo e as câmeras de novo. Enquanto a cópia não chega, ou com a prévia
  // desligada em Desempenho, desenha o de sempre (`children`).
  import type { Snippet } from "svelte";
  import { screenSocketUrl } from "../api";
  import { watchJpegs } from "../jpegs";
  import { live } from "../live.svelte";

  let { id, children }: {
    /** Saída aberta neste computador; `null` = nenhuma. */
    id: string | null;
    children: Snippet;
  } = $props();

  let src = $state<string | null>(null);
  const on = $derived(live.perf.live_thumbnails && live.perf.camera_preview_fps > 0);
  $effect(() => {
    const output = id;
    if (!output || !on) return;
    const stop = watchJpegs(() => screenSocketUrl(output), (s) => (src = s));
    return () => {
      stop();
      src = null;
    };
  });
</script>

{#if src}
  <img class="screen-copy" {src} alt="" draggable="false" />
{:else}
  {@render children()}
{/if}

<style>
  .screen-copy { display: block; width: 100%; aspect-ratio: 16 / 9; object-fit: contain; background: #000; }
</style>
