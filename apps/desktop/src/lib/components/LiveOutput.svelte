<script lang="ts">
  // O que uma tela de apresentação mostra agora: o telão (SlideView) ou, se a
  // saída segue as cenas (transmissão), a cena montada com câmera e legenda.
  // Usado no telão, nas miniaturas de "Telas e saídas" e na tela Cenas.
  import type { OutputConfig, Scene } from "../api";
  import { live } from "../live.svelte";
  import SlideView from "./SlideView.svelte";
  import CameraFeed from "./CameraFeed.svelte";

  let {
    cfg = null,
    motion = false,
    audible = false,
    animate = false,
    forceScene = null,
  }: {
    cfg?: OutputConfig | null;
    motion?: boolean;
    audible?: boolean;
    animate?: boolean;
    /** Mostra esta cena mesmo sem a saída seguir as cenas (prévia da tela Cenas). */
    forceScene?: Scene | null;
  } = $props();

  const s = $derived(live.state!);
  const scene = $derived(forceScene ?? (cfg?.scenes ? s.scene : null));
  const transparent = $derived(!!cfg?.transparent);
  // Câmera desconectada: a transmissão mostra a projeção até ela voltar.
  const camOk = $derived(!!scene?.camera && s.cameras.some((c) => c.id === scene.camera));
  const layout = $derived(
    !scene ? "projection" : scene.layout !== "caption" && scene.layout !== "projection" && !camOk ? "projection" : scene.layout,
  );
  const captionOn = $derived(s.mode === "normal" && !!s.live_slide?.text.trim());

  let width = $state(0);
  const scale = $derived(width / 1920);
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
    {transparent} />
{/snippet}

{#if layout === "projection"}
  {@render projection()}
{:else}
  <div class={["frame", { transparent }]} bind:clientWidth={width}>
    <div class="stage" style:transform={`scale(${scale})`}>
      {#if s.mode !== "black"}
        {#if layout === "camera" || layout === "camera_caption"}
          <div class="full"><CameraFeed id={scene!.camera!} live={motion} /></div>
        {:else if layout === "side_by_side"}
          <div class="half left"><CameraFeed id={scene!.camera!} live={motion} /></div>
          <div class="half right">{@render projection()}</div>
        {:else if layout === "pip"}
          <div class="full">{@render projection()}</div>
          <div class="pip"><CameraFeed id={scene!.camera!} live={motion} cover /></div>
        {/if}
        {#if (layout === "camera_caption" || layout === "caption") && captionOn && s.live_slide}
          <div class="caption" style:font-size={`${Math.round(46 * (cfg?.text_scale ?? 100) / 100)}px`}>
            {#if s.live_slide.footer}<div class="ref">{s.live_slide.footer}</div>{/if}
            <div class="txt">{s.live_slide.text}</div>
          </div>
        {/if}
        {#if s.alert && (cfg?.layers.alerts ?? true) && layout !== "pip" && layout !== "side_by_side"}
          <div class="alert"><b>AVISO</b> {s.alert.text}</div>
        {/if}
      {/if}
    </div>
  </div>
{/if}

<style>
  .frame { position: relative; width: 100%; aspect-ratio: 16 / 9; overflow: hidden; background: #000; border-radius: inherit; }
  .stage { position: absolute; left: 0; top: 0; width: 1920px; height: 1080px; transform-origin: 0 0; color: #fff;
    font-family: "Inter", system-ui, sans-serif; }
  .frame.transparent { background: transparent; }
  .full { position: absolute; inset: 0; }
  .half { position: absolute; top: 270px; width: 940px; height: 529px; border-radius: 18px; overflow: hidden; }
  .half.left { left: 13px; }
  .half.right { right: 13px; }
  .pip { position: absolute; right: 48px; bottom: 48px; width: 512px; height: 288px; border-radius: 16px; overflow: hidden;
    box-shadow: 0 10px 40px rgba(0, 0, 0, 0.55), 0 0 0 3px rgba(255, 255, 255, 0.85); }
  /* Faixa de legenda (lower third), como nas transmissões de TV. */
  .caption { position: absolute; left: 120px; right: 120px; bottom: 72px; padding: 22px 36px 26px;
    background: rgba(10, 12, 20, 0.82); border-left: 10px solid #7c5cff; border-radius: 14px;
    display: flex; flex-direction: column; gap: 6px; }
  .caption .ref { font-size: 0.6em; font-weight: 800; letter-spacing: 0.08em; text-transform: uppercase; color: #b6a6ff; }
  .caption .txt { line-height: 1.25; font-weight: 600; white-space: pre-line; display: -webkit-box;
    -webkit-line-clamp: 3; line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; }
  .alert { position: absolute; left: 0; right: 0; top: 0; padding: 18px 48px; background: rgba(255, 92, 92, 0.92);
    font-size: 40px; font-weight: 600; }
  .alert b { margin-right: 16px; font-weight: 900; }
</style>
