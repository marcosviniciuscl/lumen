<script lang="ts">
  // "NO TELÃO · João 3:16 · Parar".
  import { live } from "../../live.svelte";
  import type { Stop } from "../../stop";
  let { stop }: { stop: Stop | null } = $props();
</script>

{#if stop}
  <div class="st"><b>NO TELÃO</b><span>{stop.name}</span><button onclick={() => live.send(stop.cmd)}>Parar</button></div>
{/if}

<style>
  .st { position: sticky; top: 0; z-index: 2; display: flex; align-items: center; gap: 10px; border: 1px solid var(--live); border-radius: 14px; background: var(--s1); padding: 7px 7px 7px 12px; }
  b { background: var(--live); color: #fff; font-size: 12px; padding: 3px 8px; border-radius: 6px; flex-shrink: 0; }
  span { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  button { height: 42px; border-radius: 10px; background: color-mix(in srgb, var(--live) 22%, transparent); color: #ff8490; font-size: 16px; }
</style>
