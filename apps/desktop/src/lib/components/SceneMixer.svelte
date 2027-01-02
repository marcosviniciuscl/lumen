<script lang="ts">
  // Som ao lado das cenas (como o misturador do OBS, mais estreito): volume, medidor e estado de cada
  // canal em uso. Saídas e ajustes ficam na tela Som. Sem prancha no Penpot.
  import { channels } from "../channels.svelte";
  import Fader from "./Fader.svelte";
  import Icon from "./Icon.svelte";
  import PeakMeter from "./PeakMeter.svelte";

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

<div class="smx scroll">
  {#each list as c (c.id)}
    <div class={["smx-ch", { off: c.muted, lost: c.status.tone === "bad" }]} role="group" aria-label={c.name}>
      <span class="smx-ico"><Icon name={c.icon} size={15} /></span>
      <b title={c.name}>{c.name}</b>
      <div class="smx-mid">
        <PeakMeter level={c.level} dim={c.status.dim} label={`Medidor: ${c.name}`} />
        <Fader value={dragging[c.id] ?? c.volume} off={c.muted} label={`Volume: ${c.name}`} onslide={(v, done) => slide(c.id, v, c.set, done)} />
      </div>
      <span class="smx-st" title={c.status.text}><i class={c.status.tone}></i>{c.status.text}</span>
      <button class="smx-mute" aria-pressed={c.muted} aria-label={`Mudo: ${c.name}`} title={c.muted ? "Ligar o som" : "Deixar sem som"} onclick={c.mute}>
        <Icon name={c.muted ? "volumeOff" : "volume"} size={14} /> Mudo</button>
    </div>
  {/each}
</div>

<style>
  .smx { display: flex; gap: 8px; overflow-x: auto; padding-bottom: 2px; }
  .smx-ch { flex: 0 0 82px; min-width: 0; display: flex; flex-direction: column; align-items: center; gap: 8px; padding: 10px 6px; border-radius: 12px;
    border: 1px solid transparent; background: var(--s2); }
  .smx-ch.lost { border-color: var(--warn); }
  .smx-ico { width: 30px; height: 30px; display: grid; place-items: center; border-radius: 9px; background: var(--s3); color: var(--mu); }
  b { max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 12px; }
  .smx-mid { height: 210px; display: flex; gap: 6px; }
  .smx-st { max-width: 100%; min-height: 28px; display: flex; align-items: center; justify-content: center; gap: 5px; text-align: center; font-size: 11px; line-height: 1.25; color: var(--mu); }
  i { flex: none; width: 7px; height: 7px; border-radius: 50%; background: var(--dim); }
  i.ok { background: var(--ok); }
  i.wait { background: var(--warn); }
  i.bad { background: var(--live); }
  .smx-mute { width: 100%; height: 30px; padding: 0; border-radius: 8px; font-size: 12px; gap: 5px; background: color-mix(in srgb, var(--tx) 8%, transparent); }
  .smx-ch.off .smx-mute { background: var(--live); color: #fff; }
</style>
