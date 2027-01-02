<script lang="ts">
  // Tela de Som, como uma mesa: um canal por som (volume em pé, medidor e por onde ele sai), as saídas
  // à direita e o que cada cena faz com a música. Sem prancha no Penpot: segue o desenho aprovado em
  // 01/01/2027.
  import { onMount } from "svelte";
  import { api, inTauri } from "../api";
  import { live } from "../live.svelte";
  import { levels } from "../levels.svelte";
  import { screens } from "../screens.svelte";
  import { sound } from "../sound.svelte";
  import { busOf, type SceneDef, type SceneSound } from "../scenes";
  import { after, CHURCH, markedNow, outColor, outProblem, programOf, soundOuts, TECH, withOut, withoutOut, withProgram, withRoute, type ChannelId, type SoundOut } from "../mixer";
  import type { GeneralSettings } from "../api";
  import Fader from "./Fader.svelte";
  import Icon from "./Icon.svelte";
  import PeakMeter from "./PeakMeter.svelte";
  import Select from "./Select.svelte";
  import Seg from "./settings/Seg.svelte";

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
    /** Marcado na cena no ar: a igreja entra sozinha. */
    picked?: boolean;
    /** A cena no ar não o marcou: agora só o técnico ouve. */
    held?: boolean;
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
    const marked = markedNow(s);
    const list: Row[] = [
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
      { id: "preview", icon: "eye", name: "Visualizar", note: outs[1] && outProblem(outs[1], outs, sound.devices) ? "escolha o aparelho do Técnico" : "só o técnico ouve",
        volume: snd.preview_volume, muted: snd.preview_muted, level: levels.preview, routes: [TECH],
        set: (v) => save({ sound: { ...snd, preview_volume: v } }), mute: () => save({ sound: { ...snd, preview_muted: !snd.preview_muted } }) },
    ];
    // A cena no ar marcou outros sons: vídeo, música e quiz ficam só no técnico.
    const out = (id: string) => !!marked && ["video", "music", "quiz"].includes(id) && !marked.includes(id);
    return list.map((r) => (out(r.id) ? { ...r, held: true, note: "fora pela cena" } : r));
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
      const links = pc.follows.filter((f) => f.program === name);
      const marked = live.state && markedNow(live.state);
      const picked = !!marked?.includes(`pc:${name}`);
      const out = !!marked && !picked;
      return {
        id: `pc:${name}`, icon: "monitor", name, picked, held: out,
        note: out ? "fora pela cena" : picked ? "marcado na cena" : links.length ? "janela capturada" : now ? "aberto" : "fechado", volume: p.volume, muted: p.muted, level: now?.level ?? 0,
        routes: picked && !p.routes.includes(CHURCH) ? [...p.routes, CHURCH] : p.routes,
        route: (o) => save(withProgram(g, { ...p, routes: p.routes.includes(o) ? p.routes.filter((x) => x !== o) : [...p.routes, o] })),
        set: (v) => save(withProgram(g, { ...p, volume: v })),
        mute: () => save(withProgram(g, { ...p, muted: !p.muted })),
        forget: now ? undefined : () => save({ sound: { ...g.sound, programs: g.sound.programs.filter((x) => x.name !== name) } }),
      };
    });
  });

  const goes = (r: Row, o: SoundOut) => r.routes.includes(o.id);
  // Marcado na cena no ar, a igreja entra sozinha.
  const implied = (r: Row, o: SoundOut) => !!r.picked && !!g && o.id === CHURCH && !programOf(g, r.name).routes.includes(CHURCH);
  // Não sai em lugar nenhum: nada marcado, ou só saídas que não tocam agora.
  const nowhere = (r: Row) => !!r.route && !outs.some((o) => goes(r, o) && !outProblem(o, outs, sound.devices));
  const at = (key: string, v: number) => dragging[key] ?? v;
  function outLevel(o: SoundOut) {
    if (outProblem(o, outs, sound.devices)) return 0;
    return after(Math.max(0, ...[...rows, ...programs].filter((r) => goes(r, o) && !(r.held && o.id !== TECH)).map((r) => r.level)), o.volume);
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

  const LIMITS = [{ value: 0, label: "Não" }, { value: 3, label: "Leve" }, { value: 6, label: "Médio" }, { value: 12, label: "Forte" }];
  const nearLimit = (db: number) => (db <= 0 ? 0 : db <= 4 ? 3 : db <= 8 ? 6 : 12);

  const SCENE: { value: SceneSound; label: string }[] = [
    { value: "keep", label: "Normal" },
    { value: "duck", label: "Abaixar" },
    { value: "mute", label: "Mudo" },
  ];
  const program = $derived(s && screens.list.some((o) => o.id === "main" && o.scenes) ? busOf(s, "main").program : null);
  const setScene = (sc: SceneDef, v: SceneSound) => void live.send({ type: "save_scene", scene: { ...$state.snapshot(sc), sound: v } });
  const computer = (on: boolean) => g && save({ sound: { ...g.sound, computer: on } });
</script>

{#snippet channel(r: Row)}
  <div class={["snd-st", { on: r.level > 0.02 && !r.muted, off: r.muted, lost: nowhere(r) }]} role="group" aria-label={r.name}>
    {#if r.forget}
      <button class="icon ghost snd-forget" title="Esquecer este programa" aria-label={`Esquecer ${r.name}`} onclick={r.forget}><Icon name="trash" size={14} /></button>
    {/if}
    <span class="snd-ico"><Icon name={r.icon} size={19} /></span>
    <b title={r.name}>{r.name}</b>
    <small title={nowhere(r) ? "Marque embaixo uma saída que esteja tocando" : r.note}>{nowhere(r) ? "sem saída" : r.note}</small>
    <div class="snd-mid">
      <PeakMeter level={r.muted ? 0 : r.level} label={`Medidor: ${r.name}`} />
      <Fader value={at(r.id, r.volume)} off={r.muted} label={`Volume: ${r.name}`} onslide={(v, done) => slide(r.id, v, r.set, done)} />
    </div>
    <span class="snd-pct">{at(r.id, r.volume)}<i>%</i></span>
    <button class="snd-mute" aria-pressed={r.muted} aria-label={`Mudo: ${r.name}`} title={r.muted ? "Ligar o som" : "Deixar sem som"} onclick={r.mute}>
      <Icon name={r.muted ? "volumeOff" : "volume"} size={15} /> Mudo</button>
    <div class="snd-to scroll" role="group" aria-label={`Saídas: ${r.name}`}>
      <span>{r.route ? "Sai em" : "Só sai em"}</span>
      {#each outs.filter((o) => r.route || goes(r, o)) as o (o.id)}
        <button class="snd-chip" style:--c={outColor(outs, o.id)} aria-pressed={goes(r, o)} disabled={!r.route || implied(r, o)}
          title={implied(r, o) ? "Marcado na cena que está no ar" : !r.route ? "O Visualizar só toca na saída do técnico" : goes(r, o) ? `Sai em ${o.name}` : `Não sai em ${o.name}`}
          onclick={() => r.route?.(o.id)}><i></i><span>{o.name}</span></button>
      {/each}
    </div>
  </div>
{/snippet}

<div class="snd scroll">
  <div class="snd-head">
    <h1>Som</h1>
    <p>{g?.sound.computer ? "O som do computador passa por aqui: as teclas de volume não mudam nada, use os volumes desta tela." : "Arraste para mudar o volume. Toque numa saída para ligar ou desligar."}</p>
    {#if g && (pc.supported || g.sound.computer)}
      <label class="snd-pc" title="Cada programa (Chrome, VLC…) vira um canal. Um programa novo começa só no Técnico, para nada sair na igreja sem querer. Ao desligar ou fechar o Lumen, o som volta ao normal.">
        Som do computador pelo Lumen
        <input type="checkbox" class="switch" checked={g.sound.computer} onchange={(e) => computer(e.currentTarget.checked)} />
      </label>
    {/if}
  </div>
  {#if inTauri && sound.checked && !sound.available}
    <p class="snd-warn"><Icon name="volumeOff" size={16} /> Falta a libmpv (vem junto do programa instalado): o som sai só pelo padrão do sistema.</p>
  {/if}

  {#if g && s}
    <div class="snd-desk">
      <section class="snd-card snd-chans">
        <div class="snd-sec"><h2>Canais</h2>
          <div class="snd-limit" title="Abaixa na hora o que vier alto demais, para não estourar na caixa. Vale para vídeo, música, quiz e Visualizar; navegador e outros programas não passam por aqui.">
            <span>Segurar som alto</span><Seg options={LIMITS} value={nearLimit(g.sound.limit)} onchange={(v) => save({ sound: { ...g.sound, limit: v } })} /></div>
        </div>
        <div class="snd-strips scroll">
          {#each rows as r (r.id)}{@render channel(r)}{/each}
          {#if pc.supported || g.sound.computer}
            <span class="snd-sep"></span>
            {#each programs as r (r.id)}{@render channel(r)}{/each}
            {#if !g.sound.computer}
              <div class="snd-st snd-empty">
                <span class="snd-ico"><Icon name="monitor" size={19} /></span>
                <b>Outros programas</b>
                <p>Chrome, VLC e outros podem virar canais aqui, e você escolhe por onde cada um sai.</p>
                <button onclick={() => computer(true)}>Ligar</button>
              </div>
            {:else if !programs.length}
              <div class="snd-st snd-empty">
                <span class="snd-ico"><Icon name="monitor" size={19} /></span>
                <b>Outros programas</b>
                <p>{pc.on ? "Nenhum com som aberto. Eles aparecem aqui quando começam a tocar." : "Preparando…"}</p>
              </div>
            {/if}
          {/if}
        </div>
      </section>

      <section class="snd-side">
        <div class="snd-sec"><h2>Saídas</h2><button class="snd-sm" onclick={add}><Icon name="plus" size={14} /> Saída</button></div>
        <div class="snd-outs scroll">
          {#each outs as o (o.id)}
            {@render output(o, outProblem(o, outs, sound.devices), outLevel(o))}
          {/each}
        </div>
      </section>
    </div>

    {#if s.scene_set.on}
      <section class="snd-card">
        <div class="snd-sec"><h2>Som nas cenas</h2><small>o que acontece com a música enquanto a cena está no telão</small></div>
        <div class="snd-scenes scroll">
          {#each s.scene_set.scenes as sc (sc.id)}
            <div class={["snd-scene", { live: program === sc.id }]} role="group" aria-label={`Som da cena ${sc.name}`}>
              <b><span>{sc.name}</span>{#if program === sc.id}<i>No ar</i>{/if}</b>
              <Seg options={SCENE} value={sc.sound ?? "keep"} onchange={(v) => setScene(sc, v)} />
            </div>
          {/each}
        </div>
      </section>
    {/if}
  {/if}
</div>

{#snippet output(o: SoundOut, problem: string | null, level: number)}
  <div class="snd-out" style:--c={outColor(outs, o.id)}>
    <div class="snd-top">
      <i class="snd-dot"></i>
      <input class="snd-name" value={o.name} maxlength="30" aria-label="Nome da saída" spellcheck="false"
        onchange={(e) => rename(o, e.currentTarget)} onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()} />
      {#if o.id !== CHURCH && o.id !== TECH}
        <button class="icon ghost snd-ic" title="Remover esta saída" aria-label={`Remover ${o.name}`} onclick={() => g && save(withoutOut(g, o.id))}><Icon name="trash" size={15} /></button>
      {/if}
      <button class="snd-sm" aria-label={`Testar ${o.name}`} disabled={testing !== null || !sound.available} onclick={() => test(o)}><Icon name="play" size={12} /> Testar</button>
    </div>
    <div class="snd-omid">
      <PeakMeter {level} label={`Medidor: ${o.name}`} />
      <Fader value={at(`out:${o.id}`, o.volume)} color={outColor(outs, o.id)} label={`Volume: ${o.name}`}
        onslide={(v, done) => slide(`out:${o.id}`, v, (x) => g && save(withOut(g, { ...o, volume: x })), done)} />
      <div class="snd-big"><b>{at(`out:${o.id}`, o.volume)}<i>%</i></b>
        <span class={{ prob: problem, play: !problem && level > 0.02 }}>{problem ?? (level > 0.02 ? "Tocando" : "Em silêncio")}</span></div>
    </div>
    <Select label={`Aparelho: ${o.name}`} value={o.device ?? ""} options={options(o)} disabled={!sound.available}
      onchange={(v) => g && save(withOut(g, { ...o, device: v || null }))} />
  </div>
{/snippet}

<style>
  .snd { height: 100%; overflow-y: auto; padding: 20px 24px 84px; display: flex; flex-direction: column; gap: 14px; }
  .snd h2 { margin: 0; font-size: 14px; }
  .snd small { font-size: 12px; color: var(--mu); }
  .snd-head { display: flex; align-items: center; gap: 14px; }
  .snd-head h1 { margin: 0; font-size: 24px; }
  .snd-head p { flex: 1; min-width: 0; margin: 0; font-size: 13px; color: var(--mu); }
  .snd-pc { flex: none; display: flex; align-items: center; gap: 10px; height: 38px; padding: 0 12px 0 14px; border-radius: 10px; background: var(--s2); font-size: 13px; font-weight: 600; cursor: pointer; }
  .snd-warn { display: flex; align-items: center; gap: 8px; margin: 0; padding: 10px 14px; border-radius: 10px; background: var(--s1); color: var(--warn); font-size: 13px; }
  .snd-card { padding: 14px 16px; border-radius: 16px; background: var(--s1); border: 1px solid var(--bd); }
  .snd-sec { display: flex; align-items: center; gap: 10px; }
  .snd-sec .snd-sm { margin-left: auto; }
  .snd-limit { margin-left: auto; display: flex; align-items: center; gap: 10px; font-size: 12px; color: var(--mu); }
  .snd-limit :global(.seg) { padding: 3px; }
  .snd-limit :global(.seg button) { height: 24px; padding: 0 10px; font-size: 12px; }
  .snd-limit :global(.seg button.on) { background: var(--pr); color: #fff; }
  .snd-sm { height: 30px; padding: 0 10px; border-radius: 8px; font-size: 12px; gap: 6px; flex: none; }

  /* A mesa ocupa o que sobra da janela; cada parte rola sozinha. */
  .snd-desk { flex: 1 0 540px; display: grid; grid-template-columns: minmax(0, 1fr) minmax(250px, 320px); gap: 16px; }
  .snd-chans { display: flex; flex-direction: column; gap: 12px; min-width: 0; min-height: 0; }
  .snd-strips { flex: 1; min-height: 0; display: flex; gap: 10px; overflow-x: auto; padding-bottom: 2px; }
  .snd-sep { flex: none; width: 1px; background: var(--bd); }
  .snd-st { position: relative; flex: 1 0 104px; max-width: 190px; min-width: 0; display: flex; flex-direction: column; align-items: center; padding: 14px 9px 10px;
    border-radius: 14px; border: 1px solid transparent; background: var(--s2); transition: background 0.3s, border-color 0.3s; }
  .snd-st > b, .snd-st > small { max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .snd-st > b { margin-top: 8px; font-size: 13.5px; }
  .snd-st > small { margin-top: 2px; }
  .snd-ico { flex: none; width: 40px; height: 40px; display: grid; place-items: center; border-radius: 12px; background: var(--s3); color: var(--mu); transition: background 0.3s, color 0.3s; }
  .snd-st.on { background: color-mix(in srgb, var(--pr) 9%, var(--s2)); border-color: color-mix(in srgb, var(--pr) 45%, transparent); }
  .snd-st.on .snd-ico { background: var(--pr); color: #fff; }
  .snd-st.lost { border-color: var(--warn); background: color-mix(in srgb, var(--warn) 7%, var(--s2)); }
  .snd-st.lost .snd-ico { background: color-mix(in srgb, var(--warn) 22%, transparent); color: var(--warn); }
  .snd-st.lost > small { color: var(--warn); font-weight: 600; }
  .snd-forget { position: absolute; top: 6px; right: 6px; width: 26px; height: 26px; padding: 0; }
  .snd-mid { flex: 1; min-height: 110px; display: flex; gap: 10px; margin: 14px 0 10px; }
  .snd-pct { font-size: 19px; font-weight: 700; font-variant-numeric: tabular-nums; }
  .snd-pct i, .snd-big i { margin-left: 1px; font-size: 12px; font-style: normal; font-weight: 500; color: var(--mu); }
  .snd-st.off .snd-pct { color: var(--dim); }
  .snd-mute { width: 100%; height: 32px; margin: 8px 0 10px; padding: 0; border-radius: 9px; background: color-mix(in srgb, var(--tx) 8%, transparent); font-size: 12px; gap: 6px; flex: none; }
  .snd-st.off .snd-mute { background: var(--live); color: #fff; }
  .snd-to { width: 100%; flex: none; height: 116px; overflow-y: auto; display: flex; flex-direction: column; gap: 5px; }
  .snd-to > span { font-size: 11px; color: var(--mu); }
  .snd-chip { width: 100%; height: 27px; flex: none; justify-content: flex-start; gap: 7px; padding: 0 8px; border-radius: 8px; border: 1px solid color-mix(in srgb, var(--tx) 12%, transparent); background: transparent;
    font-size: 12px; font-weight: 500; color: var(--mu); transition: background 0.15s, color 0.15s; }
  .snd-chip span { overflow: hidden; text-overflow: ellipsis; }
  .snd-chip i { flex: none; width: 8px; height: 8px; border-radius: 50%; border: 1.5px solid var(--dim); }
  .snd-chip[aria-pressed="true"] { border-color: transparent; background: color-mix(in srgb, var(--c) 24%, transparent); color: var(--tx); font-weight: 600; }
  .snd-chip[aria-pressed="true"] i { background: var(--c); border-color: var(--c); }
  .snd-chip:disabled { opacity: 1; }
  .snd-empty { flex: 0 0 150px; border: 1px dashed var(--bd); background: transparent; justify-content: center; text-align: center; }
  .snd-empty p { margin: 8px 0 14px; font-size: 12px; line-height: 1.5; color: var(--mu); }

  .snd-side { display: flex; flex-direction: column; gap: 10px; min-height: 0; }
  .snd-outs { flex: 1 1 0; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: 10px; }
  .snd-out { flex: 1 0 174px; max-height: 300px; display: flex; flex-direction: column; gap: 10px; padding: 12px 14px; border-radius: 16px; background: var(--s1); border: 1px solid var(--bd); }
  .snd-top { display: flex; align-items: center; gap: 6px; }
  .snd-dot { flex: none; width: 10px; height: 10px; border-radius: 50%; background: var(--c); }
  .snd-name { flex: 1; min-width: 0; height: 30px; padding: 0 6px; border: 1px solid transparent; border-radius: 8px; background: transparent; font-size: 14px; font-weight: 700; }
  .snd-name:hover, .snd-name:focus { background: var(--s2); }
  .snd-ic { width: 30px; height: 30px; padding: 0; flex: none; }
  .snd-omid { flex: 1; min-height: 0; display: flex; gap: 14px; }
  .snd-big { align-self: center; min-width: 0; margin-left: 4px; }
  .snd-big b { font-size: 28px; line-height: 1.1; font-variant-numeric: tabular-nums; }
  .snd-big span { display: block; font-size: 12px; line-height: 1.35; color: var(--mu); }
  .snd-big .play { color: var(--ok); }
  .snd-big .prob { color: var(--warn); }

  .snd-scenes { display: flex; gap: 10px; margin-top: 10px; overflow-x: auto; padding-bottom: 2px; }
  .snd-scene { flex: 1 0 220px; padding: 10px 12px; border-radius: 12px; border: 1px solid transparent; background: var(--s2); }
  .snd-scene.live { border-color: var(--live); }
  .snd-scene b { display: flex; align-items: center; gap: 8px; margin-bottom: 8px; font-size: 13px; }
  .snd-scene b span { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .snd-scene b i { padding: 1px 8px; border-radius: 999px; background: var(--live); color: #fff; font-size: 11px; font-style: normal; }
  .snd-scene :global(.seg) { display: flex; }
  .snd-scene :global(.seg button) { flex: 1; padding: 0 6px; font-size: 12px; }
  .snd-scene :global(.seg button.on) { background: var(--pr); color: #fff; }
  @media (prefers-reduced-motion: reduce) { .snd * { transition: none !important; } }
</style>
