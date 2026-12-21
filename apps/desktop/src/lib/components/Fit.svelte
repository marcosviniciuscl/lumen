<script lang="ts">
  // Desenha o conteúdo num quadro fixo de 1920×1080 e escala para caber,
  // como o telão: a mesma tela serve para a janela cheia e para miniaturas.
  import type { Snippet } from "svelte";
  let { children }: { children: Snippet } = $props();
  let width = $state(0);
</script>

<div class="frame" bind:clientWidth={width}>
  <div class="stage" style:transform={`scale(${width / 1920})`}>{@render children()}</div>
</div>

<style>
  .frame { position: relative; width: 100%; aspect-ratio: 16 / 9; overflow: hidden; background: #000; border-radius: inherit; }
  .stage { position: absolute; left: 0; top: 0; width: 1920px; height: 1080px; transform-origin: 0 0; }
</style>
