<script lang="ts">
  import { recovery } from "../recovery.svelte";
  import { now as clockNow } from "../clock";
  // Desenha o telão exatamente como no projetor: tudo é montado num quadro
  // virtual de 1920×1080 e depois escalado (miniatura, prévia e telão iguais).
  //
  // Pilha, de baixo para cima:
  //   papel de parede (ou o fundo da Bíblia) e logo
  //   mídia (foto, vídeo, câmera), texto (Bíblia, letra, slide em imagem) e
  //   interativos, na ordem de `stack`: o último colocado no ar fica por
  //   cima (stack.ts). Texto por cima de algo ganha o véu escuro.
  //   relógio e aviso por cima de tudo; tela preta esconde tudo
  // Música (áudio) não aparece: só toca.
  import { fade } from "svelte/transition";
  import type { Background, MediaRef, OutputMode, Playback, Slide, TextStyle } from "../api";
  import { live } from "../live.svelte";
  import { TEXT_MAX_PX, TEXT_WEIGHT, textPreset, visibleFooter } from "../settings";
  import { untrack } from "svelte";
  import { mediaUrl, playbackKey, playbackPosition, syncVideo } from "../media";
  import BgLayer from "./BgLayer.svelte";
  import CameraFeed from "./CameraFeed.svelte";
  import InteractiveScreen from "./InteractiveScreen.svelte";
  import type { Interactive } from "../interactive";
  import { quizLink } from "../quizlink.svelte";
  import { above, layers as stackLayers } from "../stack";
  import type { Layer } from "../api";

  let {
    slide,
    wallpaper,
    mode = "normal",
    alert = null,
    animate = false,
    durationMs = 300,
    effects = true,
    logoText = "",
    media = null,
    camera = null,
    playback = null,
    motion = false,
    audible = false,
    videoBackground = true,
    layers = null,
    safeMargin = 0,
    textScale = 100,
    transparent = false,
    interactive = null,
    textStyle = null,
    stack = null,
  }: {
    slide: Slide | null;
    /** Nível 0. */
    wallpaper: Background;
    mode?: OutputMode;
    alert?: { text: string } | null;
    animate?: boolean;
    durationMs?: number;
    /** Sombra no texto (desligada no modo leve). */
    effects?: boolean;
    logoText?: string;
    /** Nível 1: foto/vídeo. */
    media?: MediaRef | null;
    /** Câmera de celular no ar (nível 1, no lugar da foto/vídeo). */
    camera?: string | null;
    playback?: Playback | null;
    /** Toca vídeos (telão e prévia ao vivo). Desligado: miniatura parada. */
    motion?: boolean;
    /** Com som (só o telão). */
    audible?: boolean;
    /** Fundos em vídeo animados (no modo leve ficam parados). */
    videoBackground?: boolean;
    /** Camadas que esta tela mostra (telas extras podem esconder algumas). */
    layers?: { media: boolean; text: boolean; alerts: boolean; clock: boolean } | null;
    /** Margem segura em % (TVs que cortam a borda). */
    safeMargin?: number;
    /** Escala do texto em %. */
    textScale?: number;
    /** Sem papel de parede nem fundo preto (fonte Navegador do OBS). */
    transparent?: boolean;
    /** Contagem, quiz ou sorteio por cima de tudo. */
    interactive?: Interactive | null;
    /** Estilo do texto (padrão: o de Configurações › Texto e slides). */
    textStyle?: TextStyle | null;
    /** Ordem das camadas (`LiveState.stack`); sem ela, mídia, texto e interativo. */
    stack?: Layer[] | null;
  } = $props();

  // Camada mais alta na pilha ganha z-index maior (papel de parede fica em 0).
  const order = $derived(stackLayers(stack));
  const z = (l: Layer) => 2 + order.indexOf(l);

  // As mesmas regras do telão nativo (crates/lumen-render/src/output.rs, draw_text).
  const ts = $derived(textStyle ?? live.general?.text ?? textPreset("standard"));
  const footer = $derived(slide ? visibleFooter(slide, ts) : null);
  const font = $derived(`${ts.font ? `"${ts.font}", ` : ""}"Inter", system-ui, sans-serif`);
  const justify = { top: "flex-start", middle: "center", bottom: "flex-end" } as const;
  const alignItems = { left: "flex-start", center: "center", right: "flex-end" } as const;

  const L = $derived(layers ?? { media: true, text: true, alerts: true, clock: false });
  let clock = $state("");
  $effect(() => {
    if (!L.clock) return;
    const tick = () => (clock = new Date().toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" }));
    tick();
    const t = setInterval(tick, 5000);
    return () => clearInterval(t);
  });

  const W = 1920;
  let width = $state(0);
  const scale = $derived(width / W);
  const dur = $derived(animate ? durationMs : 0);

  // Vídeo sem repetir que terminou sai sozinho: aparece o que está embaixo.
  let now = $state(clockNow());
  const watchEnd = $derived(
    !!media && media.kind === "video" && !media.looped && media.duration_ms > 0 && !!playback?.playing,
  );
  $effect(() => {
    if (!watchEnd) return;
    now = clockNow();
    const t = setInterval(() => (now = clockNow()), 500);
    return () => clearInterval(t);
  });
  // Configurações › Vídeos e imagens: pode ficar no último quadro.
  const ended = $derived(watchEnd && !live.general?.video_end_hold && playbackPosition(playback!, now) >= media!.duration_ms);

  const showText = $derived(L.text && mode === "normal" && !!slide && slide.text.trim() !== "");
  // Texto no ar com fundo próprio: versículo, o da Bíblia (Configurações › Bíblia); música e
  // texto, o das letras (Configurações › Texto e slides, ligado por padrão). Imagem ou preto liso,
  // no lugar do papel de parede, da foto/vídeo e do interativo que estão embaixo: nada se mexe
  // atrás do texto. Mesma regra no telão nativo (lumen-render, output.rs).
  // Foto, vídeo ou câmera colocados depois do versículo ficam por cima dele.
  const mediaOnAir = $derived(
    L.media && (mode === "normal" || mode === "clear") && (!!camera || (!!media && media.kind !== "audio" && !ended)),
  );
  const verse = $derived(slide?.footer_kind === "reference");
  const ownBg = $derived(
    showText && !slide?.image && (verse || ts.text_background_on !== false) && !transparent &&
      !(mediaOnAir && above(stack, "media", "text")),
  );
  const ownBgFile = $derived(verse ? ts.bible_background : ts.text_background);
  const textBg = $derived<Background>(ownBgFile ? { type: "image", file: ownBgFile } : { type: "color", color: "#000000" });
  // Interativo embaixo de um texto com fundo próprio fica escondido (volta quando o texto sai).
  const itOnAir = $derived(!!interactive?.showing && mode !== "black" && !(ownBg && above(stack, "text", "interactive")));
  const showCamera = $derived(L.media && (mode === "normal" || mode === "clear") && !!camera && !ownBg);
  const visual = $derived(media && media.kind !== "audio" && !camera ? media : null);
  const showMedia = $derived(L.media && (mode === "normal" || mode === "clear") && !!visual && !ended && !ownBg);
  $effect(() => {
    if (interactive?.quiz) quizLink.load();
  });
  // Véu escuro atrás do texto só quando há algo embaixo dele na pilha.
  const scrim = $derived(
    ((showMedia || showCamera) && above(stack, "text", "media")) ||
      (itOnAir && above(stack, "text", "interactive")),
  );
  // Fundo em loop sem som, no modo leve, fica parado (só a miniatura).
  const isLoopBg = $derived(!!visual && visual.kind === "video" && visual.looped && !!playback?.muted);
  const playVideo = $derived(
    !!visual && visual.kind === "video" && motion && !(isLoopBg && !videoBackground) && !recovery.safe,
  );

  let videoEl: HTMLVideoElement | undefined = $state();
  // Volume e mudo mudam sem mexer na posição.
  $effect(() => {
    const v = videoEl;
    if (!v || !playback) return;
    v.volume = playback.volume / 100;
    v.muted = !audible || playback.muted;
  });
  // A posição só é acertada quando chega um comando (tocar, pausar, pular) e,
  // tocando, numa checagem lenta que só corrige deriva grande. Antes ela
  // rodava a cada troca de slide e a cada 3 s, e cada salto engasgava o vídeo.
  const pbKey = $derived(playbackKey(playback));
  const mediaKey = $derived(visual ? `${visual.file}|${visual.looped}|${visual.duration_ms}` : "");
  $effect(() => {
    void pbKey;
    void mediaKey;
    const v = videoEl;
    if (!v) return;
    const pb = untrack(() => playback);
    const m = untrack(() => visual);
    if (!pb || !m) return;
    const sync = (tol: number) => syncVideo(v, pb, m.looped, m.duration_ms, tol);
    sync(400);
    // Ao carregar, acerta de novo (o primeiro acerto pode ter vindo cedo).
    const onReady = () => sync(400);
    v.addEventListener("loadedmetadata", onReady, { once: true });
    if (!pb.playing) return () => v.removeEventListener("loadedmetadata", onReady);
    // Telão com som manda no ritmo: só corrige se escorregar muito.
    const t = setInterval(() => sync(audible ? 3000 : 1500), 5000);
    return () => {
      clearInterval(t);
      v.removeEventListener("loadedmetadata", onReady);
    };
  });

  const key = $derived(showText ? `${slide?.label}\u0000${slide?.text}` : `__${mode}`);

  // Ajuste automático do tamanho da letra para caber sem cortar palavras.
  let textEl: HTMLDivElement | undefined = $state();
  $effect(() => {
    void key;
    void textScale;
    void safeMargin;
    void footer;
    const sizeMax = TEXT_MAX_PX[ts.size];
    void ts.font;
    void ts.weight;
    const el = textEl;
    if (!el) return;
    const max = Math.round((sizeMax * textScale) / 100);
    let size = max;
    el.style.fontSize = `${size}px`;
    while (size > Math.min(36, max) && (el.scrollHeight > el.clientHeight + 1 || el.scrollWidth > el.clientWidth + 1)) {
      size -= 4;
      el.style.fontSize = `${size}px`;
    }
  });
</script>

<div class={["frame", { transparent }]} bind:clientWidth={width}>
  <div class="stage" style:transform={`scale(${scale})`}>
    {#if mode !== "black"}
      <!-- nível 0 -->
      {#if L.media && !transparent}<BgLayer background={ownBg ? textBg : wallpaper} motion={motion && videoBackground} />{/if}

      <!-- nível 1 -->
      {#key camera}
        {#if showCamera && camera}
          <div class="layer" style:z-index={z("media")} transition:fade={{ duration: dur }}><CameraFeed id={camera} live={motion} /></div>
        {/if}
      {/key}
      {#key visual?.file}
        {#if showMedia && visual}
          <div class="layer media" style:z-index={z("media")} transition:fade={{ duration: dur }}>
            {#if playVideo}
              <!-- svelte-ignore a11y_media_has_caption -->
              <video bind:this={videoEl} class={{ cover: isLoopBg }} src={mediaUrl(visual.file)} playsinline preload="auto"></video>
            {:else if visual.kind === "video"}
              {#if visual.thumb}<img class={{ cover: isLoopBg }} src={mediaUrl(visual.thumb)} alt="" />{/if}
              {#if !isLoopBg}<div class="play"></div>{/if}
            {:else}
              <img src={mediaUrl(visual.file)} alt="" decoding="async" />
            {/if}
          </div>
        {/if}
      {/key}
      {#if media?.kind === "audio"}<div class="note" style:z-index={z("media")}>♪</div>{/if}
    {/if}

    {#if mode === "logo"}
      <div class="logo" transition:fade={{ duration: dur }}>
        <div class="church">{logoText || "Lumen"}</div>
      </div>
    {/if}

    <!-- slide em imagem (apresentação importada) -->
    {#key slide?.image}
      {#if mode === "normal" && L.text && slide?.image}
        <div class="layer slideimg" style:z-index={z("text")} transition:fade={{ duration: dur }}><img src={mediaUrl(slide.image)} alt="" decoding="async" /></div>
      {/if}
    {/key}

    <!-- nível 2 -->
    {#key key}
      {#if showText && slide}
        <div class="content-wrap" style:z-index={z("text")} transition:fade={{ duration: dur }}>
          {#if scrim && !ts.contrast}<div class="scrim"></div>{/if}
          <div class="content" style:inset={safeMargin ? `${96 + safeMargin * 10.8}px ${160 + safeMargin * 19.2}px` : null}
            style:justify-content={justify[ts.position]} style:font-family={font}>
            <div class={["block", { band: ts.contrast }]} style:align-items={alignItems[ts.align]} style:text-align={ts.align}>
              <div class={["text", { flat: !effects || !ts.shadow }]} style:font-weight={TEXT_WEIGHT[ts.weight]} bind:this={textEl}>{slide.text}</div>
              {#if footer}<div class="footer">{footer}</div>{/if}
            </div>
          </div>
        </div>
      {/if}
    {/key}

    {#if L.clock && mode !== "black"}
      <div class="clock" style:top={`${32 + safeMargin * 10.8}px`} style:right={`${48 + safeMargin * 19.2}px`}>{clock}</div>
    {/if}

    {#if itOnAir && interactive}
      <div class="layer" style:z-index={z("interactive")} transition:fade={{ duration: dur }}><InteractiveScreen it={interactive} qr={quizLink.qr} url={quizLink.url} preparing={quizLink.preparing} /></div>
    {/if}

    {#if alert && L.alerts && mode !== "black"}
      <div class="alert" style:bottom={`${safeMargin * 10.8}px`} transition:fade={{ duration: dur }}>
        <span class="tag">AVISO</span>
        <span>{alert.text}</span>
      </div>
    {/if}
  </div>
</div>

<style>
  .frame {
    position: relative;
    width: 100%;
    aspect-ratio: 16 / 9;
    overflow: hidden;
    background: #000;
    border-radius: inherit;
  }
  .stage {
    position: absolute;
    left: 0;
    top: 0;
    width: 1920px;
    height: 1080px;
    transform-origin: 0 0;
    background: #000;
    color: #fff;
    font-family: "Inter", system-ui, sans-serif;
  }
  .frame.transparent, .frame.transparent .stage { background: transparent; }
  .layer { position: absolute; inset: 0; width: 100%; height: 100%; }
  .slideimg { background: #000; }
  .slideimg img { width: 100%; height: 100%; object-fit: contain; display: block; }
  .clock { position: absolute; z-index: 6; font-size: 52px; font-weight: 800; font-variant-numeric: tabular-nums;
    text-shadow: 0 2px 12px rgba(0, 0, 0, 0.6); }
  .scrim { position: absolute; inset: 0; background: rgba(0, 0, 0, 0.38); }
  .note { position: absolute; right: 48px; top: 40px; font-size: 64px; opacity: 0.85; }
  /* Grade do tamanho exato da tela: sem isso, foto/vídeo em pé estica a
     linha da grade e só a parte de cima aparece. */
  .media { background: #000; display: grid; grid-template: 100% / 100%; place-items: center; }
  .media img, .media video { width: 100%; height: 100%; object-fit: contain; }
  .media .cover { object-fit: cover; }
  .content-wrap { position: absolute; inset: 0; }
  .play {
    position: absolute; width: 0; height: 0;
    border-left: 150px solid rgba(255, 255, 255, 0.85);
    border-top: 90px solid transparent; border-bottom: 90px solid transparent;
    filter: drop-shadow(0 6px 24px rgba(0, 0, 0, 0.5));
  }
  .content {
    position: absolute;
    inset: 96px 160px;
    display: flex;
    flex-direction: column;
    justify-content: center;
  }
  .block {
    position: relative;
    isolation: isolate;
    width: 100%;
    max-height: 100%;
    display: flex;
    flex-direction: column;
    gap: 40px;
  }
  /* Alto contraste: faixa escura de ponta a ponta atrás do texto. */
  .block.band::before {
    content: "";
    position: absolute;
    z-index: -1;
    left: -2000px;
    right: -2000px;
    top: -40px;
    bottom: -40px;
    background: rgba(0, 0, 0, 0.82);
  }
  .text {
    width: 100%;
    max-height: 760px;
    overflow: hidden;
    white-space: pre-line;
    line-height: 1.18;
    text-wrap: balance;
    text-shadow: 0 4px 18px rgba(0, 0, 0, 0.55);
  }
  .text.flat { text-shadow: none; }
  .footer {
    font-size: 34px;
    font-weight: 600;
    letter-spacing: 0.14em;
    opacity: 0.75;
  }
  .alert {
    position: absolute;
    z-index: 7;
    left: 0;
    right: 0;
    bottom: 0;
    height: 96px;
    background: rgba(0, 0, 0, 0.6);
    display: flex;
    align-items: center;
    gap: 28px;
    padding: 0 48px;
    font-size: 36px;
    font-weight: 600;
  }
  .tag {
    background: #ffb547;
    color: #1a1200;
    font-weight: 800;
    font-size: 24px;
    padding: 8px 26px;
    border-radius: 999px;
  }
  .logo {
    position: absolute;
    z-index: 1;
    inset: 0;
    background: #000;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 36px;
  }
  /* Só o nome da igreja (igual a `draw_logo` do telão nativo). */
  .church { font-size: 96px; font-weight: 800; text-align: center; padding: 0 120px; line-height: 1.2; }
</style>
