<script lang="ts">
  // Cenas no celular: a que está no ar, preparar a próxima e trocar.
  import { api, inNet, type LiveState, type OutputConfig } from "../../api";
  import { live } from "../../live.svelte";
  import { net } from "../../net";
  import { busOf } from "../../scenes";
  import SceneRender from "../SceneRender.svelte";

  let { s }: { s: LiveState } = $props();

  let outputs = $state<OutputConfig[]>([]);
  api.getOutputs().then((l) => (outputs = l)).catch(() => {});
  if (inNet) net.on("outputs", (l) => (outputs = l));
  const screens = $derived(outputs.filter((o) => o.scenes));
  let chosen = $state("");
  const out = $derived(screens.find((o) => o.id === chosen) ?? screens[0] ?? null);
  const bus = $derived(out ? busOf(s, out.id) : null);
  const scene = (id: string | null | undefined) => s.scene_set.scenes.find((x) => x.id === id) ?? null;
  const air = $derived(scene(bus?.program));
  const next = $derived(scene(bus?.preview));
  const take = (cut: boolean) => out && live.send({ type: "scene_take", output: out.id, cut });
</script>

{#if !out}
  <p class="sub">Nenhum telão segue as cenas ainda. No computador, abra Cenas e ligue no telão.</p>
{:else}
  {#if screens.length > 1}
    <div class="chips">{#each screens as o (o.id)}<button class={{ on: o.id === out.id }} onclick={() => (chosen = o.id)}>{o.name}</button>{/each}</div>
  {/if}
  <div class="air">
    <p><b>NO AR</b><span>{air?.name ?? "Nenhuma cena"}</span></p>
    <div class="scr"><SceneRender scene={air} cfg={out} cameras /></div>
  </div>
  <p class="sub">Toque para preparar a próxima</p>
  <div class="grid2">
    {#each s.scene_set.scenes as sc (sc.id)}
      <button class={["tile", { air: sc.id === air?.id, next: sc.id === next?.id && sc.id !== air?.id }]}
        onclick={() => live.send({ type: "scene_preview", output: out.id, scene: sc.id })}>
        <SceneRender scene={sc} cfg={out} /><span class="nm">{sc.name}</span>
      </button>
    {/each}
  </div>
  <div class="bar">
    <div class="rr">
      <button class="rb" onclick={() => take(true)}>Cortar</button>
      <button class="rb pri" onclick={() => take(false)}>Trocar com fade</button>
    </div>
    <p class="sub">Próxima: {next?.name ?? "nenhuma"}</p>
  </div>
{/if}

<style>
  .air { border: 1px solid var(--live); border-radius: 14px; background: var(--s1); padding: 12px; }
  .tile.air { border: 0; padding: 0; }
  .air p { margin: 0 0 10px; display: flex; gap: 10px; align-items: center; font-weight: 600; }
  .air b { background: var(--live); color: #fff; font-size: 12px; padding: 3px 8px; border-radius: 6px; }
  .scr { position: relative; aspect-ratio: 16 / 9; border-radius: 10px; overflow: hidden; background: #000; }
  .bar { display: grid; gap: 8px; }
</style>
