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

  const modeLabel: Record<string, string> = {
    clear: "Texto oculto",
    background: "Só papel de parede",
    logo: "Logo",
    black: "Tela preta",
  };
</script>

<aside class="outputs scroll">
  {#if s}
    <div class="row-head">
      <span class="dot"></span>
      <span class="label live-l">Ao vivo</span>
      {#if s.mode !== "normal"}<span class="mode">{modeLabel[s.mode]}</span>{/if}
      <span class="spacer"></span>
      {#if s.live || s.live_media || s.live_camera}
        <button class="ghost off" title="Tira texto e mídia: volta ao papel de parede" onclick={() => live.send({ type: "clear_live" })}>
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

    {#if s.live_media?.kind === "video" || s.live_audio}<Player nameOf={(f) => library.find((m) => m.file === f)?.name ?? ""} />{/if}

    <div class="nav">
      <button onclick={() => live.send({ type: "prev" })}><Icon name="chevronLeft" size={16} /> Anterior</button>
      <button onclick={() => live.send({ type: "next" })}>Próximo <Icon name="chevronRight" size={16} /></button>
      <button class={{ on: s.mode === "clear" }} onclick={() => live.send({ type: "toggle_mode", mode: "clear" })}>
        <Icon name="eyeOff" size={16} /> Ocultar
      </button>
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
  .off { height: 26px; padding: 0 8px; font-size: 12px; gap: 4px; }
  .nav { display: grid; grid-template-columns: 1fr 1fr 1fr; gap: 8px; }
  .nav button { height: 40px; }
  .nav button.on { background: var(--live); color: #fff; }
</style>
