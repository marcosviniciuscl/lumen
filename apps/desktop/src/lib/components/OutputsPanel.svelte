<script lang="ts">
  // Coluna da direita: ao vivo, próximo, fundo, transição e aviso rápido.
  import { live } from "../live.svelte";
  import { onMount } from "svelte";
  import { api, onMedia, timerElapsed, type MediaItem } from "../api";
  import { clockDur, ticker } from "../time.svelte";
  import { mediaUrl } from "../media";
  import Icon from "./Icon.svelte";
  import SlideView from "./SlideView.svelte";
  import Player from "./Player.svelte";

  const s = $derived(live.state);
  const liveItem = $derived(live.item(s?.live?.item));

  const mediaItem = $derived(live.item(s?.live_media_item ?? undefined));
  const cameraName = $derived(s?.cameras.find((c) => c.id === s?.live_camera)?.name ?? "celular");

  // Fundos da biblioteca: vão para o nível 1 (foto/vídeo em loop).
  let mediaBgs = $state<MediaItem[]>([]);
  const loadBgs = () => api.listMedia("backgrounds", "").then((l) => (mediaBgs = l.slice(0, 9))).catch(() => {});
  onMount(() => {
    loadBgs();
    onMedia(loadBgs);
  });
  const isCurrent = (m: MediaItem) => s?.live_media?.file === m.file;
  const mediaName = (file?: string) =>
    mediaBgs.find((m) => m.file === file)?.name ?? (s?.live_media?.kind === "video" ? "Vídeo" : "Imagem");

  // Retornos: cronômetro da pregação e recado ao pregador.
  const clock = ticker(1000);
  const preach = $derived(s ? timerElapsed(s.stage.preach, clock.now) : 0);
  let stageText = $state("");
  function sendStage() {
    if (s?.stage.message && !stageText.trim()) live.send({ type: "clear_stage_message" });
    else if (stageText.trim()) {
      live.send({ type: "stage_message", text: stageText });
      stageText = "";
    }
  }

  let alertText = $state("");
  function sendAlert() {
    if (s?.alert) live.send({ type: "hide_alert" });
    else if (alertText.trim()) live.send({ type: "show_alert", text: alertText });
  }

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
    <div class="monitor live-m">
      <SlideView interactive={s.interactive} slide={s.live_slide} wallpaper={s.wallpaper} mode={s.mode} alert={s.alert}
        animate={s.transition === "fade" && live.perf.transitions} durationMs={s.transition_ms}
        effects={live.perf.text_effects} logoText={live.general?.church_name}
        media={s.live_media} camera={s.live_camera} playback={s.playback}
        motion={live.perf.live_thumbnails} videoBackground={live.perf.video_backgrounds} />
    </div>

    <!-- O que está em cada nível -->
    <div class="layers">
      <div class={["lay", { on: !!s.live }]}>
        <span class="lv">2</span><Icon name="type" size={14} />
        <span class="what">{#if s.live && liveItem}{liveItem.title} <span class="muted">· {s.live_slide?.label} {s.live.slide + 1}/{liveItem.slides.length}</span>{:else}<span class="muted">Sem texto</span>{/if}</span>
        {#if s.live}<button class="ghost x" title="Tirar o texto" onclick={() => live.send({ type: "clear_text" })}><Icon name="x" size={13} /></button>{/if}
      </div>
      {#if s.live_camera}
        <div class="lay on">
          <span class="lv">1</span><Icon name="camera" size={14} />
          <span class="what">Câmera · {cameraName}</span>
          <button class="ghost x" title="Tirar a câmera" onclick={() => live.send({ type: "hide_camera" })}><Icon name="x" size={13} /></button>
        </div>
      {:else}
      <div class={["lay", { on: !!s.live_media }]}>
        <span class="lv">1</span><Icon name={s.live_media?.kind === "video" ? "video" : "image"} size={14} />
        <span class="what">{#if s.live_media}{mediaItem?.title ?? mediaName(s.live_media.file)}{:else}<span class="muted">Sem foto ou vídeo</span>{/if}</span>
        {#if s.live_media}<button class="ghost x" title="Tirar a foto/vídeo" onclick={() => live.send({ type: "clear_media" })}><Icon name="x" size={13} /></button>{/if}
      </div>
      {/if}
      <div class="lay base">
        <span class="lv">0</span><Icon name="monitor" size={14} /><span class="what muted">Papel de parede</span>
      </div>
    </div>

    {#if s.live_media?.kind === "video" || s.live_audio}<Player nameOf={(f) => mediaBgs.find((m) => m.file === f)?.name ?? ""} />{/if}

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

    <div class="section">
      <span class="label">Fundo (nível 1)</span>
      {#if mediaBgs.length}
        <div class="bgs">
          {#each mediaBgs as m (m.id)}
            <button class={["bg", "media-bg", { sel: isCurrent(m) }]} title={m.name}
              onclick={() => live.send(isCurrent(m) ? { type: "clear_media" } : { type: "set_media_layer", media_id: m.id })}>
              {#if m.thumb || m.kind === "image"}<img src={mediaUrl(m.thumb ?? m.file)} alt="" loading="lazy" />{/if}
              {#if m.kind === "video"}<span class="vid"><Icon name="video" size={10} /></span>{/if}
            </button>
          {/each}
        </div>
      {:else}
        <span class="muted small">Importe fundos em <b>Fundos</b> (imagens ou vídeos em loop).</span>
      {/if}
    </div>

    <div class="section">
      <span class="label">Transição</span>
      {#if !live.perf.transitions}
        <span class="muted small">Desligada pelo modo de desempenho: as trocas são em corte seco.</span>
      {/if}
      <div class="seg">
        <button class={{ on: s.transition === "cut" }} onclick={() => live.send({ type: "set_transition", transition: "cut", ms: s.transition_ms })}>Corte</button>
        <button class={{ on: s.transition === "fade" }} disabled={!live.perf.transitions} onclick={() => live.send({ type: "set_transition", transition: "fade", ms: s.transition_ms })}>Fade</button>
        <select value={s.transition_ms} onchange={(e) => live.send({ type: "set_transition", transition: s.transition, ms: Number(e.currentTarget.value) })}>
          {#each [150, 300, 500, 800, 1200] as ms}<option value={ms}>{ms} ms</option>{/each}
        </select>
      </div>
    </div>

    <div class="section">
      <span class="label">Retornos · pregação</span>
      <div class="preach">
        <span class={["pt", { run: s.stage.preach.running, over: !!s.stage.preach.goal_ms && preach > s.stage.preach.goal_ms }]}>{clockDur(preach)}</span>
        <button class="icon" title={s.stage.preach.running ? "Pausar" : "Iniciar"}
          onclick={() => live.send({ type: s.stage.preach.running ? "preach_pause" : "preach_start" })}>
          <Icon name={s.stage.preach.running ? "pause" : "play"} size={15} />
        </button>
        <button class="icon" title="Zerar" onclick={() => live.send({ type: "preach_reset" })}><Icon name="restart" size={15} /></button>
        <select title="Meta da pregação" value={s.stage.preach.goal_ms / 60000}
          onchange={(e) => live.send({ type: "set_preach_goal", minutes: +e.currentTarget.value })}>
          <option value={0}>sem meta</option>
          {#each [20, 25, 30, 35, 40, 45, 50, 60, 75, 90] as m}<option value={m}>meta {m} min</option>{/each}
        </select>
      </div>
      <div class="alert-row">
        <input bind:value={stageText} placeholder={s.stage.message ? `Na tela: ${s.stage.message.text}` : "Recado ao pregador (só nos retornos)"}
          onkeydown={(e) => e.key === "Enter" && sendStage()} />
        <button class={s.stage.message && !stageText.trim() ? "live" : ""} onclick={sendStage}>
          {s.stage.message && !stageText.trim() ? "Apagar" : "Enviar"}
        </button>
      </div>
    </div>

    <div class="section">
      <span class="label">Aviso rápido na tela</span>
      <div class="alert-row">
        <input bind:value={alertText} placeholder="Ex.: Mãe do Pedro, comparecer ao berçário"
          onkeydown={(e) => e.key === "Enter" && sendAlert()} disabled={!!s.alert} />
        <button class={s.alert ? "live" : "warn"} onclick={sendAlert}>{s.alert ? "Remover" : "Exibir"}</button>
      </div>
    </div>
  {/if}
</aside>

<style>
  /* Janela baixa: o painel rola em vez de achatar as telas. */
  .outputs > :global(*) { flex-shrink: 0; }
  .preach { display: flex; align-items: center; gap: 6px; }
  .pt { font-size: 22px; font-weight: 800; font-variant-numeric: tabular-nums; min-width: 84px; color: var(--mu); }
  .pt.run { color: var(--ok); }
  .pt.over { color: var(--live); }
  .preach select { margin-left: auto; width: auto; }
  .layers { display: flex; flex-direction: column; gap: 4px; }
  .lay { display: flex; align-items: center; gap: 8px; min-height: 30px; padding: 0 4px 0 8px; border-radius: 8px;
    background: var(--s2); color: var(--mu); font-size: 12px; }
  .lay.on { color: var(--tx); box-shadow: inset 2px 0 0 var(--live); }
  .lay.base { background: transparent; }
  .lv { width: 16px; height: 16px; border-radius: 4px; display: grid; place-items: center; font-size: 10px; font-weight: 800;
    background: var(--s3); color: var(--mu); flex: none; }
  .what { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .x { width: 26px; height: 26px; padding: 0; flex: none; }
  .media-bg { position: relative; overflow: hidden; padding: 0; background: #000; }
  .media-bg img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .vid { position: absolute; right: 3px; bottom: 3px; display: grid; place-items: center; width: 16px; height: 16px;
    border-radius: 4px; background: rgba(0, 0, 0, 0.6); color: #fff; }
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
  .small { font-size: 12px; font-weight: 600; }
  .dot { width: 9px; height: 9px; border-radius: 50%; background: var(--live); }
  .live-l { color: var(--live); }
  .prev-l { color: var(--pr-l); margin-top: 6px; }
  .mode { background: color-mix(in srgb, var(--live) 18%, transparent); color: var(--live); font-size: 11px; font-weight: 700; padding: 3px 8px; border-radius: 999px; }
  .monitor { border-radius: 12px; overflow: hidden; }
  .live-m { box-shadow: 0 0 0 2px var(--live); }
  .prev-m { box-shadow: 0 0 0 2px var(--pr); width: 70%; }
  .off { height: 26px; padding: 0 8px; font-size: 12px; gap: 4px; }
  .nav { display: grid; grid-template-columns: 1fr 1fr 1fr; gap: 8px; }
  .nav button { height: 40px; }
  .nav button.on { background: var(--live); color: #fff; }
  .section { display: flex; flex-direction: column; gap: 10px; padding-top: 12px; border-top: 1px solid var(--bd); }
  .bgs { display: grid; grid-template-columns: repeat(5, 1fr); gap: 8px; }
  .bg { height: auto; aspect-ratio: 16 / 9; padding: 0; border-radius: 8px; box-shadow: inset 0 0 0 1px var(--bd); }
  .bg.sel { box-shadow: 0 0 0 2px var(--pr); }
  .seg { display: flex; gap: 6px; }
  .seg button { flex: 1; color: var(--mu); }
  .seg button.on { color: var(--pr-l); background: color-mix(in srgb, var(--pr) 20%, transparent); box-shadow: inset 0 0 0 1px var(--pr); }
  .alert-row { display: flex; gap: 8px; }
  .alert-row input { flex: 1; min-width: 0; height: 40px; }
  .alert-row button { height: 40px; min-width: 92px; }
</style>
