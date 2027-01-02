<script lang="ts">
  // "Som desta cena" no editor: marca o que sai com a cena no telão. Nada marcado: o som fica como está.
  import { channels, type Channel } from "../channels.svelte";
  import { browsers } from "../browsers.svelte";
  import { levels } from "../levels.svelte";
  import { live } from "../live.svelte";
  import type { SceneDef, SceneSound } from "../scenes";
  import Icon from "./Icon.svelte";
  import Meter from "./Meter.svelte";
  import Seg from "./settings/Seg.svelte";

  /** `windows`: entradas desta cena que são janelas; o programa delas aparece primeiro. */
  let { scene, windows, onchange }: { scene: SceneDef; windows: string[]; onchange: (v: Partial<SceneDef>) => void } = $props();
  $effect(() => levels.watch());
  $effect(() => levels.watchComputer());

  const g = $derived(live.general);
  const marked = $derived(scene.audio ?? []);
  type Row = { id: string; icon: string; name: string; note: string; channel?: Channel };
  const rows = $derived.by<Row[]>(() => {
    const open = new Map(channels().map((c) => [c.id, c]));
    const row = (id: string, icon: string, name: string, note = ""): Row => ({ id, icon, name, note, channel: open.get(id) });
    const mine = levels.computer.follows.filter((f) => windows.includes(f.id)).map((f) => f.program);
    const programs = g?.sound.computer
      ? [...new Set([...mine, ...levels.computer.programs.map((p) => p.name), ...marked.filter((m) => m.startsWith("pc:")).map((m) => m.slice(3))])]
      : [];
    return [
      ...programs.map((n) => row(`pc:${n}`, "monitor", n, mine.includes(n) ? "da janela desta cena" : open.has(`pc:${n}`) ? "programa" : "fechado")),
      row("video", "video", "Vídeo"),
      row("music", "music", "Música"),
      row("quiz", "clock", "Quiz"),
      ...(browsers.list?.sources ?? []).map((b) => row(`web:${b.id}`, "globe", b.name, "página")),
    ];
  });
  const toggle = (id: string) => onchange({ audio: marked.includes(id) ? marked.filter((x) => x !== id) : [...marked, id] });
  const MUSIC: { value: SceneSound; label: string }[] = [
    { value: "keep", label: "Normal" },
    { value: "duck", label: "Abaixar" },
    { value: "mute", label: "Mudo" },
  ];
</script>

<span class="ssp-label">Som desta cena</span>
<p class="ssp-note">
  {marked.length ? "Com a cena no telão, só o que está marcado sai na igreja." : "Nada marcado: o som fica como está."}
</p>
<div class="ssp-list">
  {#each rows as r (r.id)}
    <label class="ssp-row">
      <input type="checkbox" checked={marked.includes(r.id)} onchange={() => toggle(r.id)} />
      <Icon name={r.icon} size={15} />
      <span class="ssp-name"><b title={r.name}>{r.name}</b>{#if r.note}<small>{r.note}</small>{/if}</span>
      <span class="ssp-meter"><Meter level={r.channel?.level ?? 0} dim={r.channel?.status.dim ?? true} label={`Som de ${r.name}`} /></span>
    </label>
  {/each}
</div>
{#if g && !g.sound.computer}
  <p class="ssp-note">Para marcar o som de um programa do computador (Chrome, VLC…), ligue "Som do computador pelo Lumen" na tela Som.</p>
{/if}
<span class="ssp-note">Música ao entrar nesta cena</span>
<Seg options={MUSIC} value={scene.sound ?? "keep"} onchange={(v) => onchange({ sound: v })} />

<style>
  .ssp-label { font-size: 11px; font-weight: 800; letter-spacing: 0.12em; color: var(--dim); text-transform: uppercase; margin-top: 8px; }
  .ssp-note { font-size: 12px; line-height: 1.45; color: var(--mu); margin: 0; }
  .ssp-list { display: flex; flex-direction: column; }
  .ssp-row { display: flex; align-items: center; gap: 9px; padding: 7px 2px; border-top: 1px solid var(--bd); cursor: pointer; }
  .ssp-row:first-child { border-top: 0; }
  .ssp-row input { width: 16px; height: 16px; margin: 0; flex: none; accent-color: var(--pr); }
  .ssp-name { display: flex; flex-direction: column; flex: 1; min-width: 0; }
  .ssp-name b { font-size: 13px; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .ssp-name small { font-size: 11px; color: var(--mu); }
  .ssp-meter { width: 62px; flex: none; }
</style>
