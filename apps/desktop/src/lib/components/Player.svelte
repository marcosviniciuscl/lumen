<script lang="ts">
  import { now as clockNow } from "../clock";
  // Player único do que está tocando: vídeo do nível 1 ou música.
  // Vídeo com som e música nunca tocam juntos (o núcleo para um quando o
  // outro começa); um fundo mudo em loop pode ficar junto com a música, e aí
  // dá para escolher qual controlar.
  import { live } from "../live.svelte";
  import { fmtTime, mediaUrl, playbackPosition } from "../media";
  import Icon from "./Icon.svelte";

  let { nameOf = () => "" }: { nameOf?: (file: string) => string } = $props();

  const s = $derived(live.state!);
  const hasVideo = $derived(s.live_media?.kind === "video");
  const hasAudio = $derived(!!s.live_audio);

  // Qual controlar: escolha do operador, senão o que está com som.
  let pick = $state<"video" | "audio" | null>(null);
  const audio = $derived.by(() => {
    if (pick === "audio" && hasAudio) return true;
    if (pick === "video" && hasVideo) return false;
    return hasAudio && (!hasVideo || s.playback.muted);
  });

  const media = $derived((audio ? s.live_audio : s.live_media)!);
  const p = $derived(audio ? s.audio_playback : s.playback);
  const itemId = $derived(audio ? s.live_audio_item : s.live_media_item);
  const item = $derived(live.item(itemId ?? undefined));
  const title = $derived(item?.title ?? (nameOf(media.file) || (audio ? "Música" : "Vídeo")));
  const kindLabel = $derived(audio ? "Música" : itemId ? "Vídeo no telão" : "Fundo em vídeo");
  const dur = $derived(media.duration_ms);

  // Relógio só para a barra andar na tela do operador.
  let now = $state(clockNow());
  $effect(() => {
    if (!p.playing) return;
    const t = setInterval(() => (now = clockNow()), 250);
    return () => clearInterval(t);
  });

  const raw = $derived(playbackPosition(p, now));
  const pos = $derived(dur > 0 ? (media.looped ? raw % dur : Math.min(raw, dur)) : raw);
  const ended = $derived(dur > 0 && !media.looped && raw >= dur);
  const playing = $derived(p.playing && !ended);

  let dragging = $state<number | null>(null);
  const shown = $derived(dragging ?? pos);
  const pct = $derived(dur > 0 ? Math.min(100, (shown / dur) * 100) : 0);
  const vol = $derived(p.muted ? 0 : p.volume);
  // Do celular: o cinza na barra é o que já chegou.
  const phone = $derived(s.phone_load?.find((l) => l.file === media.file));
  const loaded = $derived(phone?.loaded != null ? phone.loaded / 10 : 0);

  function seek(ms: number) {
    dragging = null;
    live.send({ type: "media_seek", ms: Math.round(ms), audio });
  }
  function toggle() {
    if (ended) {
      live.send({ type: "media_seek", ms: 0, audio });
      live.send({ type: "media_play", audio });
    } else live.send({ type: p.playing ? "media_pause" : "media_play", audio });
  }
  function stop() {
    live.send(audio ? { type: "stop_audio" } : { type: "clear_media" });
    pick = null;
  }
  function setVolume(v: number) {
    live.send({ type: "media_volume", volume: v, audio });
    if (p.muted && v > 0) live.send({ type: "media_mute", muted: false, audio });
  }
</script>

<div class={["player", { playing }]}>
  {#if hasVideo && hasAudio}
    <div class="which" role="tablist">
      <button role="tab" class={{ on: !audio }} aria-selected={!audio} onclick={() => (pick = "video")}><Icon name="video" size={13} /> Vídeo</button>
      <button role="tab" class={{ on: audio }} aria-selected={audio} onclick={() => (pick = "audio")}><Icon name="music" size={13} /> Música</button>
    </div>
  {/if}

  <div class="top">
    <div class="art">
      {#if !audio && media.thumb}<img src={mediaUrl(media.thumb)} alt="" />{:else}<Icon name={audio ? "music" : "video"} size={20} />{/if}
      {#if playing}<span class="eq" aria-hidden="true"><i></i><i></i><i></i></span>{/if}
    </div>
    <div class="meta">
      <span class="kind">{kindLabel}{#if ended} · <b class="end">terminou</b>{:else if !p.playing} · pausado{/if}{#if phone?.waiting} · <span class="loading"></span> carregando{/if}</span>
      <strong title={title}>{title}</strong>
    </div>
    {#if itemId}
      <button class={["sq", "ghost", { on: media.looped }]} title={media.looped ? "Repetindo" : "Repetir"}
        onclick={() => itemId && live.send({ type: "set_item_loop", item: itemId, looped: !media.looped })}>
        <Icon name="repeat" size={15} />
      </button>
    {/if}
  </div>

  <div class="progress">
    <span class="t">{fmtTime(shown)}</span>
    <input class="range seek" type="range" min="0" max={Math.max(1, dur)} step="100" value={shown}
      style:--p={`${pct}%`} style:--b={`${Math.max(pct, loaded)}%`}
      oninput={(e) => (dragging = +e.currentTarget.value)}
      onchange={(e) => seek(+e.currentTarget.value)}
      aria-label="Posição" />
    <span class="t">{dur > 0 ? `-${fmtTime(Math.max(0, dur - shown))}` : "--:--"}</span>
  </div>

  <div class="ctrls">
    <button class="sq ghost" onclick={() => seek(0)} title="Voltar ao início"><Icon name="restart" size={16} /></button>
    <button class="main" onclick={toggle} title={playing ? "Pausar (Espaço)" : "Tocar (Espaço)"}>
      <Icon name={playing ? "pause" : "play"} size={18} />
    </button>
    <button class="sq ghost" onclick={stop} title={audio ? "Parar a música" : "Parar e tirar o vídeo do telão"}><Icon name="stop" size={16} /></button>
    <span class="spacer"></span>
    <button class="sq ghost" title={p.muted ? "Ligar som" : "Sem som"}
      onclick={() => live.send({ type: "media_mute", muted: !p.muted, audio })}>
      <Icon name={p.muted || p.volume === 0 ? "volumeOff" : "volume"} size={16} />
    </button>
    <input class="range vol" type="range" min="0" max="100" value={vol} style:--p={`${vol}%`}
      onchange={(e) => setVolume(+e.currentTarget.value)} aria-label="Volume" />
  </div>
</div>

<style>
  .player {
    display: flex; flex-direction: column; gap: 10px; padding: 12px 14px 12px;
    border-radius: 14px; background: var(--s2); box-shadow: inset 0 0 0 1px var(--bd);
  }
  .player.playing { box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--pr) 45%, var(--bd)); }
  .which { display: flex; gap: 4px; padding: 3px; border-radius: 10px; background: var(--s1); }
  .which button { flex: 1; height: 28px; font-size: 12px; gap: 6px; background: transparent; color: var(--mu); }
  .which button.on { background: var(--s3); color: var(--tx); }

  .top { display: flex; align-items: center; gap: 12px; min-width: 0; }
  .art {
    position: relative; width: 52px; height: 52px; flex: none; border-radius: 10px; overflow: hidden;
    display: grid; place-items: center; color: #fff;
    background: linear-gradient(135deg, #9b7bff, #5b3fe0);
  }
  .art img { width: 100%; height: 100%; object-fit: cover; }
  .eq { position: absolute; left: 6px; bottom: 6px; display: flex; gap: 2px; align-items: flex-end; height: 12px; }
  .eq i { width: 3px; background: #fff; border-radius: 1px; animation: eq 0.9s ease-in-out infinite; box-shadow: 0 0 4px rgba(0,0,0,.5); }
  .eq i:nth-child(2) { animation-delay: -0.3s; }
  .eq i:nth-child(3) { animation-delay: -0.6s; }
  @keyframes eq { 0%, 100% { height: 3px; } 50% { height: 12px; } }
  .meta { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .kind { font-size: 11px; font-weight: 700; letter-spacing: 0.04em; text-transform: uppercase; color: var(--pr-l); }
  .end { color: var(--warn); }
  .meta strong { font-size: 14px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

  .progress { display: flex; align-items: center; gap: 10px; }
  .t { font-size: 11px; font-weight: 600; color: var(--mu); font-variant-numeric: tabular-nums; min-width: 38px; }
  .t:last-child { text-align: right; }

  .ctrls { display: flex; align-items: center; gap: 6px; }
  .spacer { flex: 1; }
  .sq { width: 34px; height: 34px; padding: 0; flex: none; color: var(--mu); }
  .sq:hover { color: var(--tx); }
  .sq.on { color: var(--pr-l); background: color-mix(in srgb, var(--pr) 18%, transparent); }
  .main {
    width: 44px; height: 44px; padding: 0; border-radius: 50%; flex: none;
    background: var(--pr); color: #fff; box-shadow: 0 4px 14px color-mix(in srgb, var(--pr) 45%, transparent);
  }
  .main:hover { filter: brightness(1.1); }

  /* Barras com o trecho já tocado preenchido. */
  .range {
    -webkit-appearance: none; appearance: none; height: 6px; padding: 0; border: 0; border-radius: 999px; cursor: pointer;
    background: linear-gradient(to right, var(--pr) var(--p, 0%), var(--mu) var(--p, 0%), var(--mu) var(--b, var(--p, 0%)), var(--s3) var(--b, var(--p, 0%)));
  }
  .loading { display: inline-block; width: 10px; height: 10px; border-radius: 50%; border: 2px solid var(--bd); border-top-color: var(--pr-l); animation: turn 0.8s linear infinite; }
  @keyframes turn { to { transform: rotate(1turn); } }
  .range::-webkit-slider-thumb {
    -webkit-appearance: none; appearance: none; width: 14px; height: 14px; border-radius: 50%;
    background: #fff; box-shadow: 0 1px 4px rgba(0, 0, 0, 0.45); transition: transform 0.1s;
  }
  .range:hover::-webkit-slider-thumb { transform: scale(1.2); }
  .range::-moz-range-thumb { width: 14px; height: 14px; border: 0; border-radius: 50%; background: #fff; }
  .seek { flex: 1; min-width: 0; }
  .vol { width: 96px; height: 4px; }
</style>
