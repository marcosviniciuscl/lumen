<script lang="ts">
  // Vídeo no ar (prancha 16c): linha do tempo com quadros do vídeo, Início,
  // −10 s, Pausar, +10 s, o que fazer ao terminar, volume e por onde sai o som.
  import { live } from "../../live.svelte";
  import { now as clockNow } from "../../clock";
  import { fmtTime, isRemote, mediaUrl, playbackPosition, videoFrames } from "../../media";
  import { sound } from "../../sound.svelte";
  import type { ServiceItem } from "../../api";
  import Icon from "../Icon.svelte";
  import Select from "../Select.svelte";

  let { item }: { item: ServiceItem | null } = $props();

  const s = $derived(live.state!);
  const media = $derived(s.live_media!);
  const p = $derived(s.playback);
  const dur = $derived(media.duration_ms);

  let now = $state(clockNow());
  $effect(() => {
    if (!p.playing) return;
    const t = setInterval(() => (now = clockNow()), 250);
    return () => clearInterval(t);
  });
  const raw = $derived(playbackPosition(p, p.playing ? now : clockNow()));
  const pos = $derived(dur > 0 ? (media.looped ? raw % dur : Math.min(raw, dur)) : raw);
  const ended = $derived(dur > 0 && !media.looped && raw >= dur);
  const playing = $derived(p.playing && !ended);

  // Quadros da linha do tempo (no modo leve, só a miniatura).
  const N = 8;
  let frames = $state<string[]>([]);
  $effect(() => {
    const file = media.file;
    frames = [];
    if (!live.perf.live_thumbnails || isRemote(file)) return;
    let gone = false;
    videoFrames(file, N).then((f) => !gone && (frames = f)).catch(() => {});
    return () => (gone = true);
  });
  const thumb = $derived(media.thumb ? mediaUrl(media.thumb) : "");
  // Do celular: quanto já chegou e se está esperando a rede.
  const phone = $derived(s.phone_load?.find((l) => l.file === media.file));

  // Arrastar na linha do tempo.
  let drag = $state<number | null>(null);
  const shown = $derived(drag ?? pos);
  const pct = $derived(dur > 0 ? Math.min(100, (shown / dur) * 100) : 0);
  const timeNote = $derived(
    [dur > 0 ? `/ ${fmtTime(dur)}` : "", ended ? "terminou" : dur > 0 ? `faltam ${fmtTime(Math.max(0, dur - shown))}` : "", !p.playing && !ended ? "pausado" : ""]
      .filter(Boolean)
      .join(" · "),
  );
  let stripEl: HTMLElement | undefined = $state();
  const at = (e: PointerEvent) => {
    const r = stripEl!.getBoundingClientRect();
    return Math.max(0, Math.min(1, (e.clientX - r.left) / r.width)) * dur;
  };
  function down(e: PointerEvent) {
    if (!dur) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    drag = at(e);
  }
  const move = (e: PointerEvent) => drag !== null && (drag = at(e));
  function up() {
    if (drag === null) return;
    seek(drag);
    drag = null;
  }

  function seek(ms: number) {
    live.send({ type: "media_seek", ms: Math.round(Math.max(0, dur ? Math.min(ms, dur) : ms)) });
  }
  function toggle() {
    if (ended) {
      seek(0);
      live.send({ type: "media_play" });
    } else live.send({ type: p.playing ? "media_pause" : "media_play" });
  }
  function start() {
    seek(0);
    if (ended) live.send({ type: "media_play" });
  }

  // Ao terminar: some (mostra o que está embaixo), fica no último quadro ou repete.
  // "Parar no fim" vale para todos os vídeos (Configurações › Vídeos e imagens).
  const end = $derived(media.looped ? "repeat" : live.general?.video_end_hold ? "hold" : "off");
  function setEnd(v: "off" | "hold" | "repeat") {
    const id = item?.id ?? s.live_media_item;
    if (id && media.looped !== (v === "repeat")) live.send({ type: "set_item_loop", item: id, looped: v === "repeat" });
    if (v !== "repeat" && !!live.general?.video_end_hold !== (v === "hold")) live.patchGeneral({ video_end_hold: v === "hold" });
  }
  const ENDS = [
    { v: "off", label: "Tirar do ar" },
    { v: "hold", label: "Parar no fim" },
    { v: "repeat", label: "Repetir" },
  ] as const;

  const vol = $derived(p.muted ? 0 : p.volume);
  function setVolume(v: number) {
    live.send({ type: "media_volume", volume: v });
    if (p.muted && v > 0) live.send({ type: "media_mute", muted: false });
  }

  const deviceOptions = $derived([
    { value: "", label: "Padrão do sistema" },
    ...sound.devices.map((d) => ({ value: d.name, label: d.description || d.name })),
  ]);
</script>

<div class="lvd">
  <div class="lvd-label"><b>Linha do tempo</b><span>clique ou arraste para pular</span></div>
  <div class="lvd-strip" bind:this={stripEl} role="slider" tabindex="0" aria-label="Posição do vídeo"
    aria-valuemin={0} aria-valuemax={dur} aria-valuenow={Math.round(shown)} aria-valuetext={fmtTime(shown)}
    onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={() => (drag = null)}
    onkeydown={(e) => {
      if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
        e.preventDefault();
        e.stopPropagation();
        seek(pos + (e.key === "ArrowLeft" ? -5000 : 5000));
      }
    }}>
    {#each Array.from({ length: N }, (_, i) => i) as i (i)}
      <span class="lvd-frame" style:background-image={frames[i] ? `url(${frames[i]})` : thumb ? `url(${thumb})` : undefined}></span>
    {/each}
    <span class="lvd-played" style:width={`${pct}%`}></span>
    {#if phone?.loaded != null}
      <span class="lvd-loaded" style:width={`${phone.loaded / 10}%`}></span>
    {/if}
    <span class="lvd-needle" style:left={`${pct}%`}></span>
    {#if phone?.waiting}
      <span class="lvd-wait" role="status"><i></i> Carregando do celular…</span>
    {/if}
  </div>
  <div class="lvd-scale">
    <span>00:00</span>
    <span class="lvd-pill" style:left={`${pct}%`}>{fmtTime(shown)}</span>
    <span>{dur > 0 ? fmtTime(dur) : "--:--"}</span>
  </div>

  <div class="lvd-ctrl">
    <div class="lvd-time">
      <strong>{fmtTime(shown)}</strong>
      <span>{timeNote}</span>
    </div>
    <button class="lvd-b" onclick={start}><Icon name="restart" size={16} /> Início</button>
    <button class="lvd-b lvd-s" onclick={() => seek(pos - 10000)}>−10 s</button>
    <button class="lvd-b lvd-main primary" onclick={toggle}>
      <Icon name={playing ? "pause" : "play"} size={18} /> {playing ? "Pausar" : ended ? "Ver de novo" : "Tocar"}
    </button>
    <button class="lvd-b lvd-s" onclick={() => seek(pos + 10000)}>+10 s</button>
  </div>

  <div class="lvd-opts">
    <div class="lvd-opt">
      <span class="lvd-k">Ao terminar</span>
      <div class="lvd-seg">
        {#each ENDS as o (o.v)}
          <button class={{ on: end === o.v }} disabled={o.v === "repeat" && !item && !s.live_media_item} onclick={() => setEnd(o.v)}>{o.label}</button>
        {/each}
      </div>
    </div>
    <div class="lvd-opt">
      <span class="lvd-k">Volume</span>
      <div class="lvd-vol">
        <button class="icon ghost" title={p.muted ? "Ligar o som" : "Sem som"} onclick={() => live.send({ type: "media_mute", muted: !p.muted })}>
          <Icon name={p.muted || p.volume === 0 ? "volumeOff" : "volume"} size={16} />
        </button>
        <input class="range" type="range" min="0" max="100" value={vol} style:--p={`${vol}%`} aria-label="Volume"
          onchange={(e) => setVolume(+e.currentTarget.value)} />
        <b>{vol}%</b>
      </div>
    </div>
    <div class="lvd-opt">
      <span class="lvd-k">Som sai em</span>
      <Select label="Som sai em" value={live.general?.audio_device ?? ""} options={deviceOptions} disabled={!sound.available}
        title={sound.available ? "Por onde sai o som (vale para todos os vídeos e músicas)" : "O som sai pelo aparelho padrão do sistema"}
        onchange={(v) => live.patchGeneral({ audio_device: v || null })} />
    </div>
  </div>
</div>

<style>
  .lvd { flex: 1; min-height: 0; overflow-y: auto; background: var(--s1); border-radius: 12px; padding: 22px 18px; display: flex; flex-direction: column; }
  .lvd > * { flex-shrink: 0; }
  .lvd-label { display: flex; gap: 20px; align-items: baseline; margin-bottom: 14px; font-size: 12px; font-weight: 500; color: var(--dim); }
  .lvd-label b { font-weight: 600; letter-spacing: .02em; text-transform: uppercase; color: var(--mu); }
  .lvd-strip {
    position: relative; display: grid; grid-template-columns: repeat(8, 1fr); gap: 4px; padding: 2px; height: 170px;
    background: var(--bg); border-radius: 10px; overflow: hidden; cursor: pointer; touch-action: none; outline: none;
  }
  .lvd-strip:focus-visible { box-shadow: 0 0 0 2px var(--pr); }
  .lvd-frame { border-radius: 6px; background: var(--s2) center / cover no-repeat; }
  .lvd-played { position: absolute; left: 0; top: 0; bottom: 0; background: rgba(0, 0, 0, .4); pointer-events: none; }
  .lvd-loaded { position: absolute; left: 0; bottom: 0; height: 8px; background: var(--mu); pointer-events: none; }
  .lvd-wait { position: absolute; inset: 0; display: flex; align-items: center; justify-content: center; gap: 10px; background: rgba(0, 0, 0, .55); color: #fff; font-size: 15px; font-weight: 600; pointer-events: none; }
  .lvd-wait i { width: 20px; height: 20px; border-radius: 50%; border: 3px solid rgba(255, 255, 255, .3); border-top-color: #fff; animation: lvd-turn .8s linear infinite; }
  @keyframes lvd-turn { to { transform: rotate(1turn); } }
  .lvd-needle { position: absolute; top: 0; bottom: 0; width: 3px; margin-left: -1px; background: var(--live); pointer-events: none; }
  .lvd-scale { position: relative; display: flex; justify-content: space-between; height: 32px; padding-top: 10px; font-size: 12px; font-weight: 500; color: var(--dim); }
  .lvd-pill { position: absolute; top: 7px; transform: translateX(-50%); padding: 3px 10px; border-radius: 6px; background: var(--live); color: #fff; font-weight: 700; font-variant-numeric: tabular-nums; }
  .lvd-ctrl { display: flex; align-items: center; gap: 10px; padding: 24px 0 32px; border-bottom: 1px solid var(--bd); }
  .lvd-time { flex: 1; min-width: 0; display: flex; align-items: baseline; gap: 14px; white-space: nowrap; }
  .lvd-time strong { font-size: 44px; font-weight: 700; font-variant-numeric: tabular-nums; line-height: 1; }
  .lvd-time span { color: var(--mu); font-size: 16px; font-weight: 500; overflow: hidden; text-overflow: ellipsis; }
  .lvd-b { height: 64px; min-width: 120px; border-radius: 14px; font-size: 15px; font-weight: 700; gap: 8px; flex-shrink: 0; }
  .lvd-s { min-width: 100px; }
  .lvd-main { min-width: 180px; font-size: 17px; }
  .lvd-opts { display: grid; grid-template-columns: 412px minmax(200px, 360px) minmax(200px, 1fr); gap: 40px; padding: 22px 0 8px; }
  .lvd-opt { display: flex; flex-direction: column; gap: 10px; min-width: 0; }
  .lvd-k { font-size: 12px; font-weight: 600; letter-spacing: .02em; text-transform: uppercase; color: var(--mu); }
  .lvd-seg { display: flex; gap: 8px; }
  .lvd-seg button { flex: 1; height: 36px; padding: 0 8px; border-radius: 8px; font-size: 13px; color: var(--mu); }
  .lvd-seg button.on { color: var(--tx); background: color-mix(in srgb, var(--pr) 16%, transparent); box-shadow: inset 0 0 0 1px var(--pr); }
  .lvd-vol { display: flex; align-items: center; gap: 10px; height: 36px; }
  .lvd-vol input { flex: 1; min-width: 0; }
  .lvd-vol b { min-width: 40px; font-size: 14px; font-weight: 600; }
  .lvd-opt :global(.ui-select) { height: 36px; }
  /* Tela estreita: os botões descem para baixo do tempo e as opções empilham. */
  @media (max-width: 1500px) {
    .lvd-ctrl { flex-wrap: wrap; }
    .lvd-time { flex-basis: 100%; margin-bottom: 8px; }
    .lvd-opts { grid-template-columns: repeat(auto-fit, minmax(300px, 1fr)); gap: 18px 28px; }
  }
  /* Janela baixa (notebook): linha do tempo e botões menores, para "Ao terminar" caber. */
  @media (max-height: 900px) {
    .lvd { padding: 16px 18px; }
    .lvd-strip { height: 104px; }
    .lvd-ctrl { padding: 14px 0 18px; }
    .lvd-time strong { font-size: 34px; }
    .lvd-b { height: 50px; }
    .lvd-opts { padding-top: 16px; gap: 14px; }
  }
</style>
