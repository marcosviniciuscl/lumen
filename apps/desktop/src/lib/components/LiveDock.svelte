<script lang="ts">
  // Controle rápido do que está no ar: cartão flutuante no canto inferior direito, nas telas que
  // não são o Ao vivo (pedido do usuário). Só os botões principais do que está por cima no telão
  // (a mesma regra do centro do Ao vivo, onair.ts) e da música tocando por baixo. Entra pelo
  // canto com os botões aparecendo um depois do outro; recolhido, vira a bolinha "Ao vivo"
  // (lembrado no localStorage). Não tem prancha: segue o design system (00) e os botões da 16d.
  import { fly } from "svelte/transition";
  import { backOut, cubicIn } from "svelte/easing";
  import { live } from "../live.svelte";
  import { countdownLeft, fmtClock } from "../interactive";
  import { KIND_LABEL } from "../kinds";
  import { fmtTime, playbackPosition } from "../media";
  import { onAir, onAirName, projectionScene, sceneCover, type OnAir } from "../onair";
  import { screens } from "../screens.svelte";
  import { ticker } from "../time.svelte";
  import Icon from "./Icon.svelte";

  let { active, onopen }: {
    /** Falso no Ao vivo: lá os controles já estão no centro. */
    active: boolean;
    /** Abre a tela Ao vivo. */
    onopen: () => void;
  } = $props();

  $effect(() => screens.init());
  const clock = ticker(500);
  const s = $derived(live.state);
  const cover = $derived(s ? sceneCover(s, screens.list, screens.open) : null);
  const o = $derived<OnAir>(s ? onAir(s, clock.now, !!live.general?.video_end_hold, cover) : { kind: "none" });

  type Btn = { label: string; icon?: string; primary?: boolean; disabled?: boolean; title?: string; run: () => void };
  type Card = { key: string; title: string; sub: string; btns: Btn[]; off?: () => void; music: boolean };

  const send = live.send.bind(live);
  const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

  /** Vídeo (ou música) no ar: posição, se acabou, e os botões. */
  function player(audio: boolean) {
    const st = s!;
    const m = (audio ? st.live_audio : st.live_media)!;
    const p = audio ? st.audio_playback : st.playback;
    const dur = m.duration_ms;
    const raw = playbackPosition(p, clock.now);
    const ended = dur > 0 && !m.looped && raw >= dur;
    const pos = dur > 0 ? (m.looped ? raw % dur : Math.min(raw, dur)) : raw;
    const playing = p.playing && !ended;
    const toggle = () => {
      if (ended) {
        send({ type: "media_seek", ms: 0, audio });
        send({ type: "media_play", audio });
      } else send({ type: p.playing ? "media_pause" : "media_play", audio });
    };
    const seek = (ms: number) => send({ type: "media_seek", ms: Math.round(Math.max(0, dur ? Math.min(ms, dur) : ms)), audio });
    const time = `${fmtTime(pos)}${dur > 0 ? ` / ${fmtTime(dur)}` : ""}${ended ? " · terminou" : !p.playing ? " · pausado" : ""}${
      s!.phone_load?.some((l) => l.file === m.file && l.waiting) ? " · carregando…" : ""}`;
    const play: Btn = { label: playing ? "Pausar" : "Tocar", icon: playing ? "pause" : "play", primary: true, run: toggle };
    const mute: Btn = { label: "", icon: p.muted ? "volumeOff" : "volume", title: p.muted ? "Ligar o som" : "Sem som",
      run: () => send({ type: "media_mute", muted: !p.muted, audio }) };
    return { m, pos, time, play, mute, seek };
  }

  const card = $derived.by<Card | null>(() => {
    if (!s) return null;
    const x = o;
    const musicCard = (): Card => {
      const a = player(true);
      return { key: "music", title: a.m.name || "Música", sub: `Música · ${a.time}`, btns: [a.play, a.mute], off: () => send({ type: "stop_audio" }), music: false };
    };
    const base = { music: !!s.live_audio };
    switch (x.kind) {
      case "hidden": {
        const title = { black: "Tela preta", logo: "Logo", background: "Só o papel de parede", clear: "Texto escondido" }[x.mode];
        const back = onAirName(s, x.under);
        return { ...base, key: `hidden:${x.mode}`, title, sub: "O que estava no ar continua guardado",
          btns: [{ label: back ? `Voltar para ${back}` : "Voltar ao normal", icon: "restart", primary: true,
            run: () => send({ type: "toggle_mode", mode: x.mode }) }] };
      }
      case "scene": {
        const back = onAirName(s, x.under);
        const proj = projectionScene(s);
        return { ...base, key: `scene:${x.scene.id}`, title: x.scene.name, sub: back ? `Cena · ${back} continua guardado` : "Cena sem a projeção",
          btns: back && proj ? [{ label: `Voltar para ${back}`, icon: "restart", primary: true,
            run: () => send({ type: "scene_program", output: x.output, scene: proj.id }) }] : [] };
      }
      case "text": {
        const n = x.item.slides.length;
        const at = s.live?.item === x.item.id ? s.live.slide + 1 : 0;
        return { ...base, key: "text", title: onAirName(s, x), sub: [KIND_LABEL[x.item.kind], at && n > 1 ? `${at} de ${n}` : ""].filter(Boolean).join(" · "),
          btns: [
            { label: "Anterior", icon: "chevronLeft", run: () => send({ type: "prev" }) },
            { label: "Próximo", icon: "chevronRight", primary: true, run: () => send({ type: "next" }) },
            { label: "Ocultar", icon: "eyeOff", title: "Esconde o texto (F1)", run: () => send({ type: "toggle_mode", mode: "clear" }) },
          ],
          off: () => send({ type: "clear_text" }) };
      }
      case "video": {
        const v = player(false);
        return { ...base, key: "video", title: onAirName(s, x) || "Vídeo", sub: v.time,
          btns: [
            { label: "−10 s", run: () => v.seek(v.pos - 10000) },
            v.play,
            { label: "+10 s", run: () => v.seek(v.pos + 10000) },
            v.mute,
          ],
          off: () => send({ type: "clear_media" }) };
      }
      case "image":
        return { ...base, key: "image", title: onAirName(s, x) || "Imagem", sub: "Imagem", btns: [], off: () => send({ type: "clear_media" }) };
      case "camera":
        return { ...base, key: "camera", title: onAirName(s, x), sub: "Câmera", btns: [], off: () => send({ type: "hide_camera" }) };
      case "interactive": {
        const it = s.interactive;
        const off = () => send({ type: "interactive_show", what: null });
        if (x.what === "countdown" && it.countdown) {
          const c = it.countdown;
          const left = countdownLeft(c, clock.now);
          const paused = c.paused_left_ms != null;
          return { ...base, key: "countdown", title: fmtClock(left), sub: [c.title || "Contagem regressiva", paused ? "pausada" : ""].filter(Boolean).join(" · "),
            btns: [
              { label: "−1 min", disabled: left <= 0, run: () => send({ type: "countdown_add", seconds: -60 }) },
              { label: paused ? "Continuar" : "Pausar", icon: paused ? "play" : "pause", primary: true, disabled: left <= 0 && !paused,
                run: () => send({ type: "countdown_pause", paused: !paused }) },
              { label: "+1 min", run: () => send({ type: "countdown_add", seconds: 60 }) },
            ], off };
        }
        if (x.what === "quiz" && it.quiz) {
          const q = it.quiz;
          if (q.lobby) {
            return { ...base, key: "quiz", title: "Sala de espera", sub: `Quiz · ${plural(Object.keys(q.online ?? {}).length, "pessoa conectada", "pessoas conectadas")}`,
              btns: [{ label: "Começar o quiz", icon: "play", primary: true, run: () => send({ type: "quiz_next" }) }], off };
          }
          if (q.ranking) {
            return { ...base, key: "quiz", title: "Ranking", sub: "Quiz", btns: [{ label: "Voltar à pergunta", run: () => send({ type: "quiz_ranking", on: false }) }], off };
          }
          const last = q.index + 1 >= q.def.questions.length;
          return { ...base, key: "quiz", title: `Pergunta ${q.index + 1} de ${q.def.questions.length}`,
            sub: `Quiz · ${plural(Object.keys(q.votes).length, "voto", "votos")}`,
            btns: [
              { label: q.reveal ? "Revelada" : "Revelar", icon: "eye", primary: !q.reveal, disabled: q.reveal, run: () => send({ type: "quiz_reveal" }) },
              { label: last ? "Ver o ranking" : "Próxima pergunta", icon: "chevronRight", primary: q.reveal, run: () => send({ type: "quiz_next" }) },
            ], off };
        }
        if (x.what === "raffle" && it.raffle) {
          const r = it.raffle;
          const spinning = clock.now - r.at_ms < 2500;
          const picked = r.picked.length ? r.picked[r.picked.length - 1] : "—";
          return { ...base, key: "raffle", title: spinning ? "…" : picked, sub: `Sorteio · ${plural(r.pool.length, "ainda concorre", "ainda concorrem")}`,
            btns: [{ label: r.pool.length ? "Sortear de novo" : "Todos já saíram", icon: "gift", primary: true, disabled: !r.pool.length,
              run: () => send({ type: "raffle_pick", pool: [], remove: true }) }], off };
        }
        return null;
      }
      default:
        return s.live_audio ? musicCard() : null;
    }
  });
  // Música tocando por baixo de outra coisa: uma linha a mais com Pausar e Mudo.
  const music = $derived(card?.music && s?.live_audio ? player(true) : null);

  let collapsed = $state(localStorage.getItem("lumen-dock-collapsed") === "1");
  function setCollapsed(v: boolean) {
    collapsed = v;
    localStorage.setItem("lumen-dock-collapsed", v ? "1" : "0");
  }
  // Quem pediu menos movimento no sistema: sem animação.
  const still = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
  const dur = (ms: number) => (still ? 0 : ms);
</script>

{#if active && card}
  <div class="ld">
    {#if collapsed}
      <button class="ld-pill" title="Mostrar o controle do que está no ar" onclick={() => setCollapsed(false)}
        in:fly|global={{ x: 16, y: 16, duration: dur(220), easing: backOut }} out:fly|global={{ y: 12, duration: dur(150), easing: cubicIn }}>
        <span class="ld-dot"></span>Ao vivo<Icon name="chevronDown" size={14} />
      </button>
    {:else}
      <div class="ld-card" role="region" aria-label="Controle do que está no ar"
        in:fly|global={{ x: 28, y: 28, duration: dur(340), easing: backOut }} out:fly|global={{ x: 20, y: 20, duration: dur(180), easing: cubicIn }}>
        {#key card.key}
          <div class={["ld-in", { "ld-still": still }]}>
            <div class="ld-head ld-it" style:--i={0}>
              <span class="ld-dot"></span>
              <button class="ld-name" title="Abrir a tela Ao vivo" onclick={onopen}>
                <b>{card.title}</b><small>{card.sub}</small>
              </button>
              <button class="ld-icon" title="Recolher" aria-label="Recolher" onclick={() => setCollapsed(true)}><Icon name="chevronDown" size={16} /></button>
            </div>
            {#if card.btns.length}
              <div class="ld-row">
                {#each card.btns as b, i (i)}
                  <button class={["ld-b", "ld-it", { primary: b.primary, "ld-only": !b.label }]} style:--i={i + 1} title={b.title}
                    aria-label={b.label || b.title} disabled={b.disabled} onclick={b.run}>
                    {#if b.icon}<Icon name={b.icon} size={15} />{/if}{#if b.label}<span>{b.label}</span>{/if}
                  </button>
                {/each}
              </div>
            {/if}
            {#if music}
              <div class="ld-music ld-it" style:--i={card.btns.length + 1}>
                <Icon name="music" size={14} />
                <span title={music.m.name}>{music.m.name || "Música"}</span>
                <button class="ld-icon" title={music.play.label} aria-label={`${music.play.label} a música`} onclick={music.play.run}>
                  <Icon name={music.play.icon!} size={15} />
                </button>
                <button class="ld-icon" title={music.mute.title} aria-label={music.mute.title} onclick={music.mute.run}>
                  <Icon name={music.mute.icon!} size={15} />
                </button>
              </div>
            {/if}
            <div class="ld-foot ld-it" style:--i={card.btns.length + 2}>
              <button class="ld-link" onclick={onopen}>Abrir o Ao vivo</button>
              {#if card.off}<button class="ld-off" onclick={card.off}><Icon name="x" size={14} /> Tirar do ar</button>{/if}
            </div>
          </div>
        {/key}
      </div>
    {/if}
  </div>
{/if}

<style>
  /* O cartão e a bolinha no mesmo lugar: um entra enquanto o outro sai, sem pular. */
  .ld { display: grid; justify-items: end; align-items: end; }
  .ld > * { grid-area: 1 / 1; }
  .ld-card {
    width: 300px; box-sizing: border-box; padding: 10px; border-radius: 14px;
    background: var(--s2); border: 1px solid var(--bd); box-shadow: 0 10px 30px rgba(0, 0, 0, 0.4);
  }
  .ld-in { display: flex; flex-direction: column; gap: 8px; }
  /* Os botões aparecem um depois do outro. */
  .ld-it { animation: ld-up 0.26s cubic-bezier(0.2, 0.9, 0.3, 1.2) both; animation-delay: calc(110ms + var(--i) * 45ms); }
  .ld-still .ld-it { animation: none; }
  @keyframes ld-up { from { opacity: 0; transform: translateY(8px); } }
  .ld-head { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .ld-dot { width: 8px; height: 8px; border-radius: 50%; background: var(--live); flex-shrink: 0; }
  .ld-name {
    flex: 1; min-width: 0; height: auto; padding: 0; background: none; display: flex; flex-direction: column; align-items: flex-start;
    gap: 1px; text-align: left; color: var(--tx);
  }
  .ld-name b, .ld-name small { max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ld-name b { font-size: 14px; font-weight: 700; }
  .ld-name small { font-size: 12px; font-weight: 500; color: var(--mu); }
  .ld-icon { width: 30px; height: 30px; padding: 0; flex-shrink: 0; display: grid; place-items: center; background: none; color: var(--mu); }
  .ld-icon:hover { background: var(--s3); color: var(--tx); }
  .ld-row { display: flex; gap: 6px; }
  .ld-b {
    flex: 1; min-width: 0; height: 34px; padding: 0 8px; display: inline-flex; align-items: center; justify-content: center; gap: 5px;
    background: var(--s3); font-size: 12px; white-space: nowrap;
  }
  .ld-b span { overflow: hidden; text-overflow: ellipsis; }
  .ld-b.ld-only { flex: none; width: 34px; padding: 0; }
  .ld-b:disabled { opacity: 0.5; }
  .ld-music { display: flex; align-items: center; gap: 6px; padding-top: 8px; border-top: 1px solid var(--bd); color: var(--mu); font-size: 12px; }
  .ld-music span { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ld-foot { display: flex; align-items: center; justify-content: space-between; }
  .ld-link { height: 26px; padding: 0 4px; background: none; color: var(--dim); font-size: 12px; font-weight: 500; }
  .ld-link:hover { color: var(--tx); }
  .ld-off { height: 26px; padding: 0 6px; display: inline-flex; align-items: center; gap: 4px; background: none; color: var(--live); font-size: 12px; }
  .ld-off:hover { background: color-mix(in srgb, var(--live) 14%, transparent); }
  .ld-pill {
    height: 34px; padding: 0 12px; display: inline-flex; align-items: center; gap: 7px; border-radius: 999px;
    background: var(--s2); border: 1px solid var(--bd); box-shadow: 0 10px 30px rgba(0, 0, 0, 0.4); font-size: 12px;
  }
  .ld-pill :global(svg) { transform: rotate(180deg); color: var(--mu); }
</style>
