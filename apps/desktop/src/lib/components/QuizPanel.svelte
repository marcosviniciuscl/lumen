<script lang="ts">
  // Quiz bíblico na tela Interativos (coluna do meio da prancha 10): montar o quiz (modelos
  // prontos, quiz rápido, banco de perguntas, tempos e automático), a sala de espera (quem está
  // conectado, quem entrou e saiu) e o quiz rodando (votos, faltam, contagem do automático).
  import { live } from "../live.svelte";
  import {
    answered, counts, DEFAULT_NEXT_AFTER, DEFAULT_REVEAL_AFTER, DEFAULT_SECONDS, lobbyNames, ranking, stepLabel, stepLeft,
    type Interactive, type QuizDef,
  } from "../interactive";
  import { BANK_SIZE, bankQuestion, markUsed, quickQuiz, QUIZ_THEMES, themeQuiz } from "../quizbank";
  import { now as clockNow } from "../clock";
  import { inTauri } from "../api";
  import { quizLink } from "../quizlink.svelte";
  import Icon from "./Icon.svelte";
  import Select from "./Select.svelte";
  import Seg from "./settings/Seg.svelte";

  let { it }: { it: Interactive } = $props();
  const q = $derived(it.quiz);

  let now = $state(clockNow());
  $effect(() => {
    const t = setInterval(() => (now = clockNow()), 250);
    return () => clearInterval(t);
  });

  // ---- Montar ----
  const DRAFT_KEY = "lumen-quiz-draft";
  // Versão do rascunho: a 2 trocou os tempos padrão (20 s → 40 s para responder, 8 s → 10 s
  // para a próxima). Rascunho antigo com os padrões de antes ganha os novos uma vez.
  const DRAFT_V = 2;
  const first = () => themeQuiz(QUIZ_THEMES[0], { seconds: DEFAULT_SECONDS, auto: false, reveal_after: DEFAULT_REVEAL_AFTER, next_after: DEFAULT_NEXT_AFTER });
  function loadDraft(): QuizDef {
    try {
      const d = JSON.parse(localStorage.getItem(DRAFT_KEY) ?? "null");
      if (d?.questions) {
        if ((d.v ?? 1) < DRAFT_V) {
          if (d.seconds === 20) d.seconds = DEFAULT_SECONDS;
          if (d.next_after === 8) d.next_after = DEFAULT_NEXT_AFTER;
        }
        delete d.v;
        return { auto: false, reveal_after: DEFAULT_REVEAL_AFTER, next_after: DEFAULT_NEXT_AFTER, ...d };
      }
    } catch {
      // Rascunho estragado: começa do primeiro modelo.
    }
    return first();
  }
  // O rascunho guarda também o automático e os tempos: o Lumen lembra a última escolha.
  let draft = $state<QuizDef>(loadDraft());
  let editing = $state(false);
  $effect(() => localStorage.setItem(DRAFT_KEY, JSON.stringify({ ...draft, v: DRAFT_V })));

  const timing = () => ({ seconds: draft.seconds, auto: draft.auto, reveal_after: draft.reveal_after, next_after: draft.next_after });
  function useTheme(id: string) {
    const t = QUIZ_THEMES.find((x) => x.id === id);
    if (t) draft = themeQuiz(t, timing());
  }

  let quickTheme = $state("");
  let quickCount = $state(10);
  const quickMax = $derived(quickTheme ? (QUIZ_THEMES.find((t) => t.id === quickTheme)?.questions.length ?? 1) : BANK_SIZE);
  const draw = () => (draft = quickQuiz(quickTheme, Math.min(quickMax, Math.max(1, quickCount)), timing()));

  let bankOpen = $state(false);
  let bankTheme = $state(QUIZ_THEMES[0].id);
  const bankList = $derived(QUIZ_THEMES.find((t) => t.id === bankTheme)?.questions ?? []);
  const inDraft = (text: string) => draft.questions.some((x) => x.text.trim() === text);

  function startQuiz() {
    const quiz: QuizDef = {
      ...$state.snapshot(draft),
      questions: draft.questions
        .map((x) => ({ ...x, options: x.options.map((o) => o.trim()) }))
        .filter((x) => x.text.trim() && x.options.filter(Boolean).length >= 2)
        .map((x) => {
          const opts = x.options.filter(Boolean);
          return { text: x.text.trim(), options: opts, correct: Math.min(x.correct, opts.length - 1) };
        }),
    };
    // Abre a sala de espera no telão; "Começar perguntas" vai para a primeira.
    live.send({ type: "quiz_load", quiz });
    // Pela internet (o padrão): cria o link público junto; o telão mostra "Preparando o link…"
    // até ele chegar. Só na rede local: desliga o link que tiver ficado ligado.
    if (inTauri) {
      const t = quizLink.tunnel.state;
      if (pub && t !== "on" && t !== "starting") void quizLink.setTunnel(true);
      else if (!pub && (t === "on" || t === "starting")) void quizLink.setTunnel(false);
    }
    markUsed(quiz.questions.map((x) => x.text));
    editing = false;
  }

  // Entrada pelo celular e sons (Configurações gerais: valem para todos os quizzes).
  const pub = $derived(live.general?.quiz_public ?? true);
  const soundOn = $derived(live.general?.quiz_sound ?? true);
  const accessModes = [{ value: "internet", label: "Pela internet" }, { value: "local", label: "Só na rede local" }];
  const soundModes = [{ value: "on", label: "Ligado" }, { value: "off", label: "Desligado" }];
  let volume = $state(80);
  $effect(() => { volume = live.general?.quiz_volume ?? 80; });
  const saveVolume = () => void live.patchGeneral({ quiz_volume: volume });

  // ---- Sala de espera e quiz rodando ----
  const modes = [{ value: "manual", label: "Manual" }, { value: "auto", label: "Automático" }];
  function setAuto(on: boolean) {
    draft.auto = on;
    live.send({ type: "quiz_auto", on });
  }
  const room = $derived<[number, number]>(q ? answered(q) : [0, 0]);
  const everyone = $derived(q ? lobbyNames(q, 500)[0] : []);
  const feed = $derived(q ? [...(q.feed ?? [])].reverse() : []);
  const ago = (at: number) => {
    const s = Math.max(0, Math.round((now - at) / 1000));
    return s < 60 ? `há ${s} s` : `há ${Math.floor(s / 60)} min`;
  };
  const question = $derived(q ? q.def.questions[q.index] : null);
  const c = $derived(q ? counts(q) : []);
  const total = $derived(c.reduce((a, b) => a + b, 0));
  const left = $derived(q ? Math.max(0, Math.ceil((q.started_ms + q.def.seconds * 1000 - now) / 1000)) : 0);
  const step = $derived(q?.step ? stepLabel(q, stepLeft(q, now)) : "");
  const pct = (i: number) => (total ? Math.round((100 * c[i]) / total) : 0);
</script>

{#if !q || editing}
  <div class="qhead">
    <input class="qt" bind:value={draft.title} placeholder="Nome do quiz" />
  </div>

  <span class="label">Modelos prontos</span>
  <div class="models">
    {#each QUIZ_THEMES as t (t.id)}
      <button class={{ on: draft.title === t.title }} onclick={() => useTheme(t.id)}><b>{t.title}</b><small>{t.questions.length} perguntas</small></button>
    {/each}
  </div>

  <span class="label">Quiz rápido</span>
  <div class="qrow">
    <Select value={quickTheme} onchange={(v) => (quickTheme = v)} label="Tema do quiz rápido"
      options={[{ value: "", label: "Todos os temas" }, ...QUIZ_THEMES.map((t) => ({ value: t.id, label: t.title }))]} />
    <label class="num"><input type="number" min="1" max={quickMax} bind:value={quickCount} /> perguntas</label>
    <button onclick={draw}><Icon name="repeat" size={14} /> Sortear perguntas</button>
  </div>
  <span class="muted small">Sorteia do banco ({BANK_SIZE} perguntas), sem repetir as que saíram nos últimos quizzes.</span>

  <span class="label">Tempo</span>
  <div class="qrow">
    <label class="num"><input type="number" min="5" max="120" bind:value={draft.seconds} /> s para responder</label>
    <Seg options={modes} value={draft.auto ? "auto" : "manual"} onchange={(v) => (draft.auto = v === "auto")} />
    {#if draft.auto}
      <label class="num">Resposta em <input type="number" min="0" max="60" bind:value={draft.reveal_after} /> s</label>
      <label class="num">Próxima em <input type="number" min="1" max="300" bind:value={draft.next_after} /> s</label>
    {/if}
  </div>
  <span class="muted small">
    {draft.auto
      ? "Quando todos responderem ou o tempo acabar, o telão conta, mostra a resposta e passa para a próxima sozinho."
      : "Você mostra a resposta e passa para a próxima pelos botões."}
  </span>

  <span class="label">Entrada pelo celular</span>
  <div class="qrow">
    <Seg options={accessModes} value={pub ? "internet" : "local"} onchange={(v) => live.patchGeneral({ quiz_public: v === "internet" })} />
  </div>
  <span class="muted small">
    {pub
      ? "O Lumen cria um link público ao começar: entra quem está no 4G ou em qualquer Wi-Fi."
      : "Só entra quem está no mesmo Wi-Fi deste computador."}
  </span>

  <span class="label">Som</span>
  <div class="qrow">
    <Seg options={soundModes} value={soundOn ? "on" : "off"} onchange={(v) => live.patchGeneral({ quiz_sound: v === "on" })} />
    <label class="vol"><Icon name="volume" size={15} />
      <input type="range" min="0" max="100" step="5" bind:value={volume} onchange={saveVolume} disabled={!soundOn} aria-label="Volume dos sons do quiz" />
    </label>
  </div>
  <span class="muted small">Tique-taque nas contagens, passagem para a próxima pergunta, plim na resposta e fanfarra no ranking.</span>

  <span class="label">Perguntas ({draft.questions.length})</span>
  <div class="qlist">
    {#each draft.questions as qq, i}
      <div class="qedit">
        <div class="qn"><b>{i + 1}</b><input bind:value={qq.text} placeholder="Pergunta" />
          <button class="icon" title="Apagar" onclick={() => draft.questions.splice(i, 1)}><Icon name="trash" size={15} /></button>
        </div>
        <div class="qo">
          {#each [0, 1, 2, 3] as k}
            <label class={["opt", `o${k}`]}>
              <input type="radio" name={`c${i}`} checked={qq.correct === k} onchange={() => (qq.correct = k)} title="Resposta certa" />
              <b>{"ABCD"[k]}</b><input bind:value={qq.options[k]} placeholder={k < 2 ? "Alternativa" : "(opcional)"} />
            </label>
          {/each}
        </div>
      </div>
    {/each}
  </div>
  <div class="qrow">
    <button class="add" onclick={() => draft.questions.push({ text: "", options: ["", "", "", ""], correct: 0 })}>
      <Icon name="plus" size={15} /> Pergunta
    </button>
    <button class={["add", { on: bankOpen }]} onclick={() => (bankOpen = !bankOpen)}><Icon name="book" size={15} /> Do banco</button>
  </div>
  {#if bankOpen}
    <div class="bank">
      <Select value={bankTheme} onchange={(v) => (bankTheme = v)} label="Tema do banco" options={QUIZ_THEMES.map((t) => ({ value: t.id, label: t.title }))} />
      <div class="blist">
        {#each bankList as raw, i (raw[0])}
          <div class="brow">
            <span>{raw[0]}<small>{raw[1]}</small></span>
            <button class="icon" disabled={inDraft(raw[0])} title={inDraft(raw[0]) ? "Já está no quiz" : "Pôr no quiz"}
              onclick={() => draft.questions.push(bankQuestion(raw, i))}><Icon name={inDraft(raw[0]) ? "check" : "plus"} size={15} /></button>
          </div>
        {/each}
      </div>
    </div>
  {/if}

  <div class="qbtns">
    {#if q}<button onclick={() => (editing = false)}>Cancelar</button>{/if}
    <span class="grow"></span>
    <button class="primary" disabled={!draft.questions.some((x) => x.text.trim())} onclick={startQuiz}>
      <Icon name="play" size={14} /> Começar quiz
    </button>
  </div>
{:else}
  <div class="qhead">
    <div>
      <h2>Quiz: {q.def.title}</h2>
      <span class="muted small">{q.def.questions.length} perguntas · {q.def.seconds} s cada · {room[1]} {room[1] === 1 ? "conectado" : "conectados"}</span>
    </div>
    {#if it.showing === "quiz"}<span class="live">● AO VIVO</span>{:else}<button class="sm" onclick={() => live.send({ type: "interactive_show", what: "quiz" })}>Mostrar no telão</button>{/if}
  </div>

  {#if q.lobby}
    <span class="label">Sala de espera</span>
    <div class="room"><b>{room[1]}</b><span>{room[1] === 1 ? "conectado" : "conectados"}</span></div>
    <div class="names">
      {#each everyone as n}<span>{n}</span>{:else}<span class="muted small">Ninguém entrou ainda. Peça para apontarem a câmera do celular para o QR do telão.</span>{/each}
    </div>
    <span class="label">Entrou e saiu</span>
    <div class="feed">
      {#each feed as f}
        <div class={[f.joined ? "in" : "out"]}><i></i><span>{f.name} {f.joined ? "entrou" : "saiu"}</span><em>{ago(f.at_ms)}</em></div>
      {:else}
        <span class="muted small">Ainda ninguém.</span>
      {/each}
    </div>
  {:else if question}
    <span class="label">
      Pergunta {q.index + 1} de {q.def.questions.length}{q.reveal || q.step ? "" : ` · ${left} s`}{room[1] && !q.reveal
        ? room[0] >= room[1] ? " · todos responderam" : ` · faltam ${room[1] - room[0]} de ${room[1]}`
        : ""}
    </span>
    <div class="qtext">{question.text}</div>
    <div class="bars">
      {#each question.options as o, i}
        <div class={["bar", { right: q.reveal && i === question.correct }]}>
          <i style:width={`${pct(i)}%`}></i>
          <b>{"ABCD"[i]}</b><span>{o}</span><em>{pct(i)}%</em>
        </div>
      {/each}
    </div>
    {#if step}<div class="step"><Icon name="clock" size={15} /> {step}</div>{/if}
  {/if}

  {#if !q.lobby}
    <span class="label">Ranking</span>
    <div class="rank">
      {#each ranking(q).slice(0, 6) as [n, pts], i}
        <div><b>{i + 1}</b><span>{n}</span><em>{pts.toLocaleString("pt-BR")} pts</em></div>
      {:else}
        <span class="muted small">Os pontos aparecem ao mostrar a resposta (mais rápido = mais pontos).</span>
      {/each}
    </div>
  {/if}

  <div class="qbtns">
    <button class="sm ghost" onclick={() => (editing = true)}>Editar quiz</button>
    <Seg options={modes} value={q.def.auto ? "auto" : "manual"} onchange={(v) => setAuto(v === "auto")} />
    <button class="sm ghost icon" title={soundOn ? "Desligar o som do quiz" : "Ligar o som do quiz"} aria-label={soundOn ? "Desligar o som do quiz" : "Ligar o som do quiz"}
      onclick={() => live.patchGeneral({ quiz_sound: !soundOn })}><Icon name={soundOn ? "volume" : "volumeOff"} size={16} /></button>
    <span class="grow"></span>
    {#if q.lobby}
      <button class="primary" onclick={() => live.send({ type: "quiz_next" })}><Icon name="play" size={16} /> Começar perguntas</button>
    {:else}
      <button onclick={() => live.send({ type: "quiz_reveal" })} disabled={q.reveal}><Icon name="eye" size={16} /> Mostrar resposta</button>
      <button class={{ on: q.ranking }} onclick={() => live.send({ type: "quiz_ranking", on: !q.ranking })}><Icon name="star" size={16} /> Ranking</button>
      {#if q.index + 1 >= q.def.questions.length && q.ranking}
        <button class="primary" disabled><Icon name="check" size={16} /> Fim do quiz</button>
      {:else}
        <button class="primary" onclick={() => live.send({ type: "quiz_next" })}>
          <Icon name="chevronRight" size={16} /> {q.index + 1 >= q.def.questions.length ? "Ranking final" : "Próxima pergunta"}
        </button>
      {/if}
    {/if}
  </div>
{/if}

<style>
  .label { font-size: 11px; font-weight: 800; letter-spacing: 0.12em; color: var(--dim); text-transform: uppercase; }
  .small { font-size: 12px; }
  .qhead { display: flex; justify-content: space-between; align-items: flex-start; gap: 12px; }
  h2 { margin: 0 0 4px; font-size: 20px; }
  .qt { flex: 1; font-size: 18px; font-weight: 700; height: 40px; }
  .live { padding: 4px 10px; border-radius: 999px; font-size: 11px; font-weight: 800; color: var(--live);
    background: color-mix(in srgb, var(--live) 16%, transparent); }
  .models { display: grid; grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); gap: 8px; }
  .models button { height: auto; display: flex; flex-direction: column; align-items: flex-start; gap: 2px; padding: 10px 12px; border-radius: 10px;
    background: var(--s2); border: 2px solid transparent; text-align: left; white-space: normal; }
  .models button.on { border-color: var(--pr); }
  .models b { font-size: 13px; } .models small { font-size: 11px; color: var(--mu); font-weight: 500; }
  .qrow { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; }
  .qrow > button { display: inline-flex; align-items: center; gap: 6px; height: 36px; font-size: 13px; }
  .num { display: flex; align-items: center; gap: 6px; font-size: 13px; color: var(--mu); }
  .num input { width: 64px; height: 34px; }
  .vol { display: flex; align-items: center; gap: 8px; color: var(--mu); }
  .vol input { width: 140px; }
  .qtext { font-size: 26px; font-weight: 800; margin: -4px 0 4px; }
  .bars { display: flex; flex-direction: column; gap: 12px; }
  .bar { position: relative; height: 62px; display: flex; align-items: center; gap: 14px; padding: 0 16px; border-radius: 12px; background: var(--s2);
    overflow: hidden; border: 2px solid transparent; font-size: 18px; font-weight: 600; }
  .bar i { position: absolute; left: 0; top: 0; bottom: 0; background: var(--s3); transition: width 0.4s; }
  .bar > :not(i) { position: relative; }
  .bar b { width: 34px; height: 34px; border-radius: 8px; display: grid; place-items: center; background: var(--s3); font-size: 15px; }
  .bar span { flex: 1; } .bar em { font-style: normal; font-weight: 800; color: var(--mu); }
  .bar.right { border-color: var(--ok); }
  .bar.right i { background: color-mix(in srgb, var(--ok) 25%, transparent); }
  .bar.right b { background: var(--ok); color: #04130b; } .bar.right em { color: var(--ok); }
  .step { align-self: flex-start; display: inline-flex; align-items: center; gap: 8px; padding: 8px 16px; border-radius: 999px; background: var(--warn);
    color: #1a1200; font-weight: 800; font-size: 14px; }
  .rank { display: flex; flex-direction: column; gap: 10px; }
  .rank div { display: flex; gap: 16px; font-size: 15px; }
  .rank b { width: 18px; color: var(--warn); } .rank span { flex: 1; } .rank em { font-style: normal; color: var(--mu); }
  .room { display: flex; align-items: baseline; gap: 12px; }
  .room b { font-size: 56px; font-weight: 900; line-height: 1; font-variant-numeric: tabular-nums; }
  .room span { font-size: 18px; color: var(--mu); font-weight: 600; }
  .names { display: flex; flex-wrap: wrap; gap: 8px; max-height: 180px; overflow-y: auto; }
  .names > span:not(.muted) { padding: 6px 12px; border-radius: 999px; background: var(--s2); font-size: 14px; font-weight: 600; }
  .feed { display: flex; flex-direction: column; gap: 6px; max-height: 220px; overflow-y: auto; }
  .feed div { display: flex; align-items: center; gap: 10px; font-size: 14px; }
  .feed i { width: 9px; height: 9px; border-radius: 50%; flex: none; }
  .feed .in i { background: var(--ok); } .feed .out i { background: var(--live); }
  .feed span { flex: 1; } .feed em { font-style: normal; color: var(--dim); font-size: 12px; }
  .qbtns { margin-top: auto; display: flex; flex-wrap: wrap; gap: 10px; align-items: center; padding-top: 12px; }
  .qbtns button { display: inline-flex; align-items: center; justify-content: center; gap: 6px; height: 48px; padding: 0 20px; }
  .qbtns .primary { flex: 1; max-width: 300px; }
  .qbtns button.on { box-shadow: 0 0 0 2px var(--pr); }
  .grow { flex: 1; }
  .ghost { background: none; color: var(--mu); }
  .qbtns .sm, .sm { height: 32px; font-size: 12px; }
  .qlist { display: flex; flex-direction: column; gap: 12px; max-height: 460px; overflow-y: auto; padding-right: 4px; }
  .qedit { display: flex; flex-direction: column; gap: 8px; padding: 12px; border-radius: 12px; background: var(--s2); }
  .qn { display: flex; align-items: center; gap: 10px; }
  .qn input { flex: 1; height: 38px; font-weight: 600; }
  .icon { width: 32px; height: 32px; padding: 0; display: grid; place-items: center; background: none; color: var(--mu); flex: none; }
  .qo { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
  .opt { display: flex; align-items: center; gap: 8px; padding: 4px 8px; border-radius: 8px; background: var(--s1); }
  .opt b { font-size: 12px; width: 20px; height: 20px; border-radius: 5px; display: grid; place-items: center; color: #fff; }
  .o0 b { background: #e5484d; } .o1 b { background: #3e63dd; } .o2 b { background: #f5a524; } .o3 b { background: #30a46c; }
  .opt input:not([type="radio"]) { flex: 1; min-width: 0; height: 32px; background: none; border: 0; }
  .qrow > .add { height: 34px; }
  .qrow > .add.on { box-shadow: 0 0 0 2px var(--pr); }
  .bank { display: flex; flex-direction: column; gap: 10px; padding: 12px; border-radius: 12px; background: var(--s2); }
  .blist { display: flex; flex-direction: column; gap: 4px; max-height: 260px; overflow-y: auto; }
  .brow { display: flex; align-items: center; gap: 10px; padding: 6px 8px; border-radius: 8px; background: var(--s1); font-size: 13px; }
  .brow span { flex: 1; display: flex; flex-direction: column; gap: 2px; }
  .brow small { color: var(--ok); font-size: 12px; }
</style>
