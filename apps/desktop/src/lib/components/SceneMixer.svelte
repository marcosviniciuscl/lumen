<script lang="ts">
  // Som ao lado das cenas: uma linha por canal em uso, com estado, mudo, medidor e volume. Saídas e ajustes ficam na tela Som. Sem prancha no Penpot.
  import { channels, type Channel } from "../channels.svelte";
  import Icon from "./Icon.svelte";
  import Meter from "./Meter.svelte";

  const list = $derived(channels());

  // Enquanto arrasta, o valor fica aqui (e vai ao Lumen a cada 150 ms).
  let dragging = $state<Record<string, number>>({});
  const timers: Record<string, ReturnType<typeof setTimeout>> = {};
  function slide(key: string, v: number, send: (v: number) => void, done: boolean) {
    dragging[key] = v;
    clearTimeout(timers[key]);
    if (done) {
      send(v);
      delete dragging[key];
    } else timers[key] = setTimeout(() => send(v), 150);
  }
</script>

<div class="smx">
  {#each list as c (c.id)}
    {@render row(c, dragging[c.id] ?? c.volume)}
  {/each}
</div>

{#snippet row(c: Channel, vol: number)}
  <div class={["smx-ch", { off: c.muted, lost: c.status.tone === "bad" }]} role="group" aria-label={c.name}>
    <div class="smx-top">
      <i class={c.status.tone}></i>
      <b title={c.name}>{c.name}</b>
      <span class="smx-st" title={c.status.text}>{c.status.text}</span>
      <button class="smx-mute" aria-pressed={c.muted} aria-label={`Mudo: ${c.name}`} title={c.muted ? "Ligar o som" : "Deixar sem som"} onclick={c.mute}>
        <Icon name={c.muted ? "volumeOff" : "volume"} size={14} /> <span>Mudo</span></button>
    </div>
    <Meter level={c.level} dim={c.status.dim} label={`Medidor: ${c.name}`} />
    <input type="range" min="0" max="100" value={vol} style:--p={`${vol}%`} aria-label={`Volume: ${c.name}`} aria-valuetext={`${vol}%`}
      oninput={(e) => slide(c.id, +e.currentTarget.value, c.set, false)} onchange={(e) => slide(c.id, +e.currentTarget.value, c.set, true)} />
  </div>
{/snippet}

<style>
  .smx { display: flex; flex-direction: column; container-type: inline-size; }
  /* Coluna estreita: o botão fica só com o desenho, para o estado caber. */
  @container (max-width: 340px) { .smx-mute span { display: none; } }
  .smx-ch { display: flex; flex-direction: column; gap: 7px; min-width: 0; padding: 10px 0; border-top: 1px solid var(--bd); }
  .smx-top { display: flex; align-items: center; gap: 8px; min-width: 0; }
  b { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 14px; }
  .smx-st { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 12px; color: var(--mu); }
  .smx-ch.lost .smx-st { color: var(--live); font-weight: 700; }
  i { flex: none; width: 8px; height: 8px; border-radius: 50%; background: var(--dim); }
  i.ok { background: var(--ok); }
  i.wait { background: var(--warn); }
  i.bad { background: var(--live); }
  .smx-mute { flex: none; height: 30px; padding: 0 10px; display: inline-flex; align-items: center; gap: 5px; border-radius: 8px; font-size: 12px;
    background: color-mix(in srgb, var(--tx) 8%, transparent); }
  .smx-ch.off .smx-mute { background: var(--live); color: #fff; }
  input { -webkit-appearance: none; appearance: none; width: 100%; height: 18px; margin: 0; padding: 0; border: 0; background: none; cursor: pointer; }
  input::-webkit-slider-runnable-track { height: 4px; border-radius: 4px; background: linear-gradient(to right, var(--pr) var(--p), var(--s3) 0); }
  .off input::-webkit-slider-runnable-track { background: linear-gradient(to right, var(--dim) var(--p), var(--s3) 0); }
  input::-webkit-slider-thumb { -webkit-appearance: none; width: 16px; height: 16px; margin-top: -6px; border-radius: 50%; background: #fff;
    border: 1px solid var(--bd); box-shadow: 0 1px 4px rgba(0, 0, 0, 0.35); }
</style>
