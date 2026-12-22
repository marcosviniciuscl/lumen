<script lang="ts">
  // Interativo no ar (prancha 16d): contagem (±1 min, Pausar, Recomeçar),
  // quiz (votos, Revelar resposta, Próxima pergunta) e sorteio (Sortear de novo).
  import { live } from "../../live.svelte";
  import { countdownLeft, counts, fmtClock, ranking, type Showing } from "../../interactive";
  import { ticker } from "../../time.svelte";
  import Icon from "../Icon.svelte";

  let { what }: { what: Showing } = $props();

  const it = $derived(live.state!.interactive);
  const clock = ticker(250);

  // ---- Contagem ----
  const cd = $derived(it.countdown);
  const left = $derived(cd ? countdownLeft(cd, clock.now) : 0);
  const paused = $derived(cd?.paused_left_ms != null);
  const total = $derived(cd ? Math.max(cd.total_ms ?? 0, left) : 0);
  const done = $derived(total > 0 ? Math.min(100, ((total - left) / total) * 100) : 0);
  const restart = () =>
    cd && live.send({ type: "countdown_start", seconds: Math.round((cd.total_ms || left) / 1000), title: cd.title, subtitle: cd.subtitle });

  // ---- Quiz ----
  const q = $derived(it.quiz);
  const question = $derived(q ? q.def.questions[q.index] : null);
  const votes = $derived(q ? counts(q) : []);
  const voters = $derived(Math.max(1, votes.reduce((a, b) => a + b, 0)));
  const last = $derived(!!q && q.index + 1 >= q.def.questions.length);

  // ---- Sorteio ----
  const r = $derived(it.raffle);
  const picked = $derived(r?.picked[r.picked.length - 1] ?? "");
  // Roleta do telão: nos primeiros 2,5 s o número ainda está girando.
  const spinning = $derived(!!r && clock.now - r.at_ms < 2500);
</script>

<div class="lx">
  {#if what === "countdown" && cd}
    <div class="lx-cd">
      <div class={["lx-big", { paused }]}>{fmtClock(left)}</div>
      <div class="lx-bar"><i style:width={`${done}%`}></i></div>
      <div class="lx-row">
        <button class="lx-b" onclick={() => live.send({ type: "countdown_add", seconds: -60 })} disabled={left <= 0}>−1 min</button>
        <button class="lx-b lx-main primary" onclick={() => live.send({ type: "countdown_pause", paused: !paused })} disabled={left <= 0 && !paused}>
          <Icon name={paused ? "play" : "pause"} size={18} /> {paused ? "Continuar" : "Pausar"}
        </button>
        <button class="lx-b" onclick={() => live.send({ type: "countdown_add", seconds: 60 })}>+1 min</button>
      </div>
      <button class="lx-sec" onclick={restart}><Icon name="restart" size={15} /> Recomeçar</button>
    </div>
  {:else if what === "quiz" && q}
    {#if q.ranking}
      <div class="lx-quiz">
        <h2>Ranking</h2>
        {#each ranking(q).slice(0, 8) as [name, pts], i}
          <div class="lx-opt"><b>{i + 1}</b><span>{name}</span><em>{pts.toLocaleString("pt-BR")} pts</em></div>
        {:else}
          <p class="lx-note">Ninguém pontuou ainda.</p>
        {/each}
        <div class="lx-act">
          <button onclick={() => live.send({ type: "quiz_ranking", on: false })}>Voltar à pergunta</button>
        </div>
      </div>
    {:else if question}
      <div class="lx-quiz">
        <h2>{question.text}</h2>
        {#each question.options as o, i}
          <div class={["lx-opt", { right: q.reveal && i === question.correct, wrong: q.reveal && i !== question.correct }]}>
            <i style:width={`${(votes[i] / voters) * 100}%`}></i>
            <b>{"ABCD"[i]}</b><span>{o}</span><em>{votes[i]} {votes[i] === 1 ? "voto" : "votos"}</em>
          </div>
        {/each}
        <div class="lx-act">
          <button class="primary" onclick={() => live.send({ type: "quiz_reveal" })} disabled={q.reveal}>
            <Icon name="eye" size={15} /> {q.reveal ? "Resposta revelada" : "Revelar resposta"}
          </button>
          <button onclick={() => live.send({ type: "quiz_next" })}>{last ? "Ver o ranking" : "Próxima pergunta"}</button>
        </div>
      </div>
    {/if}
  {:else if what === "raffle" && r}
    <div class="lx-raffle">
      <div class={["lx-big", "lx-pick", { spin: spinning }]}>{spinning ? "…" : picked || "—"}</div>
      {#if r.picked.length > 1}<p class="lx-note">Já saíram: {r.picked.join(" · ")}</p>{/if}
      <button class="lx-b lx-main lx-wide primary" disabled={!r.pool.length} onclick={() => live.send({ type: "raffle_pick", pool: [], remove: true })}>
        {r.pool.length ? "Sortear de novo" : "Todos já saíram"}
      </button>
    </div>
  {/if}
</div>

<style>
  .lx { flex: 1; min-height: 0; overflow-y: auto; display: grid; place-items: center; background: var(--s1); border-radius: 12px; padding: 24px; }
  .lx-big { font-size: clamp(72px, 12vw, 160px); font-weight: 800; line-height: 1; font-variant-numeric: tabular-nums; letter-spacing: -0.02em; text-align: center; }
  .lx-big.paused { color: var(--mu); }
  .lx-cd, .lx-raffle { width: min(100%, 560px); display: flex; flex-direction: column; align-items: center; gap: 28px; }
  .lx-bar { width: 100%; height: 8px; border-radius: 4px; background: var(--s3); overflow: hidden; }
  .lx-bar i { display: block; height: 100%; border-radius: 4px; background: #ff8a3d; }
  .lx-row { width: 100%; display: grid; grid-template-columns: 1fr 2fr 1fr; gap: 10px; }
  .lx-b { height: 48px; border-radius: 10px; font-size: 14px; font-weight: 600; gap: 8px; }
  .lx-main { font-size: 15px; font-weight: 700; }
  .lx-wide { width: min(100%, 300px); }
  .lx-sec { height: 40px; padding: 0 18px; gap: 8px; }
  .lx-pick { font-size: clamp(64px, 10vw, 140px); word-break: break-word; }
  .lx-pick.spin { color: var(--mu); }
  .lx-note { margin: 0; color: var(--mu); font-size: 14px; text-align: center; }
  .lx-quiz { width: min(100%, 720px); display: flex; flex-direction: column; gap: 8px; }
  .lx-quiz h2 { margin: 0 0 10px; font-size: 20px; }
  .lx-opt { position: relative; display: flex; align-items: center; gap: 14px; height: 36px; padding: 0 14px; border-radius: 6px; background: var(--s2); overflow: hidden; font-size: 14px; }
  .lx-opt i { position: absolute; left: 0; top: 0; bottom: 0; background: color-mix(in srgb, #ff8a3d 28%, transparent); }
  .lx-opt > :not(i) { position: relative; }
  .lx-opt b { color: #ff8a3d; width: 12px; }
  .lx-opt span { flex: 1; min-width: 0; font-weight: 500; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .lx-opt em { font-style: normal; font-size: 12px; color: var(--mu); }
  .lx-opt.right { box-shadow: inset 0 0 0 1px var(--ok); }
  .lx-opt.right i { background: color-mix(in srgb, var(--ok) 30%, transparent); }
  .lx-opt.right b { color: var(--ok); }
  .lx-opt.wrong { opacity: .55; }
  .lx-act { display: flex; gap: 10px; margin-top: 18px; }
  .lx-act button { height: 40px; min-width: 180px; gap: 8px; }
</style>
