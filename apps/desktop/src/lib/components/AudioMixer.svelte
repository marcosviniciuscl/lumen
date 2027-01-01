<script lang="ts">
  // Mixer de áudio (como o do OBS): o vídeo e a música do Lumen e cada página
  // do navegador ligada, com volume e mudo. A página só toca quando está no ar
  // (numa cena no ar ou no telão); fora do ar fica muda sozinha.
  import { api, type BrowserInfo } from "../api";
  import { live } from "../live.svelte";
  import { browsers } from "../browsers.svelte";
  import { shortUrl } from "../sources";
  import { levels } from "../levels.svelte";
  import Icon from "./Icon.svelte";
  import Meter from "./Meter.svelte";

  let { onopen }: { onopen?: (id: string) => void } = $props();

  const s = $derived(live.state);
  const pages = $derived((browsers.list?.sources ?? []).filter((b) => b.on));

  $effect(() => levels.watch());

  // Enquanto arrasta, o valor fica aqui (e vai ao Lumen a cada 120 ms).
  let dragging = $state<Record<string, number>>({});
  const timers: Record<string, ReturnType<typeof setTimeout>> = {};
  function slide(key: string, v: number, send: (v: number) => void, done = false) {
    dragging[key] = v;
    clearTimeout(timers[key]);
    if (done) {
      send(v);
      delete dragging[key];
    } else timers[key] = setTimeout(() => send(v), 120);
  }

  const shown = (c: { key: string; muted: boolean; volume: number }) => dragging[c.key] ?? (c.muted ? 0 : c.volume);
  const err = (e: unknown) => live.showError(String(e));
  const media = (audio: boolean, v: number) => {
    live.send({ type: "media_volume", volume: v, audio });
    const p = audio ? s?.audio_playback : s?.playback;
    if (p?.muted && v > 0) live.send({ type: "media_mute", muted: false, audio });
  };
  const page = (b: BrowserInfo, v: number) => api.browserAudio(b.id, { volume: v, muted: v > 0 ? false : undefined }).catch(err);

  type Ch = { key: string; icon: string; name: string; status: string; on: boolean; playing: boolean; volume: number; muted: boolean;
    setVolume: (v: number) => void; mute: () => void; page?: BrowserInfo };
  const channels = $derived.by<Ch[]>(() => {
    if (!s) return [];
    const video = s.live_media?.kind === "video" ? s.live_media : null;
    const list: Ch[] = [
      {
        key: "video", icon: "video", name: "Vídeo do Lumen",
        status: video ? (video.name ?? video.file) : "nenhum vídeo no ar",
        on: !!video, playing: !!video && s.playback.playing && !s.playback.muted,
        volume: s.playback.volume, muted: s.playback.muted,
        setVolume: (v) => media(false, v), mute: () => live.send({ type: "media_mute", muted: !s.playback.muted, audio: false }),
      },
      {
        key: "audio", icon: "music", name: "Música",
        status: s.live_audio ? (s.live_audio.name ?? s.live_audio.file) : "nenhuma música tocando",
        on: !!s.live_audio, playing: !!s.live_audio && s.audio_playback.playing && !s.audio_playback.muted,
        volume: s.audio_playback.volume, muted: s.audio_playback.muted,
        setVolume: (v) => media(true, v), mute: () => live.send({ type: "media_mute", muted: !s.audio_playback.muted, audio: true }),
      },
    ];
    for (const b of pages) {
      list.push({
        key: `web:${b.id}`, icon: "globe", name: b.name,
        status: b.air ? `no ar · ${shortUrl(b.state?.url || b.url)}` : "fora do ar: sem som (entra quando a página for ao ar)",
        on: b.air, playing: b.air && !b.muted && !!b.state?.audible,
        volume: b.volume, muted: b.muted,
        setVolume: (v) => page(b, v), mute: () => api.browserAudio(b.id, { muted: !b.muted }).catch(err),
        page: b,
      });
    }
    return list;
  });
</script>

<div class="mixer">
  {#each channels as c (c.key)}
    <div class={["ch", { off: !c.on }]}>
      <span class={["mx-ic", { playing: c.playing }]} title={c.playing ? "Tocando som agora" : ""}><Icon name={c.icon} size={16} /></span>
      <div class="mx-nm">
        <b>{c.name}</b>
        <span class={["small", c.page ? (c.on ? "air" : "muted") : "muted"]}>{c.status}</span>
      </div>
      <button class={["icon ghost mx-mute", { on: c.muted }]} title={c.muted ? "Ligar o som" : "Sem som"} aria-label={c.muted ? "Ligar o som" : "Sem som"} onclick={c.mute}>
        <Icon name={c.muted || c.volume === 0 ? "volumeOff" : "volume"} size={16} />
      </button>
      <div class="mx-vol">
      <Meter level={c.key === "video" ? levels.video : c.key === "audio" ? levels.music : c.playing ? levels.browser : 0} label={`Medidor: ${c.name}`} />
      <input class="range" type="range" min="0" max="100" value={shown(c)} style:--p={`${shown(c)}%`} aria-label={`Volume: ${c.name}`}
        oninput={(e) => slide(c.key, +e.currentTarget.value, c.setVolume)}
        onchange={(e) => slide(c.key, +e.currentTarget.value, c.setVolume, true)} />
      </div>
      <span class="pct">{c.muted ? "mudo" : `${shown(c)}%`}</span>
      {#if c.page && onopen}
        <button class="sm ghost" onclick={() => onopen(c.page!.id)}><Icon name="globe" size={13} /> Mexer</button>
      {/if}
    </div>
  {/each}
</div>

<style>
  .mixer { display: flex; flex-direction: column; gap: 6px; padding: 8px; border-radius: 12px; background: var(--s1); }
  .ch { display: grid; grid-template-columns: 34px minmax(160px, 300px) 36px minmax(120px, 1fr) 54px auto; align-items: center; gap: 12px;
    padding: 6px 10px; border-radius: 10px; }
  .ch:hover { background: var(--s2); }
  .ch.off .mx-ic { opacity: 0.5; }
  .mx-ic { width: 32px; height: 32px; display: grid; place-items: center; border-radius: 8px; background: var(--s2); color: var(--mu); }
  .mx-ic.playing { color: var(--ok); box-shadow: 0 0 0 2px color-mix(in srgb, var(--ok) 55%, transparent); animation: mx-pulse 1.4s ease-in-out infinite; }
  @keyframes mx-pulse { 50% { box-shadow: 0 0 0 4px color-mix(in srgb, var(--ok) 20%, transparent); } }
  .mx-nm { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .mx-nm b { font-size: 13px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .mx-nm span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .small { font-size: 12px; }
  .air { color: var(--ok); }
  .mx-mute { width: 36px; height: 32px; padding: 0; display: grid; place-items: center; }
  .mx-mute.on { color: var(--live); }
  .mx-vol { display: flex; flex-direction: column; gap: 8px; min-width: 0; }
  .pct { font-size: 12px; color: var(--mu); text-align: right; font-variant-numeric: tabular-nums; }
  .range {
    -webkit-appearance: none; appearance: none; width: 100%; height: 6px; padding: 0; border: 0; border-radius: 999px; cursor: pointer;
    background: linear-gradient(to right, var(--pr) var(--p, 0%), var(--s3) var(--p, 0%));
  }
  .range::-webkit-slider-thumb {
    -webkit-appearance: none; appearance: none; width: 14px; height: 14px; border-radius: 50%;
    background: #fff; box-shadow: 0 1px 4px rgba(0, 0, 0, 0.45);
  }
  .range::-moz-range-thumb { width: 14px; height: 14px; border: 0; border-radius: 50%; background: #fff; }
  .sm { height: 32px; padding: 0 12px; font-size: 12px; display: inline-flex; align-items: center; gap: 6px; }
</style>
