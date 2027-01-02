<script lang="ts">
  // Barra de som com o estado embaixo (cartões de cena e de fonte): aparece mesmo em silêncio.
  import type { Status } from "../channels.svelte";
  import Meter from "./Meter.svelte";

  let { level = 0, status, name = "" }: { level?: number; status: Status; name?: string } = $props();
  const state = $derived(name ? status.text.toLowerCase() : status.text);
  const text = $derived(name ? `${name} · ${state}` : state);
</script>

<div class="sb">
  <Meter {level} dim={status.dim} label={`Som: ${text}`} />
  <span title={text}><i class={status.tone}></i>{#if name}<span>{name}</span> ·{/if} <b>{state}</b></span>
</div>

<style>
  .sb { display: flex; flex-direction: column; gap: 5px; min-width: 0; }
  .sb > span { display: flex; align-items: center; gap: 6px; font-size: 11px; color: var(--mu); white-space: nowrap; }
  .sb > span > span { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  b { flex: none; font-weight: 500; }
  .sb > span > i + b { min-width: 0; flex-shrink: 1; overflow: hidden; text-overflow: ellipsis; }
  i { flex: none; width: 7px; height: 7px; border-radius: 50%; background: var(--dim); }
  i.ok { background: var(--ok); }
  i.wait { background: var(--warn); }
  i.bad { background: var(--live); }
</style>
