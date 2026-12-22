<script lang="ts">
  // Interativos (prancha 10): contagem regressiva, quiz bíblico com votação
  // pelo celular (QR, sem app) e sorteio.
  import { live } from "../live.svelte";
  import { counts, fmtClock, ranking, type Interactive, type QuizDef, type Showing } from "../interactive";
  import { quizLink } from "../quizlink.svelte";
  import { now as clockNow } from "../clock";
  import Icon from "./Icon.svelte";
  import SlideView from "./SlideView.svelte";

  const s = $derived(live.state);
  const it = $derived(s?.interactive);
  const q = $derived(it?.quiz ?? null);
  let tab = $state<Showing>("quiz");
  $effect(() => quizLink.load());

  let now = $state(clockNow());
  $effect(() => {
    const t = setInterval(() => (now = clockNow()), 500);
    return () => clearInterval(t);
  });

  // ---- Contagem ----
  let minutes = $state(10);
  let cdTitle = $state("O culto começa em");
  let cdSub = $state("");
  const startCountdown = () =>
    live.send({ type: "countdown_start", seconds: Math.round(minutes * 60), title: cdTitle, subtitle: cdSub });

  // ---- Sorteio ----
  let rMode = $state<"names" | "numbers">("names");
  let names = $state(localStorage.getItem("lumen-raffle-names") ?? "");
  let from = $state(1);
  let to = $state(100);
  let remove = $state(true);
  function pick() {
    const pool =
      rMode === "names"
        ? names.split(/\n|,/).map((x) => x.trim()).filter(Boolean)
        : Array.from({ length: Math.max(0, Math.min(10000, to - from + 1)) }, (_, i) => String(from + i));
    localStorage.setItem("lumen-raffle-names", names);
    // Mesma lista de antes: continua de onde parou (sem repetir os sorteados).
    const same = it?.raffle && [...it.raffle.pool, ...it.raffle.picked].sort().join("\n") === [...pool].sort().join("\n");
    live.send({ type: "raffle_pick", pool: same && remove ? [] : pool, remove });
  }

  // ---- Quiz ----
  const sample: QuizDef = {
    title: "Heróis da fé",
    seconds: 20,
    questions: [
      { text: "Quem foi lançado na cova dos leões?", options: ["José", "Daniel", "Davi", "Elias"], correct: 1 },
      { text: "Quem construiu a arca?", options: ["Moisés", "Abraão", "Noé", "Jacó"], correct: 2 },
      { text: "Quem derrotou o gigante Golias?", options: ["Saul", "Sansão", "Davi", "Gideão"], correct: 2 },
      { text: "Quem atravessou o mar Vermelho com o povo?", options: ["Josué", "Moisés", "Arão", "Calebe"], correct: 1 },
    ],
  };
  let draft = $state<QuizDef>(JSON.parse(localStorage.getItem("lumen-quiz-draft") ?? "null") ?? sample);
  let editing = $state(false);
  $effect(() => localStorage.setItem("lumen-quiz-draft", JSON.stringify(draft)));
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
    live.send({ type: "quiz_load", quiz });
    live.send({ type: "quiz_goto", index: 0 });
    editing = false;
  }
  const question = $derived(q ? q.def.questions[q.index] : null);
  const c = $derived(q ? counts(q) : []);
  const total = $derived(c.reduce((a, b) => a + b, 0));
  const people = $derived(q ? Object.keys(q.names).length : 0);
  const left = $derived(q ? Math.max(0, Math.ceil((q.started_ms + q.def.seconds * 1000 - now) / 1000)) : 0);

  const pct = (i: number) => (total ? Math.round((100 * c[i]) / total) : 0);
  const show = (what: Showing | null) => live.send({ type: "interactive_show", what });
  const preview = (what: Showing): Interactive | null => (it ? { ...it, showing: what } : null);
</script>

<div class="view scroll">
  <div class="head">
    <div>
      <h1>Interativos</h1>
      <p class="muted">Engaje a igreja: contagem antes do culto, quiz bíblico com votação pelo celular e sorteios.</p>
    </div>
    {#if it?.showing}
      <button class="off" onclick={() => show(null)}><Icon name="x" size={16} /> Tirar do telão</button>
    {/if}
  </div>

  {#if s && it}
    <div class="grid">
      <div class="col">
        {#each [["countdown", "clock", "Contagem regressiva", "Antes do culto, com título e horário"], ["quiz", "help", "Quiz bíblico", "Perguntas com votação pelo celular (QR)"], ["raffle", "gift", "Sorteio", "Nomes ou números"]] as [id, icon, title, sub]}
          <button class={["kind", `k-${id}`, { on: tab === id }]} onclick={() => (tab = id as Showing)}>
            <span class="ki"><Icon name={icon} size={22} /></span>
            <span class="kt"><b>{title}</b><small>{sub}</small>{#if it.showing === id}<em>no telão</em>{/if}</span>
          </button>
        {/each}

        <div class="box">
          <span class="label">Contagem — config. rápida</span>
          <label class="line"><span>Até o início</span>
            <span class="cdv"><input type="number" min="1" max="600" bind:value={minutes} /> min</span>
            <b class="big">{fmtClock(minutes * 60000)}</b>
          </label>
          <label class="prop">Título<input bind:value={cdTitle} maxlength="80" /></label>
          <label class="prop">Linha de baixo<input bind:value={cdSub} maxlength="80" placeholder="Ex.: Hoje 19h · Culto de jovens" /></label>
          <div class="btns">
            <button class="primary" onclick={startCountdown}><Icon name="play" size={14} /> {it.countdown ? "Recomeçar" : "Começar"}</button>
            {#if it.countdown && it.showing !== "countdown"}<button onclick={() => show("countdown")}>Mostrar de novo</button>{/if}
          </div>
        </div>

        <div class="box">
          <span class="label">Sorteio</span>
          <div class="chips">
            <button class={{ on: rMode === "names" }} onclick={() => (rMode = "names")}>Nomes</button>
            <button class={{ on: rMode === "numbers" }} onclick={() => (rMode = "numbers")}>Números</button>
          </div>
          {#if rMode === "names"}
            <textarea rows="4" bind:value={names} placeholder="Um nome por linha"></textarea>
            <span class="muted small">{names.split(/\n|,/).filter((x) => x.trim()).length} nomes{it.raffle ? ` · faltam ${it.raffle.pool.length}` : ""}</span>
          {:else}
            <div class="range">De <input type="number" bind:value={from} /> até <input type="number" bind:value={to} /></div>
          {/if}
          <label class="check"><input type="checkbox" bind:checked={remove} /> Remover sorteado da lista</label>
          {#if it.raffle?.picked.length}<span class="muted small">Sorteados: {it.raffle.picked.join(", ")}</span>{/if}
          <button class="pickbtn" onclick={pick}><Icon name="gift" size={16} /> Sortear agora</button>
        </div>
      </div>

      <div class="col quiz">
        {#if !q || editing}
          <div class="qhead">
            <input class="qt" bind:value={draft.title} placeholder="Nome do quiz" />
            <label class="secs"><input type="number" min="5" max="120" bind:value={draft.seconds} /> s por pergunta</label>
          </div>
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
            <button class="add" onclick={() => draft.questions.push({ text: "", options: ["", "", "", ""], correct: 0 })}>
              <Icon name="plus" size={15} /> Pergunta
            </button>
          </div>
          <div class="qbtns">
            {#if q}<button onclick={() => (editing = false)}>Cancelar</button>{/if}
            <button onclick={() => (draft = structuredClone(sample))}>Usar exemplo</button>
            <button class="primary" disabled={!draft.questions.some((x) => x.text.trim())} onclick={startQuiz}>
              <Icon name="play" size={14} /> Começar quiz
            </button>
          </div>
        {:else}
          <div class="qhead">
            <div>
              <h2>Quiz: {q.def.title}</h2>
              <span class="muted small">{q.def.questions.length} perguntas · {q.def.seconds} s cada · {people} {people === 1 ? "celular" : "celulares"}</span>
            </div>
            {#if it.showing === "quiz"}<span class="live">● AO VIVO</span>{:else}<button class="sm" onclick={() => show("quiz")}>Mostrar no telão</button>{/if}
          </div>
          {#if question}
            <span class="label">Pergunta {q.index + 1} de {q.def.questions.length} {q.reveal ? "" : `· ${left} s`}</span>
            <div class="qtext">{question.text}</div>
            <div class="bars">
              {#each question.options as o, i}
                <div class={["bar", { right: q.reveal && i === question.correct }]}>
                  <i style:width={`${pct(i)}%`}></i>
                  <b>{"ABCD"[i]}</b><span>{o}</span><em>{pct(i)}%</em>
                </div>
              {/each}
            </div>
          {/if}
          <span class="label">Ranking</span>
          <div class="rank">
            {#each ranking(q).slice(0, 6) as [n, pts], i}
              <div><b>{i + 1}</b><span>{n}</span><em>{pts.toLocaleString("pt-BR")} pts</em></div>
            {:else}
              <span class="muted small">Os pontos aparecem ao mostrar a resposta (mais rápido = mais pontos).</span>
            {/each}
          </div>
          <div class="qbtns">
            <button class="sm ghost" onclick={() => (editing = true)}>Editar quiz</button>
            <span class="grow"></span>
            <button onclick={() => live.send({ type: "quiz_reveal" })} disabled={q.reveal}><Icon name="eye" size={16} /> Mostrar resposta</button>
            <button class={{ on: q.ranking }} onclick={() => live.send({ type: "quiz_ranking", on: !q.ranking })}><Icon name="star" size={16} /> Ranking</button>
            <button class="primary" onclick={() => live.send({ type: "quiz_next" })}>
              <Icon name="chevronRight" size={16} /> {q.index + 1 >= q.def.questions.length ? "Ranking final" : "Próxima pergunta"}
            </button>
          </div>
        {/if}
      </div>

      <div class="col side">
        <span class="label">Participação pelo celular</span>
        <div class="join">
          {#if quizLink.qr}<span class="qr">{@html quizLink.qr}</span>{:else}<span class="qr empty"><Icon name="wifi" size={28} /></span>{/if}
          <div>
            <b>Aponte a câmera{quizLink.url ? " ou abra" : ""}</b>
            {#if quizLink.url}<code>{quizLink.url}</code>{/if}
            <p class="muted small">Sem app: funciona no navegador do celular, na mesma rede Wi-Fi.
              {#if !quizLink.url}Ligue o controle pelo celular em Configurações para gerar o endereço.{/if}</p>
          </div>
        </div>
        <span class="label">Prévia do telão</span>
        <div class="pv">
          <SlideView slide={null} wallpaper={s.wallpaper} interactive={preview(tab === "countdown" ? "countdown" : tab === "raffle" ? "raffle" : "quiz")} />
        </div>
        {#if it.countdown && tab !== "countdown"}
          <span class="label">Contagem ao vivo</span>
          <div class="pv"><SlideView slide={null} wallpaper={s.wallpaper} interactive={preview("countdown")} /></div>
        {/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .view { height: 100%; box-sizing: border-box; padding: 24px 40px; display: flex; flex-direction: column; gap: 18px; }
  .view > * { flex-shrink: 0; }
  .head { display: flex; justify-content: space-between; align-items: flex-start; }
  h1 { margin: 0 0 6px; font-size: 28px; font-weight: 800; }
  .head p { margin: 0; font-size: 14px; }
  .off { display: flex; align-items: center; gap: 6px; background: color-mix(in srgb, var(--live) 18%, transparent); color: var(--live); }
  .grid { display: grid; grid-template-columns: 420px minmax(0, 1fr) 470px; gap: 24px; align-items: start; }
  .col { display: flex; flex-direction: column; gap: 14px; }
  .label { font-size: 11px; font-weight: 800; letter-spacing: 0.12em; color: var(--dim); text-transform: uppercase; }
  .small { font-size: 12px; }
  /* Ícone e texto à esquerda: o botão padrão centraliza, e cada cartão ficava num lugar. */
  .kind { height: auto; display: flex; align-items: center; justify-content: flex-start; gap: 16px; padding: 20px; border-radius: 14px;
    background: var(--s1); border: 2px solid transparent; text-align: left; white-space: normal; }
  .kind.on { border-color: var(--pr); }
  .ki { width: 48px; height: 48px; border-radius: 12px; display: grid; place-items: center; flex: none; }
  .k-countdown .ki { background: color-mix(in srgb, var(--warn) 16%, transparent); color: var(--warn); }
  .k-quiz .ki { background: color-mix(in srgb, var(--pr) 18%, transparent); color: var(--pr-l); }
  .k-raffle .ki { background: color-mix(in srgb, var(--ok) 16%, transparent); color: var(--ok); }
  .kt { display: flex; flex-direction: column; gap: 3px; }
  .kt b { font-size: 16px; } .kt small { color: var(--mu); font-size: 13px; }
  .kt em { font-style: normal; font-size: 11px; font-weight: 800; color: var(--live); }
  .box { display: flex; flex-direction: column; gap: 10px; padding: 18px; border-radius: 14px; background: var(--s1); }
  .line { display: flex; align-items: center; gap: 10px; font-size: 13px; color: var(--mu); }
  .cdv { display: flex; align-items: center; gap: 4px; }
  .cdv input { width: 64px; height: 32px; }
  .big { margin-left: auto; font-size: 30px; font-weight: 800; color: var(--warn); font-variant-numeric: tabular-nums; }
  .prop { display: flex; align-items: center; justify-content: space-between; gap: 10px; padding-left: 12px; border-radius: 8px; background: var(--s2);
    font-size: 13px; color: var(--mu); }
  .prop input { flex: 1; max-width: 230px; height: 38px; background: none; border: 0; text-align: right; color: var(--tx); font-weight: 600; }
  .btns { display: flex; gap: 8px; }
  .btns button, .pickbtn, .qbtns button { display: inline-flex; align-items: center; justify-content: center; gap: 6px; }
  .chips { display: flex; gap: 8px; }
  .chips button { height: 32px; padding: 0 16px; font-size: 13px; }
  .chips button.on { background: color-mix(in srgb, var(--ok) 20%, transparent); color: var(--ok); }
  textarea { resize: vertical; font: inherit; font-size: 13px; padding: 8px; border-radius: 8px; background: var(--s2); color: var(--tx); border: 1px solid var(--bd); }
  .range { display: flex; align-items: center; gap: 8px; font-size: 13px; }
  .range input { width: 80px; height: 32px; }
  .check { display: flex; align-items: center; gap: 8px; font-size: 13px; color: var(--mu); }
  .pickbtn { height: 46px; background: var(--warn); color: #1a1200; font-weight: 700; }
  .quiz { padding: 22px 24px; border-radius: 14px; background: var(--s1); min-height: 600px; }
  .qhead { display: flex; justify-content: space-between; align-items: flex-start; gap: 12px; }
  h2 { margin: 0 0 4px; font-size: 20px; }
  .qt { flex: 1; font-size: 18px; font-weight: 700; height: 40px; }
  .secs { display: flex; align-items: center; gap: 6px; font-size: 13px; color: var(--mu); }
  .secs input { width: 60px; height: 34px; }
  .live { padding: 4px 10px; border-radius: 999px; font-size: 11px; font-weight: 800; color: var(--live);
    background: color-mix(in srgb, var(--live) 16%, transparent); }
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
  .rank { display: flex; flex-direction: column; gap: 10px; }
  .rank div { display: flex; gap: 16px; font-size: 15px; }
  .rank b { width: 18px; color: var(--warn); } .rank span { flex: 1; } .rank em { font-style: normal; color: var(--mu); }
  .qbtns { margin-top: auto; display: flex; gap: 10px; align-items: center; padding-top: 12px; }
  .qbtns button { height: 48px; padding: 0 20px; }
  .qbtns .primary { flex: 1; max-width: 300px; }
  .qbtns button.on { box-shadow: 0 0 0 2px var(--pr); }
  .grow { flex: 1; }
  .ghost { background: none; color: var(--mu); }
  .sm { height: 32px; font-size: 12px; }
  .qlist { display: flex; flex-direction: column; gap: 12px; max-height: 560px; overflow-y: auto; padding-right: 4px; }
  .qedit { display: flex; flex-direction: column; gap: 8px; padding: 12px; border-radius: 12px; background: var(--s2); }
  .qn { display: flex; align-items: center; gap: 10px; }
  .qn input { flex: 1; height: 38px; font-weight: 600; }
  .icon { width: 32px; height: 32px; padding: 0; display: grid; place-items: center; background: none; color: var(--mu); }
  .qo { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
  .opt { display: flex; align-items: center; gap: 8px; padding: 4px 8px; border-radius: 8px; background: var(--s1); }
  .opt b { font-size: 12px; width: 20px; height: 20px; border-radius: 5px; display: grid; place-items: center; color: #fff; }
  .o0 b { background: #e5484d; } .o1 b { background: #3e63dd; } .o2 b { background: #f5a524; } .o3 b { background: #30a46c; }
  .opt input:not([type="radio"]) { flex: 1; min-width: 0; height: 32px; background: none; border: 0; }
  .add { align-self: flex-start; display: flex; align-items: center; gap: 6px; height: 34px; font-size: 13px; }
  .side { padding: 22px; border-radius: 14px; background: var(--s1); }
  .join { display: flex; gap: 18px; align-items: center; }
  .join b { display: block; font-size: 15px; margin-bottom: 4px; }
  .join code { display: block; font-size: 13px; color: var(--pr-l); margin-bottom: 6px; word-break: break-all; }
  .qr { width: 170px; height: 170px; flex: none; background: #fff; border-radius: 12px; padding: 6px; box-sizing: border-box; }
  .qr.empty { background: var(--s2); display: grid; place-items: center; color: var(--dim); }
  .qr :global(svg) { width: 100%; height: 100%; display: block; }
  .pv { border-radius: 12px; overflow: hidden; }
</style>
