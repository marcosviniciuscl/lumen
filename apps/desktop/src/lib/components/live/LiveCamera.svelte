<script lang="ts">
  // Câmera no ar (prancha 16d): os botões para trocar de câmera. A imagem saiu (pedido do usuário):
  // ela já aparece no monitor Ao vivo da direita. Página do navegador embutido no ar: dá para
  // mexer nela daqui.
  import { inNet } from "../../api";
  import { browsers } from "../../browsers.svelte";
  import { live } from "../../live.svelte";
  import BrowserControl from "../BrowserControl.svelte";

  let { id }: { id: string } = $props();

  const cams = $derived(live.state!.cameras);
  $effect(() => {
    if (!inNet) browsers.start();
  });
  const web = $derived(browsers.byCamera(id));
</script>

<div class={["lc", { "lc-web": !!web }]}>
  {#if web}
    <BrowserControl src={web} />
  {/if}
  {#if cams.length > 1}
    <span class="lc-label">Trocar de câmera</span>
    <div class="lc-list">
      {#each cams as c (c.id)}
        <button class={{ on: c.id === id }} onclick={() => c.id !== id && live.send({ type: "show_camera", id: c.id })}>{c.name}</button>
      {/each}
    </div>
  {:else if !web}
    <p class="lc-note">Só esta câmera está ligada. Para ligar outras, abra Cenas.</p>
  {/if}
</div>

<style>
  .lc { display: flex; flex-direction: column; gap: 14px; background: var(--s1); border-radius: 12px; padding: 18px; }
  .lc.lc-web { flex: 1; min-height: 0; }
  .lc-label { font-size: 11px; font-weight: 800; letter-spacing: 0.12em; color: var(--dim); text-transform: uppercase; }
  .lc-note { margin: 0; font-size: 13px; color: var(--mu); }
  .lc-list { display: flex; flex-wrap: wrap; gap: 8px; flex-shrink: 0; }
  .lc-list button { height: 30px; min-width: 150px; padding: 0 14px; border-radius: 999px; font-size: 12px; color: var(--mu); }
  .lc-list button.on { color: var(--ok); background: color-mix(in srgb, var(--ok) 14%, transparent); box-shadow: inset 0 0 0 1px var(--ok); }
</style>
