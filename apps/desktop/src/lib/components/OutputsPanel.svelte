<script lang="ts">
  // Coluna da direita: ao vivo, próximo, transição, pregação e aviso rápido.
  // A ordem das camadas (pilha) não aparece: o último colocado fica por cima.
  // Fica ao lado de todas as telas, inclusive a Ao vivo. Clicar no monitor abre a tela Ao vivo.
  import { live } from "../live.svelte";
  import { onMount } from "svelte";
  import { api, onMedia, type MediaItem } from "../api";
  import Icon from "./Icon.svelte";
  import SlideView from "./SlideView.svelte";
  import Player from "./Player.svelte";
  import LiveTools from "./LiveTools.svelte";
  import { screens } from "../screens.svelte";
  import { sound } from "../sound.svelte";
  import { keyLabel, keysFor, type ActionId } from "../controls.svelte";
  import type { OutputMode } from "../api";
  import { busOf } from "../scenes";

  let { onopen }: { onopen?: () => void } = $props();

  const s = $derived(live.state);

  // Sem libmpv e sem o telão principal aberto, o som do vídeo sai daqui
  // (com ela, o programa toca: src-tauri/src/sound.rs). Assim o vídeo nunca
  // fica mudo.
  onMount(() => screens.init());
  const monitorSound = $derived(!sound.available && !screens.open.includes("main"));

  // Nomes da biblioteca, para o player mostrar o que está tocando.
  let library = $state<MediaItem[]>([]);
  const loadLibrary = () => api.listMedia("all", "").then((l) => (library = l)).catch(() => {});
  onMount(() => {
    loadLibrary();
    onMedia(loadLibrary);
  });

  // Telão aberto que segue as cenas, com uma cena no ar sem a camada de projeção: o que foi
  // projetado não aparece lá. Avisa e oferece a cena "Só projeção". Só com algo no ar.
  const sceneOff = $derived.by(() => {
    if (!s || !(s.live_slide || s.live_media || s.interactive.showing)) return null;
    for (const o of screens.list) {
      if (o.role !== "presentation" || !o.scenes || o.network || !screens.open.includes(o.id)) continue;
      const sc = s.scene_set.scenes.find((x) => x.id === busOf(s, o.id).program);
      const shows = (t: string) => !!sc?.layers.some((l) => l.visible && l.type === t);
      // Só texto no ar: a legenda também mostra.
      const ok = shows("projection") || (!s.live_media && !s.interactive.showing && shows("caption"));
      if (sc && !ok) return { output: o.id, scene: sc.name };
    }
    return null;
  });
  const onlyProjection = $derived(
    s?.scene_set.scenes.find((x) => x.template === "projecao") ??
      s?.scene_set.scenes.find((x) => x.layers.some((l) => l.visible && l.type === "projection" && l.w >= 99 && l.h >= 99)),
  );

  const modeLabel: Record<string, string> = {
    clear: "Texto oculto",
    background: "Só papel de parede",
    logo: "Logo",
    black: "Tela preta",
  };

  // Papel de parede, logo e tela preta: guardados no "⋯" ao lado do Ocultar
  // (as teclas continuam valendo; o modo ligado aparece ao lado de "Ao vivo").
  const SCREEN_MODES: { mode: OutputMode & ActionId; label: string }[] = [
    { mode: "background", label: "Só o papel de parede" },
    { mode: "logo", label: "Logo da igreja" },
    { mode: "black", label: "Tela preta" },
  ];
  let moreOpen = $state(false);
  let moreEl: HTMLElement | undefined = $state();
  const keyOf = (id: ActionId) => {
    const k = keysFor(id, live.general?.controls)[0];
    return k ? keyLabel(k) : "";
  };

  $effect(() => {
    if (!moreOpen) return;
    const outside = (e: PointerEvent) => {
      if (moreEl && !moreEl.contains(e.target as Node)) moreOpen = false;
    };
    const esc = (e: KeyboardEvent) => {
      if (e.key === "Escape") moreOpen = false;
    };
    window.addEventListener("pointerdown", outside, true);
    window.addEventListener("keydown", esc);
    return () => {
      window.removeEventListener("pointerdown", outside, true);
      window.removeEventListener("keydown", esc);
    };
  });
</script>

<aside class="outputs scroll">
  {#if s}
    <div class="row-head">
      <span class="dot"></span>
      <span class="label live-l">Ao vivo</span>
      {#if s.mode !== "normal"}<span class="mode">{modeLabel[s.mode]}</span>{/if}
      <span class="spacer"></span>
      {#if s.live || s.live_media || s.live_camera}
        <button class="ghost off" title="Tira texto, mídia, câmera, interativo e aviso: volta ao papel de parede" onclick={() => live.send({ type: "clear_live" })}>
          <Icon name="x" size={14} /> Tirar tudo
        </button>
      {/if}
    </div>
    <div class="monitor live-m" role="button" tabindex="0" title="Abrir a tela Ao vivo"
      onclick={() => onopen?.()} onkeydown={(e) => e.key === "Enter" && onopen?.()}>
      <SlideView interactive={s.interactive} stack={s.stack} audible={monitorSound} slide={s.live_slide} wallpaper={s.wallpaper} mode={s.mode} alert={s.alert}
        animate={s.transition === "fade" && live.perf.transitions} durationMs={s.transition_ms}
        effects={live.perf.text_effects} logoText={live.general?.church_name}
        media={s.live_media} camera={s.live_camera} playback={s.playback}
        motion={live.perf.live_thumbnails || monitorSound} videoBackground={live.perf.video_backgrounds} />
    </div>

    {#if sceneOff}
      <div class="sc-warn" role="status">
        <Icon name="alert" size={15} />
        <span>A cena no ar ({sceneOff.scene}) não mostra a projeção</span>
        {#if onlyProjection}
          <button onclick={() => live.send({ type: "scene_program", output: sceneOff!.output, scene: onlyProjection!.id })}>
            Trocar para {onlyProjection.name}
          </button>
        {/if}
      </div>
    {/if}

    {#if s.live_media?.kind === "video" || s.live_audio}<Player nameOf={(f) => library.find((m) => m.file === f)?.name ?? ""} />{/if}

    <div class="nav">
      <button onclick={() => live.send({ type: "prev" })}><Icon name="chevronLeft" size={16} /> Anterior</button>
      <button onclick={() => live.send({ type: "next" })}>Próximo <Icon name="chevronRight" size={16} /></button>
      <button class={{ on: s.mode === "clear" }} onclick={() => live.send({ type: "toggle_mode", mode: "clear" })}>
        <Icon name="eyeOff" size={16} /> Ocultar
      </button>
      <div class="more" bind:this={moreEl}>
        <button class={["more-btn", { on: SCREEN_MODES.some((m) => m.mode === s.mode) }]} aria-label="Papel de parede, logo ou tela preta"
          title="Papel de parede, logo ou tela preta" aria-expanded={moreOpen} onclick={() => (moreOpen = !moreOpen)}>
          <Icon name="more" size={18} />
        </button>
        {#if moreOpen}
          <div class="menu" role="menu">
            {#each SCREEN_MODES as m}
              <button role="menuitemcheckbox" aria-checked={s.mode === m.mode} class={{ on: s.mode === m.mode }}
                onclick={() => { live.send({ type: "toggle_mode", mode: m.mode }); moreOpen = false; }}>
                <span>{m.label}</span>
                {#if keyOf(m.mode)}<kbd>{keyOf(m.mode)}</kbd>{/if}
              </button>
            {/each}
          </div>
        {/if}
      </div>
    </div>

    <div class="row-head"><span class="label prev-l">Próximo / prévia</span></div>
    <div class="monitor prev-m">
      <!-- Prévia: como vai ficar (texto entra por cima da mídia que já está no ar). -->
      <SlideView slide={s.preview_slide} wallpaper={s.wallpaper} effects={live.perf.text_effects}
        media={s.preview_media ?? (s.preview_slide?.text && (!s.live_media_item || s.live_media?.looped) ? s.live_media : null)} playback={s.playback} />
    </div>

    <LiveTools />
  {/if}
</aside>

<style>
  /* Janela baixa: o painel rola em vez de achatar as telas. */
  .outputs > :global(*) { flex-shrink: 0; }
  .outputs {
    grid-area: outputs;
    background: var(--s1);
    border-left: 1px solid var(--bd);
    padding: 20px 22px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .row-head { display: flex; align-items: center; gap: 8px; }
  .spacer { flex: 1; }
  .dot { width: 9px; height: 9px; border-radius: 50%; background: var(--live); }
  .live-l { color: var(--live); }
  .prev-l { color: var(--pr-l); margin-top: 6px; }
  .mode { background: color-mix(in srgb, var(--live) 18%, transparent); color: var(--live); font-size: 11px; font-weight: 700; padding: 3px 8px; border-radius: 999px; }
  .monitor { border-radius: 12px; overflow: hidden; }
  .live-m { box-shadow: 0 0 0 2px var(--live); cursor: pointer; }
  .prev-m { box-shadow: 0 0 0 2px var(--pr); width: 70%; }
  .sc-warn { display: flex; align-items: center; flex-wrap: wrap; gap: 6px 8px; padding: 8px 10px; border-radius: 10px; font-size: 12.5px;
    line-height: 1.35; background: color-mix(in srgb, var(--warn) 14%, transparent); color: var(--tx); }
  .sc-warn > :global(svg) { color: var(--warn); flex-shrink: 0; }
  .sc-warn span { flex: 1; min-width: 140px; }
  .sc-warn button { height: 28px; padding: 0 10px; font-size: 12px; }
  .off { height: 26px; padding: 0 8px; font-size: 12px; gap: 4px; }
  .nav { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)) 40px; gap: 8px; }
  .nav > button { height: 40px; min-width: 0; padding: 0 8px; overflow: hidden; white-space: nowrap; }
  .nav button.on { background: var(--live); color: #fff; }
  .more { position: relative; }
  .more-btn { width: 40px; height: 40px; padding: 0; display: grid; place-items: center; }
  .menu {
    position: absolute; top: calc(100% + 6px); right: 0; z-index: 40; min-width: 230px; padding: 6px;
    display: grid; gap: 2px; background: var(--s1); border: 1px solid var(--bd); border-radius: 12px;
    box-shadow: 0 14px 36px rgba(0, 0, 0, 0.4);
  }
  .menu button {
    height: 38px; justify-content: space-between; gap: 12px; padding: 0 10px; background: transparent;
    font-weight: 500; text-align: left;
  }
  .menu button:hover { background: var(--s2); }
  .menu button.on { background: var(--live); color: #fff; }
  .menu kbd { background: var(--s3); color: var(--mu); border-radius: 6px; padding: 2px 7px; font: 600 11px inherit; }
  .menu button.on kbd { background: rgba(255, 255, 255, 0.2); color: #fff; }
</style>
