<script lang="ts">
  // O que uma tela de apresentação mostra agora: o telão (SlideView) ou, se a
  // saída segue as cenas, a cena no ar dela, com a transição entre cenas.
  // Usado no telão e nas miniaturas de "Telas e saídas".
  import type { OutputConfig } from "../api";
  import { live } from "../live.svelte";
  import { busOf } from "../scenes";
  import SlideView from "./SlideView.svelte";
  import SceneRender from "./SceneRender.svelte";

  let {
    cfg = null,
    motion = false,
    audible = false,
    animate = false,
  }: {
    cfg?: OutputConfig | null;
    motion?: boolean;
    audible?: boolean;
    animate?: boolean;
  } = $props();

  const s = $derived(live.state!);
  const transparent = $derived(!!cfg?.transparent);
  const bus = $derived(cfg?.scenes ? busOf(s, cfg.id) : null);

  // Cenas desenhadas: a do ar e, durante a transição, a anterior por baixo.
  let shown = $state<{ key: number; id: string; ms: number }[]>([]);
  let n = 0;
  $effect(() => {
    if (!bus) return;
    const id = bus.program, ms = animate ? bus.last_ms : 0;
    if (shown[shown.length - 1]?.id === id) return;
    const entry = { key: ++n, id, ms };
    shown = ms > 0 ? [...shown.slice(-1), entry] : [entry];
    if (ms > 0) setTimeout(() => (shown = shown.filter((x) => x.key >= entry.key)), ms + 50);
  });
</script>

{#snippet projection()}
  <SlideView
    slide={s.live_slide}
    wallpaper={s.wallpaper}
    mode={s.mode}
    alert={s.alert}
    {animate}
    durationMs={s.transition_ms}
    effects={live.perf.text_effects}
    logoText={live.general?.church_name}
    media={s.live_media}
    camera={s.live_camera}
    playback={s.playback}
    {motion}
    {audible}
    layers={cfg?.layers}
    safeMargin={cfg?.safe_margin}
    textScale={cfg?.text_scale}
    videoBackground={live.perf.video_backgrounds}
    {transparent}
    interactive={s.interactive}
    stack={s.stack} />
{/snippet}

{#if !bus}
  {@render projection()}
{:else}
  <div class="frame">
    {#each shown as sh (sh.key)}
      <div class={["sc", { fade: sh.ms > 0 }]} style:animation-duration={`${sh.ms}ms`}>
        <SceneRender scene={s.scene_set.scenes.find((x) => x.id === sh.id) ?? null} {cfg} {motion} {audible} animate={animate} />
      </div>
    {/each}
  </div>
{/if}

<style>
  .frame { position: relative; width: 100%; aspect-ratio: 16 / 9; overflow: hidden; border-radius: inherit; }
  .sc { position: absolute; inset: 0; }
  .sc.fade { animation: in-fade both ease; }
  @keyframes in-fade { from { opacity: 0; } }
</style>
