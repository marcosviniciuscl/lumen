<script lang="ts">
  // Câmera no ar (prancha 16d): a imagem da câmera e os botões para trocar.
  // Página do navegador embutido no ar: dá para mexer nela daqui.
  import { inNet } from "../../api";
  import { browsers } from "../../browsers.svelte";
  import { live } from "../../live.svelte";
  import BrowserControl from "../BrowserControl.svelte";
  import CameraFeed from "../CameraFeed.svelte";

  let { id }: { id: string } = $props();

  const cams = $derived(live.state!.cameras);
  $effect(() => {
    if (!inNet) browsers.start();
  });
  const web = $derived(browsers.byCamera(id));
</script>

<div class="lc">
  {#if web}
    <BrowserControl src={web} />
  {:else}
    <div class="lc-feed">
      <CameraFeed {id} />
      <span class="lc-tag">● Ao vivo</span>
    </div>
  {/if}
  {#if cams.length > 1}
    <div class="lc-list">
      {#each cams as c (c.id)}
        <button class={{ on: c.id === id }} onclick={() => c.id !== id && live.send({ type: "show_camera", id: c.id })}>{c.name}</button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .lc { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 14px; background: var(--s1); border-radius: 12px; padding: 18px; }
  .lc-feed { position: relative; flex: 1; min-height: 0; display: grid; place-items: center; border-radius: 10px; overflow: hidden; background: #000; }
  .lc-feed :global(img), .lc-feed :global(video) { max-width: 100%; max-height: 100%; }
  .lc-tag { position: absolute; top: 12px; left: 12px; padding: 4px 9px; border-radius: 6px; background: var(--live); color: #fff; font-size: 11px; font-weight: 700; text-transform: uppercase; }
  .lc-list { display: flex; flex-wrap: wrap; gap: 8px; flex-shrink: 0; }
  .lc-list button { height: 30px; min-width: 150px; padding: 0 14px; border-radius: 999px; font-size: 12px; color: var(--mu); }
  .lc-list button.on { color: var(--ok); background: color-mix(in srgb, var(--ok) 14%, transparent); box-shadow: inset 0 0 0 1px var(--ok); }
</style>
