<script lang="ts">
  // Câmera de um celular ao vivo. O servidor manda quadros JPEG pelo
  // WebSocket, sempre o mais novo (quem está lento pula quadros).
  import { cameraSocketUrl } from "../api";
  import Icon from "./Icon.svelte";

  let { id, live = true, cover = false }: { id: string; live?: boolean; cover?: boolean } = $props();

  let src = $state("");
  let waiting = $state(true);

  $effect(() => {
    if (!live) return;
    const camId = id;
    let ws: WebSocket | null = null;
    let stopped = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let current = "";
    const open = async () => {
      const url = await cameraSocketUrl(camId);
      if (stopped) return;
      if (!url) {
        timer = setTimeout(open, 3000);
        return;
      }
      ws = new WebSocket(url);
      ws.binaryType = "blob";
      ws.onmessage = (e) => {
        if (!(e.data instanceof Blob) || e.data.size === 0) return;
        const old = current;
        current = URL.createObjectURL(e.data);
        src = current;
        waiting = false;
        // O quadro anterior pode ainda estar sendo desenhado.
        if (old) setTimeout(() => URL.revokeObjectURL(old), 1000);
      };
      ws.onclose = () => {
        ws = null;
        if (stopped) return;
        waiting = true;
        timer = setTimeout(open, 1500);
      };
    };
    void open();
    return () => {
      stopped = true;
      clearTimeout(timer);
      ws?.close();
      if (current) URL.revokeObjectURL(current);
      src = "";
      waiting = true;
    };
  });
</script>

<div class="cam">
  {#if live && src}
    <img class={{ cover }} {src} alt="" />
  {/if}
  {#if !live || waiting}
    <div class="msg">
      <Icon name="camera" size={48} />
      {#if live}<span>Aguardando a câmera…</span>{/if}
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
