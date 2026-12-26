<script lang="ts">
  // Desenha uma cena (camadas) num quadro de 1920×1080 que se ajusta à largura.
  // Usado nos telões que seguem as cenas, na tela Cenas e no editor.
  import type { OutputConfig, Slide } from "../api";
  import { live } from "../live.svelte";
  import { visibleFooter } from "../settings";
  import { cameraOf, hasCrop, layerTitle, NO_CROP, sourceBox, type Layer, type SceneDef } from "../scenes";
  import SlideView from "./SlideView.svelte";
  import CameraFeed from "./CameraFeed.svelte";
  import Icon from "./Icon.svelte";

  let {
    scene,
    cfg = null,
    motion = false,
    audible = false,
    animate = false,
    sample = null,
    placeholders = false,
  }: {
    scene: SceneDef | null;
    cfg?: OutputConfig | null;
    motion?: boolean;
    audible?: boolean;
    /** Anima a entrada das camadas (no telão, ao trocar de cena). */
    animate?: boolean;
    /** Conteúdo de exemplo no lugar do que está no ar (editor). */
    sample?: Slide | null;
    /** Mostra caixas vazias para camadas sem conteúdo (editor). */
    placeholders?: boolean;
  } = $props();

  const s = $derived(live.state!);
  const black = $derived(s.mode === "black" && !sample);
  // Logo (F3) e só o papel de parede (F2) tomam o telão inteiro, como a tela preta: câmeras,
  // nome e legenda da cena saem.
  const takeover = $derived(!sample && (s.mode === "logo" || s.mode === "background"));
  const slide = $derived(sample ?? (s.mode === "normal" ? s.live_slide : null));
  const speaker = $derived(s.scene_set.speaker || (placeholders ? "Nome do pregador" : ""));

  let width = $state(0);
  const scale = $derived(width / 1920);

  const camId = (l: Layer) => {
    const id = cameraOf(s.scene_set, l);
    return id && s.cameras.some((c) => c.id === id) ? id : null;
  };
  // Tamanho da projeção dentro da caixa, conforme o enquadramento.
  function projWidth(l: Layer) {
    const src = sourceBox(l);
    const bw = src.w * 19.2, bh = src.h * 10.8;
    if (l.fit === "crop") return 1920;
    return l.fit === "fit" ? Math.min(bw, (bh * 16) / 9) : Math.max(bw, (bh * 16) / 9);
  }
  const shadows = { none: "", soft: "0 12px 40px rgba(0,0,0,.45)", strong: "0 18px 60px rgba(0,0,0,.75)" };
  const borders = { none: "", soft: "0 0 0 2px rgba(255,255,255,.35)", strong: "0 0 0 5px rgba(255,255,255,.9)" };
  const box = (l: Layer) =>
    `left:${l.x}%;top:${l.y}%;width:${l.w}%;height:${l.h}%;border-radius:${l.radius}px;` +
    `box-shadow:${[borders[l.border], shadows[l.shadow]].filter(Boolean).join(",") || "none"};` +
    `animation-duration:${l.enter_ms}ms`;
  // Fonte inteira dentro da caixa: o corte (Alt + arrastar no editor) esconde as bordas.
  function srcStyle(l: Layer) {
    const c = l.crop ?? NO_CROP;
    const fw = Math.max(0.01, 1 - (c.left + c.right) / 100);
    const fh = Math.max(0.01, 1 - (c.top + c.bottom) / 100);
    return `left:${-c.left / fw}%;top:${-c.top / fh}%;width:${100 / fw}%;height:${100 / fh}%`;
  }
</script>

<div class={["frame", { transparent: !!cfg?.transparent }]} bind:clientWidth={width}>
  <div class="stage" style:transform={`scale(${scale})`}>
    {#if scene && !black}
      {#if takeover}
        <div class="proj" style:width="1920px">
          <SlideView
            slide={null}
            wallpaper={s.wallpaper}
            mode={s.mode}
            alert={null}
            interactive={s.interactive}
            stack={s.stack}
            {animate}
            durationMs={s.transition_ms}
            effects={live.perf.text_effects}
            logoText={live.general?.church_name}
            media={null}
            camera={null}
            playback={s.playback}
            {motion}
            audible={false}
            layers={cfg?.layers}
            textScale={cfg?.text_scale}
            videoBackground={live.perf.video_backgrounds} />
        </div>
      {:else}
      {#key scene.id}
        {#each scene.layers.filter((l) => l.visible) as l (l.id)}
          <div class={["layer", l.type, animate && l.enter !== "none" && `in-${l.enter}`, { cropped: hasCrop(l.crop) }]} style={box(l)}>
            <div class="src" style={srcStyle(l)}>
            {#if l.type === "background"}
              <div class="bg"></div>
            {:else if l.type === "projection"}
              <div class="proj" style:width={`${projWidth(l)}px`}>
                <SlideView
                  slide={slide}
                  wallpaper={s.wallpaper}
                  mode={sample ? "normal" : s.mode}
                  alert={null}
                  interactive={sample ? null : s.interactive}
                  stack={s.stack}
                  animate={animate && !sample}
                  durationMs={s.transition_ms}
                  effects={live.perf.text_effects}
                  logoText={live.general?.church_name}
                  media={sample ? null : s.live_media}
                  camera={sample ? null : s.live_camera}
                  playback={s.playback}
                  {motion}
                  {audible}
                  layers={cfg?.layers}
                  textScale={cfg?.text_scale}
                  videoBackground={live.perf.video_backgrounds} />
              </div>
            {:else if l.type === "camera"}
              {#if camId(l)}
                <div class={["cam", { mirror: l.mirror, fit: l.fit === "fit" }]}>
                  <CameraFeed id={camId(l)!} live={motion} cover={l.fit !== "fit"} />
                </div>
              {:else}
                <div class="nocam"><Icon name="camera" size={64} /><span>{layerTitle(l, s.cameras)}</span><small>{l.source ? "desligada" : "sem câmera"}</small></div>
              {/if}
            {:else if l.type === "caption"}
              {#if slide?.text.trim()}
                <div class="cap">
                  {#if visibleFooter(slide, live.general?.text)}<div class="ref">{visibleFooter(slide, live.general?.text)}</div>{/if}
                  <div class="txt">{slide.text}</div>
                </div>
              {:else if placeholders}
                <div class="cap ghost"><div class="txt">Legenda (letra ou versículo)</div></div>
              {/if}
            {:else if l.type === "name"}
              {#if speaker}<div class="nametag"><span>{speaker}</span></div>{/if}
            {:else if l.type === "logo"}
              <!-- Sem imagem de logo: o nome da igreja (no canto, menor). -->
              <div class={["logobox", { corner: l.w < 50 }]}><span>{live.general?.church_name || "Igreja"}</span></div>
            {/if}
            </div>
          </div>
        {/each}
      {/key}
      {/if}
      {#if s.alert && !sample && (cfg?.layers.alerts ?? true)}
        <!-- Igual ao aviso do SlideView e da prancha 03: faixa escura embaixo. -->
        <div class="alert"><span class="tag">AVISO</span><span>{s.alert.text}</span></div>
      {/if}
    {/if}
  </div>
</div>

<style>
  .frame { position: relative; width: 100%; aspect-ratio: 16 / 9; overflow: hidden; background: #000; border-radius: inherit; }
  .frame.transparent { background: transparent; }
  .stage { position: absolute; left: 0; top: 0; width: 1920px; height: 1080px; transform-origin: 0 0; color: #fff;
    font-family: "Inter", system-ui, sans-serif; }
  .layer { position: absolute; overflow: hidden; animation-fill-mode: both; animation-timing-function: cubic-bezier(.2, .7, .2, 1); }
  .layer.name, .layer.caption { overflow: visible; }
  .layer.cropped { overflow: hidden; }
  .src { position: absolute; }
  .bg { position: absolute; inset: 0; background: radial-gradient(120% 90% at 30% 20%, #22223a, #0b0c12 70%); }
  .proj { position: absolute; left: 50%; top: 50%; transform: translate(-50%, -50%); }
  .cam { position: absolute; inset: 0; background: #000; }
  .cam.mirror { transform: scaleX(-1); }
  .nocam { position: absolute; inset: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 10px;
    background: linear-gradient(160deg, #2a2418, #14161d); color: rgba(255, 255, 255, 0.55); font-size: 40px; font-weight: 700; }
  .nocam small { font-size: 26px; font-weight: 500; }
  /* Faixa de legenda (lower third). */
  .cap { position: absolute; inset: 0; padding: 22px 36px 26px; box-sizing: border-box; background: rgba(10, 12, 20, 0.82);
    border-left: 10px solid #7c5cff; border-radius: 14px; display: flex; flex-direction: column; justify-content: center; gap: 6px; font-size: 46px; }
  .cap.ghost { opacity: 0.5; }
  .cap .ref { font-size: 0.6em; font-weight: 800; letter-spacing: 0.08em; text-transform: uppercase; color: #b6a6ff; }
  .cap .txt { line-height: 1.25; font-weight: 600; white-space: pre-line; display: -webkit-box; -webkit-line-clamp: 3; line-clamp: 3;
    -webkit-box-orient: vertical; overflow: hidden; }
  /* Nome de quem fala. */
  .nametag { position: absolute; inset: 0; display: flex; align-items: center; padding: 0 36px; box-sizing: border-box;
    background: rgba(8, 9, 14, 0.78); border-left: 14px solid #7c5cff; font-size: 52px; font-weight: 800; white-space: nowrap; }
  .logobox { position: absolute; inset: 0; background: #000; display: flex; align-items: center; justify-content: center;
    padding: 0 6%; font-size: 96px; font-weight: 800; text-align: center; line-height: 1.2; }
  .logobox.corner { background: none; padding: 0; font-size: 34px; text-shadow: 0 2px 10px rgba(0, 0, 0, 0.7); }
  .alert { position: absolute; left: 0; right: 0; bottom: 0; height: 96px; display: flex; align-items: center; gap: 28px; padding: 0 48px;
    background: rgba(0, 0, 0, 0.6); font-size: 36px; font-weight: 600; }
  .alert .tag { background: #ffb547; color: #1a1200; font-weight: 800; font-size: 24px; padding: 8px 26px; border-radius: 999px; }
  /* Animações de entrada. */
  .in-fade { animation-name: in-fade; }
  .in-slide_left { animation-name: in-left; }
  .in-slide_up { animation-name: in-up; }
  @keyframes in-fade { from { opacity: 0; } }
  @keyframes in-left { from { opacity: 0; transform: translateX(-60px); } }
  @keyframes in-up { from { opacity: 0; transform: translateY(60px); } }
</style>
