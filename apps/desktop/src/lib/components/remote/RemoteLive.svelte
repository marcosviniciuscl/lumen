<script lang="ts">
  // Ao vivo no celular: o que está no telão, Anterior/Próximo e os controles do vídeo e da música.
  import { api, inNet, type LiveState, type OutputConfig, type OutputMode } from "../../api";
  import { now as clockNow } from "../../clock";
  import { live } from "../../live.svelte";
  import { fmtTime, playbackPosition } from "../../media";
  import { net } from "../../net";
  import { sceneOutput } from "../../onair";
  import { stopTop } from "../../stop";
  import SceneRender from "../SceneRender.svelte";
  import SlideView from "../SlideView.svelte";
  import StopStrip from "./StopStrip.svelte";

  let { s, buttons = "all" }: { s: LiveState; buttons?: "all" | "slides" | "none" } = $props();

  let outputs = $state<OutputConfig[]>([]);
  api.getOutputs().then((l) => (outputs = l)).catch(() => {});
  if (inNet) net.on("outputs", (l) => (outputs = l));
  // Daqui não dá para saber que telões estão abertos: vale o que segue as cenas.
  const scene = $derived(sceneOutput(s, outputs, outputs.map((o) => o.id)));

  const MODES: { mode: OutputMode; label: string }[] = [
    { mode: "clear", label: "Ocultar" }, { mode: "background", label: "Fundo" }, { mode: "black", label: "Preto" },
  ];

  // O vídeo no ar; sem ele, a música.
  const audio = $derived(s.live_media?.kind !== "video" && !!s.live_audio);
  const media = $derived(s.live_media?.kind === "video" ? s.live_media : s.live_audio);
  const p = $derived(audio ? s.audio_playback : s.playback);
  let now = $state(clockNow());
  $effect(() => {
    if (!p.playing) return;
    const t = setInterval(() => (now = clockNow()), 500);
    return () => clearInterval(t);
  });
  const dur = $derived(media?.duration_ms ?? 0);
  const pos = $derived.by(() => {
    const raw = playbackPosition(p, p.playing ? now : clockNow());
    return dur ? (media?.looped ? raw % dur : Math.min(raw, dur)) : raw;
  });
  const jump = (ms: number) => live.send({ type: "media_seek", ms: Math.round(Math.max(0, dur ? Math.min(pos + ms, dur) : pos + ms)), audio });
  // O volume vai enquanto o dedo anda, no máximo 10 vezes por segundo.
  let vol = $state<number | null>(null);
  let sent = 0;
  function volume(v: number, last: boolean) {
    vol = last ? null : v;
    if (!last && Date.now() - sent < 100) return;
    sent = Date.now();
    live.send({ type: "media_volume", volume: v, audio });
    if (p.muted && v > 0) live.send({ type: "media_mute", muted: false, audio });
  }
</script>

{#if buttons === "all"}<StopStrip stop={stopTop(s)} />{/if}
<div class="scr">
  {#if scene && s.mode === "normal"}
    <SceneRender scene={scene.scene} cfg={scene.cfg} cameras />
  {:else}
    <SlideView interactive={s.interactive} stack={s.stack} slide={s.live_slide} wallpaper={s.wallpaper} mode={s.mode} animate={false}
      logoText={live.general?.church_name} media={s.live_media} camera={s.live_camera} playback={s.playback} />
  {/if}
</div>
{#if buttons !== "none"}
  <div class="rr big">
    <button class="rb" onclick={() => live.send({ type: "prev" })}>‹ Anterior</button>
    <button class="rb pri" onclick={() => live.send({ type: "next" })}>Próximo ›</button>
  </div>
{/if}
{#if buttons === "all"}
  <div class="rr">
    {#each MODES as m}
      <button class={["rb", { pri: s.mode === m.mode }]} aria-pressed={s.mode === m.mode}
        onclick={() => live.send({ type: "toggle_mode", mode: m.mode })}>{m.label}</button>
    {/each}
  </div>
  {#if media}
    <div class="ply">
      <p class="sub"><span>{media.name}</span><b>{fmtTime(pos)}{dur ? ` / ${fmtTime(dur)}` : ""}</b></p>
      <div class="rr">
        <button class="rb" onclick={() => jump(-10000)}>−10 s</button>
        <button class="rb pri" onclick={() => live.send({ type: p.playing ? "media_pause" : "media_play", audio })}>{p.playing ? "Pausar" : "Tocar"}</button>
        <button class="rb" onclick={() => jump(10000)}>+10 s</button>
      </div>
      <label>Volume<input type="range" min="0" max="100" value={vol ?? (p.muted ? 0 : p.volume)}
        oninput={(e) => volume(+e.currentTarget.value, false)} onchange={(e) => volume(+e.currentTarget.value, true)} /></label>
    </div>
  {/if}
{/if}

<style>
  .scr { position: relative; width: 100%; aspect-ratio: 16 / 9; border-radius: 12px; overflow: hidden; background: #000; }
  .rr.big .rb { height: 104px; font-size: 20px; }
  .ply { border: 1px solid var(--bd); border-radius: 14px; background: var(--s1); padding: 12px; display: grid; gap: 12px; }
  .ply .sub { display: flex; gap: 10px; }
  .sub span { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  label { display: flex; align-items: center; gap: 12px; color: var(--mu); font-size: 14px; }
  input { flex: 1; min-width: 0; height: 32px; accent-color: var(--pr); }
</style>
