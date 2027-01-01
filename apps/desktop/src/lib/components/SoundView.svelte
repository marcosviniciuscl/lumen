<script lang="ts">
  // Tela de Som: as saídas (aparelho, volume e medidor), o mixer (para onde vai cada som) e o que
  // cada cena faz com a música. Sem prancha no Penpot: segue o desenho aprovado em 01/01/2027.
  import { onMount } from "svelte";
  import { api, inTauri } from "../api";
  import { live } from "../live.svelte";
  import { levels } from "../levels.svelte";
  import { screens } from "../screens.svelte";
  import { sound } from "../sound.svelte";
  import { busOf, type SceneDef, type SceneSound } from "../scenes";
  import { after, CHURCH, outProblem, programOf, soundOuts, TECH, withOut, withoutOut, withProgram, withRoute, type ChannelId, type SoundOut } from "../mixer";
  import type { GeneralSettings } from "../api";
  import Icon from "./Icon.svelte";
  import Meter from "./Meter.svelte";
  import Select from "./Select.svelte";

  const g = $derived(live.general);
  const s = $derived(live.state);
  const outs = $derived(g ? soundOuts(g) : []);

  onMount(() => {
    sound.init();
    void sound.refresh();
    const t = setInterval(() => void sound.refresh(), 5000);
    return () => clearInterval(t);
  });
  $effect(() => levels.watch());
  $effect(() => levels.watchComputer());

  const save = (p: Partial<GeneralSettings>) => void live.patchGeneral(p);

  // Enquanto arrasta, o valor fica aqui (e vai ao Lumen a cada 150 ms).
  let dragging = $state<Record<string, number>>({});
  const timers: Record<string, ReturnType<typeof setTimeout>> = {};
  function slide(key: string, v: number, send: (v: number) => void, done: boolean) {
    dragging[key] = v;
    clearTimeout(timers[key]);
    if (done) {
      send(v);
      delete dragging[key];
    } else timers[key] = setTimeout(() => send(v), 150);
  }

  type Row = { id: string; icon: string; name: string; note: string; volume: number; muted: boolean; level: number;
    /** Por onde sai. `route` liga ou desliga uma saída; sem ela, as saídas são fixas. */
    routes: string[]; route?: (out: string) => void;
    set: (v: number) => void; mute: () => void; forget?: () => void };
  const rows = $derived.by<Row[]>(() => {
    if (!g || !s) return [];
    const snd = g.sound;
    const media = (audio: boolean) => ({
      set: (v: number) => void live.send({ type: "media_volume", volume: v, audio }),
      mute: () => void live.send({ type: "media_mute", muted: !(audio ? s.audio_playback : s.playback).muted, audio }),
    });
    const to = (c: ChannelId) => ({ routes: snd.routes[c], route: (o: string) => save(withRoute(g, c, o)) });
    const video = s.live_media?.kind === "video" ? s.live_media : null;
    return [
      { id: "video", icon: "video", name: "Vídeo", note: video ? (video.name ?? video.file) : "nenhum no ar",
        volume: s.playback.volume, muted: s.playback.muted, level: levels.video, ...media(false), ...to("video") },
      { id: "music", icon: "music", name: "Música", note: s.live_audio ? (s.live_audio.name ?? s.live_audio.file) : "nenhuma tocando",
        volume: s.audio_playback.volume, muted: s.audio_playback.muted, level: levels.music, ...media(true), ...to("music") },
      { id: "quiz", icon: "clock", name: "Quiz", note: "tique-taque, plim e fanfarra",
        volume: g.quiz_volume, muted: !g.quiz_sound, level: levels.quiz, ...to("quiz"),
        set: (v) => save({ quiz_volume: v }), mute: () => save({ quiz_sound: !g.quiz_sound }) },
      { id: "browser", icon: "globe", name: "Navegador", note: "páginas no ar",
        volume: snd.browser_volume, muted: snd.browser_muted, level: levels.browser, ...to("browser"),
        set: (v) => save({ sound: { ...snd, browser_volume: v } }), mute: () => save({ sound: { ...snd, browser_muted: !snd.browser_muted } }) },
      { id: "preview", icon: "eye", name: "Visualizar", note: "só o técnico ouve",
        volume: snd.preview_volume, muted: snd.preview_muted, level: levels.preview, routes: [TECH],
        set: (v) => save({ sound: { ...snd, preview_volume: v } }), mute: () => save({ sound: { ...snd, preview_muted: !snd.preview_muted } }) },
    ];
  });

  // Os programas do computador: os abertos agora e os que já foram ajustados.
  const pc = $derived(levels.computer);
  const programs = $derived.by<Row[]>(() => {
    if (!g || !g.sound.computer) return [];
    const open = pc.programs.map((p) => p.name);
    const rest = g.sound.programs.map((p) => p.name).filter((n) => !open.includes(n));
    return [...open, ...rest].map((name) => {
      const p = programOf(g, name);
      const now = pc.programs.find((x) => x.name === name);
      return {
        id: `pc:${name}`, icon: "monitor", name, note: now ? "aberto no som" : "não está tocando", volume: p.volume, muted: p.muted, level: now?.level ?? 0,
        routes: p.routes,
        route: (o) => save(withProgram(g, { ...p, routes: p.routes.includes(o) ? p.routes.filter((x) => x !== o) : [...p.routes, o] })),
        set: (v) => save(withProgram(g, { ...p, volume: v })),
        mute: () => save(withProgram(g, { ...p, muted: !p.muted })),
        forget: now ? undefined : () => save({ sound: { ...g.sound, programs: g.sound.programs.filter((x) => x.name !== name) } }),
      };
    });
  });
  const techOff = $derived(outs.length > 1 && !!outProblem(outs[1], outs, sound.devices));

  const goes = (r: Row, o: SoundOut) => r.routes.includes(o.id);
  const nowhere = (r: Row) => !!r.route && !outs.some((o) => goes(r, o));
  function outLevel(o: SoundOut) {
    if (outProblem(o, outs, sound.devices)) return 0;
    return after(Math.max(0, ...[...rows, ...programs].filter((r) => goes(r, o)).map((r) => r.level)), o.volume);
  }

  function options(o: SoundOut) {
    const gone = o.device && !sound.devices.some((d) => d.name === o.device);
    return [
      { value: "", label: o.id === CHURCH ? "Padrão do sistema" : "Nenhum (não toca)" },
      ...sound.devices.map((d) => ({ value: d.name, label: d.description || d.name })),
      ...(gone ? [{ value: o.device!, label: "Aparelho desligado" }] : []),
    ];
  }
  function add() {
    if (!g) return;
    const n = outs.length - 1;
    const name = outs.some((o) => o.name === "Lado de fora") ? `Saída ${n + 1}` : "Lado de fora";
    save(withOut(g, { id: crypto.randomUUID(), name, device: null, volume: 100 }));
  }
  function rename(o: SoundOut, el: HTMLInputElement) {
    const name = el.value.trim();
    if (!g || !name) el.value = o.name;
    else if (name !== o.name) save(withOut(g, { ...o, name }));
  }
  let testing = $state<string | null>(null);
  async function test(o: SoundOut) {
    testing = o.id;
    try {
      await api.soundTest(o.id);
      await new Promise((r) => setTimeout(r, 1200));
    } catch (e) {
      live.showError(String(e));
    }
    testing = null;
  }

  const SCENE: { value: SceneSound; label: string }[] = [
    { value: "keep", label: "Não mexer no som" },
    { value: "duck", label: "Abaixar a música" },
    { value: "mute", label: "Música no mudo" },
  ];
  const program = $derived(s && screens.list.some((o) => o.id === "main" && o.scenes) ? busOf(s, "main").program : null);
  const setScene = (sc: SceneDef, v: SceneSound) => void live.send({ type: "save_scene", scene: { ...$state.snapshot(sc), sound: v } });
  const sceneLevel = $derived(Math.max(levels.video, levels.music, levels.browser));
</script>

{#snippet range(key: string, value: number, label: string, send: (v: number) => void)}
  <input class="snd-range" type="range" min="0" max="100" value={dragging[key] ?? value} style:--p={`${dragging[key] ?? value}%`} aria-label={label}
    oninput={(e) => slide(key, +e.currentTarget.value, send, false)}
    onchange={(e) => slide(key, +e.currentTarget.value, send, true)} />
{/snippet}

{#snippet channel(r: Row)}
        <div class="snd-row">
          <span class="snd-ch"><Icon name={r.icon} size={18} /><span><b>{r.name}</b><small title={r.note} class={{ "snd-none": nowhere(r) }}>{nowhere(r) ? "sem saída: não toca" : r.note}</small></span></span>
          <div class="snd-vol">
            <Meter level={r.level} label={`Medidor: ${r.name}`} />
            {@render range(r.id, r.volume, `Volume: ${r.name}`, r.set)}
          </div>
          <span class="snd-pct">{r.muted ? "mudo" : `${dragging[r.id] ?? r.volume}%`}</span>
          <button class={["icon snd-mute", { on: r.muted }]} aria-pressed={r.muted} title={r.muted ? "Ligar o som" : "Sem som"} aria-label={`Mudo: ${r.name}`} onclick={r.mute}>
            <Icon name={r.muted ? "volumeOff" : "volume"} size={16} /></button>
          <div class="snd-to" role="group" aria-label={`Saídas: ${r.name}`}>
            {#each outs as o (o.id)}
              <button class={["snd-sm", { on: goes(r, o) }]} aria-pressed={goes(r, o)} disabled={!r.route}
                title={!r.route ? "O Visualizar só toca na saída do técnico" : goes(r, o) ? `Sai em ${o.name}` : `Não sai em ${o.name}`}
                onclick={() => r.route?.(o.id)}>{o.name}</button>
            {/each}
            {#if r.forget}
              <button class="icon ghost snd-ic" title="Esquecer este programa" aria-label={`Esquecer ${r.name}`} onclick={r.forget}><Icon name="trash" size={15} /></button>
            {/if}
          </div>
        </div>
{/snippet}

<div class="snd scroll">
  <div class="snd-head">
    <h1>Som</h1>
    <span class="muted">Por onde sai cada som e em que volume.</span>
  </div>
  {#if inTauri && sound.checked && !sound.available}
    <p class="snd-warn"><Icon name="volumeOff" size={16} /> Falta a libmpv (vem junto do programa instalado): o som sai só pelo padrão do sistema.</p>
  {/if}

  {#if g && s}
    <div class="snd-sec">
      <span class="label">Saídas</span>
      <button class="snd-sm" onclick={add}><Icon name="plus" size={14} /> Saída</button>
    </div>
    <div class="snd-outs">
      {#each outs as o (o.id)}
        <div class="snd-out">
          <div class="snd-top">
            <input class="snd-name" value={o.name} maxlength="30" aria-label="Nome da saída" spellcheck="false"
              onchange={(e) => rename(o, e.currentTarget)} onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()} />
            <button class="icon ghost snd-ic" title="Testar o som desta saída" aria-label={`Testar ${o.name}`} disabled={testing !== null || !sound.available} onclick={() => test(o)}>
              <Icon name="volume" size={15} /></button>
            {#if o.id !== CHURCH && o.id !== TECH}
              <button class="icon ghost snd-ic" title="Remover esta saída" aria-label={`Remover ${o.name}`} onclick={() => save(withoutOut(g, o.id))}>
                <Icon name="trash" size={15} /></button>
            {/if}
            <b>{dragging[`out:${o.id}`] ?? o.volume}%</b>
          </div>
          <Meter level={outLevel(o)} label={`Medidor: ${o.name}`} />
          {@render range(`out:${o.id}`, o.volume, `Volume: ${o.name}`, (v) => save(withOut(g, { ...o, volume: v })))}
          <Select label={`Aparelho: ${o.name}`} value={o.device ?? ""} options={options(o)} disabled={!sound.available}
            onchange={(v) => save(withOut(g, { ...o, device: v || null }))} />
          {#if outProblem(o, outs, sound.devices)}<span class="snd-prob">{outProblem(o, outs, sound.devices)}</span>{/if}
        </div>
      {/each}
    </div>

    <div class="snd-sec"><span class="label">Canais</span></div>
    <div class="snd-rows">
      {#each rows as r (r.id)}
        {@render channel(r)}
      {/each}
    </div>

    {#if pc.supported || g.sound.computer}
      <div class="snd-sec"><span class="label">Som do computador</span></div>
      <label class="snd-pc">
        <span><b>Passar o som do computador pelo Lumen</b>
          <small>Cada programa (Chrome, VLC…) vira um canal aqui. Um programa novo começa só no Técnico, para nada sair na igreja sem querer. Ao desligar ou fechar o Lumen, o som volta ao normal.</small></span>
        <input type="checkbox" class="switch" checked={g.sound.computer} onchange={(e) => save({ sound: { ...g.sound, computer: e.currentTarget.checked } })} />
      </label>
      {#if g.sound.computer}
        {#if techOff}
          <p class="snd-warn"><Icon name="volumeOff" size={16} /> O Técnico não está tocando agora: um programa novo fica sem som até você marcar uma saída para ele.</p>
        {/if}
        <div class="snd-rows">
          {#each programs as r (r.id)}
            {@render channel(r)}
          {:else}
            <p class="muted snd-empty">{pc.on ? "Nenhum programa com som aberto. Eles aparecem aqui quando começam a tocar." : "Preparando…"}</p>
          {/each}
        </div>
        <p class="muted snd-note">Com isso ligado, as teclas de volume do computador não mudam o som: use os volumes desta tela.</p>
      {/if}
    {/if}

    {#if s.scene_set.on}
      <div class="snd-sec"><span class="label">Som nas cenas</span><span class="muted snd-note">O que acontece com a música enquanto a cena está no telão principal.</span></div>
      <div class="snd-scenes">
        {#each s.scene_set.scenes as sc (sc.id)}
          <div class="snd-scene">
            <span class="snd-sn">{sc.name}{#if program === sc.id}<i>No ar</i>{/if}</span>
            <Select label={`Som da cena ${sc.name}`} value={sc.sound ?? "keep"} options={SCENE} onchange={(v) => setScene(sc, v)} />
            <Meter level={program === sc.id ? sceneLevel : 0} label={`Medidor: ${sc.name}`} />
          </div>
        {/each}
      </div>
    {/if}
  {/if}
</div>

<style>
  .snd { height: 100%; overflow-y: auto; padding: 20px 24px 90px; display: flex; flex-direction: column; gap: 10px; }
  .snd-head { display: flex; align-items: baseline; gap: 14px; flex-wrap: wrap; }
  .snd-head h1 { margin: 0; font-size: 22px; }
  .snd-warn { display: flex; align-items: center; gap: 8px; margin: 0; padding: 10px 14px; border-radius: 10px; background: var(--s1); color: var(--warn); font-size: 13px; }
  .snd-sec { display: flex; align-items: center; gap: 12px; margin-top: 10px; min-height: 32px; }
  .snd-sec .snd-sm { margin-left: auto; }
  .snd-note { font-size: 12px; }
  .snd-sm { height: 32px; padding: 0 12px; font-size: 12px; display: inline-flex; align-items: center; gap: 6px; }
  .snd-outs { display: grid; grid-template-columns: repeat(auto-fill, minmax(230px, 1fr)); gap: 12px; }
  .snd-out { display: flex; flex-direction: column; gap: 10px; min-width: 0; padding: 14px; border-radius: 12px; background: var(--s1); }
  .snd-top { display: flex; align-items: center; gap: 4px; }
  .snd-top b { min-width: 42px; text-align: right; font-size: 12px; color: var(--mu); font-variant-numeric: tabular-nums; }
  .snd-name { flex: 1; min-width: 0; height: 30px; padding: 0 8px; margin-left: -8px; border: 1px solid transparent; border-radius: 8px; background: transparent; font-size: 14px; font-weight: 700; }
  .snd-name:hover, .snd-name:focus { background: var(--s2); }
  .snd-ic { width: 30px; height: 30px; padding: 0; display: grid; place-items: center; }
  .snd-prob { font-size: 12px; color: var(--warn); }
  .snd-rows { display: flex; flex-direction: column; gap: 8px; }
  .snd-row { display: grid; grid-template-columns: minmax(130px, 200px) minmax(120px, 1fr) 42px 36px minmax(0, auto); align-items: center; gap: 14px;
    padding: 12px 14px; border-radius: 12px; background: var(--s1); }
  .snd-ch { display: flex; align-items: center; gap: 10px; min-width: 0; }
  .snd-ch > span { display: flex; flex-direction: column; min-width: 0; }
  .snd-ch b { font-size: 14px; }
  .snd-ch small { font-size: 12px; color: var(--mu); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .snd-ch small.snd-none { color: var(--warn); }
  .snd-vol { display: flex; flex-direction: column; gap: 10px; min-width: 0; }
  .snd-pct { font-size: 12px; color: var(--mu); text-align: right; font-variant-numeric: tabular-nums; }
  .snd-mute { width: 36px; height: 32px; padding: 0; display: grid; place-items: center; }
  .snd-mute.on { background: var(--live); color: #fff; }
  .snd-to { display: flex; flex-wrap: wrap; gap: 6px; max-width: 420px; }
  .snd-to .snd-sm.on { background: var(--pr); color: #fff; }
  .snd-to .snd-sm:disabled:not(.on) { opacity: 0.35; }
  .snd-to .snd-sm.on:disabled { opacity: 1; }
  .snd-pc { display: flex; align-items: center; justify-content: space-between; gap: 20px; padding: 12px 14px; border-radius: 12px; background: var(--s1); cursor: pointer; }
  .snd-pc b { font-size: 14px; }
  .snd-pc small { display: block; margin-top: 2px; max-width: 720px; font-size: 12px; line-height: 1.5; color: var(--mu); }
  .snd-empty { margin: 4px 0; font-size: 13px; }
  p.snd-note { margin: 0; }
  .snd-scenes { border-radius: 12px; background: var(--s1); padding: 4px 14px; }
  .snd-scene { display: grid; grid-template-columns: minmax(130px, 200px) minmax(160px, 260px) minmax(80px, 1fr); align-items: center; gap: 14px; padding: 8px 0; }
  .snd-scene + .snd-scene { border-top: 1px solid var(--s3); }
  .snd-sn { font-size: 13px; font-weight: 600; }
  .snd-sn i { margin-left: 8px; font-style: normal; font-size: 11px; color: var(--live); }
  .snd-range {
    -webkit-appearance: none; appearance: none; width: 100%; height: 6px; padding: 0; border: 0; border-radius: 999px; cursor: pointer;
    background: linear-gradient(to right, var(--pr) var(--p, 0%), var(--s3) var(--p, 0%));
  }
  .snd-range::-webkit-slider-thumb {
    -webkit-appearance: none; appearance: none; width: 14px; height: 14px; border-radius: 50%;
    background: #fff; box-shadow: 0 1px 4px rgba(0, 0, 0, 0.45);
  }
  @media (max-width: 1150px) {
    .snd-row { grid-template-columns: minmax(130px, 180px) minmax(120px, 1fr) 42px 36px; }
    .snd-to { grid-column: 1 / -1; max-width: none; }
  }
</style>
