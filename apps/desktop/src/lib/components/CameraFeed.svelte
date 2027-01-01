<script lang="ts">
  // Câmera de um celular ao vivo. O servidor manda quadros JPEG pelo
  // WebSocket, sempre o mais novo (quem está lento pula quadros).
  import { cameraSocketUrl, inNet } from "../api";
  import { watchJpegs } from "../jpegs";
  import { isRemotePage } from "../net";
  import { live as app } from "../live.svelte";
  import Icon from "./Icon.svelte";

  let { id, live = true, cover = false, full = false }: {
    id: string;
    live?: boolean;
    cover?: boolean;
    /** Todos os quadros, mesmo na janela do operador. */
    full?: boolean;
  } = $props();

  let src = $state("");
  let waiting = $state(true);

  // Na janela do operador são só prévias: menos quadros (Desempenho › Prévia do telão e das
  // câmeras). Telões, telas pela rede e a página em que se clica (`full`) recebem todos.
  // No controle pelo navegador, poucos: é só para conferir.
  const fps = $derived(isRemotePage ? 5 : full || inNet || location.hash.startsWith("#/output") ? null : app.perf.camera_preview_fps);
  const on = $derived(live && fps !== 0);

  $effect(() => {
    if (!on) return;
    const camId = id, limit = fps;
    const stop = watchJpegs(() => cameraSocketUrl(camId, limit), (s) => {
      if (s) src = s;
      waiting = !s;
    });
    return () => {
      stop();
      src = "";
      waiting = true;
    };
  });
</script>

<div class="cam">
  {#if on && src}
    <img class={{ cover }} {src} alt="" />
  {/if}
  {#if !on || waiting}
    <div class="msg">
      <Icon name="camera" size={48} />
      {#if on}<span>Aguardando a câmera…</span>{/if}
    </div>
  {/if}
</div>

<style>
  .cam { container-type: size; position: relative; width: 100%; height: 100%; background: #000; display: grid; place-items: center; overflow: hidden; }
  img { width: 100%; height: 100%; object-fit: contain; display: block; }
  img.cover { object-fit: cover; }
  /* Do tamanho do quadro: igual na miniatura e no telão. */
  .msg { position: absolute; inset: 0; display: grid; place-content: center; justify-items: center; gap: 2cqw;
    color: rgba(255, 255, 255, 0.55); font-size: 3cqw; font-weight: 600; }
  .msg :global(svg) { width: 8cqw; height: 8cqw; }
</style>
