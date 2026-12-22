<script lang="ts">
  // O que o telão mostra durante um interativo (prancha 10): contagem,
  // pergunta do quiz com as alternativas coloridas, ranking ou o sorteado.
  // Desenhado no quadro de 1920×1080 do SlideView.
  import { now as clockNow } from "../clock";
  import { countdownLeft, counts, fmtClock, ranking, type Interactive } from "../interactive";

  let { it, qr = null }: { it: Interactive; qr?: string | null } = $props();

  let now = $state(clockNow());
  $effect(() => {
    const t = setInterval(() => (now = clockNow()), 250);
    return () => clearInterval(t);
  });

  const q = $derived(it.quiz);
  const question = $derived(q ? q.def.questions[q.index] : null);
  const c = $derived(q ? counts(q) : []);
  const total = $derived(c.reduce((a, b) => a + b, 0));
  const left = $derived(q ? Math.max(0, Math.ceil((q.started_ms + q.def.seconds * 1000 - now) / 1000)) : 0);
  const r = $derived(it.raffle);
  // Roleta: por 2,5 s passa nomes rápido antes de parar no sorteado.
  const spinning = $derived(!!r && now - r.at_ms < 2500);
  const spinName = $derived.by(() => {
    if (!r) return "";
    const names = [...r.pool, ...r.picked];
    return names[Math.floor(now / 90) % Math.max(1, names.length)] ?? "";
  });
</script>

<div class="it">
  {#if it.showing === "countdown" && it.countdown}
    <div class="cd">
      <div class="kicker">{it.countdown.title || "O culto começa em"}</div>
      <div class="big">{fmtClock(countdownLeft(it.countdown, now))}</div>
      {#if it.countdown.subtitle}<div class="sub">{it.countdown.subtitle}</div>{/if}
    </div>
  {:else if it.showing === "quiz" && q}
    {#if q.ranking}
      <div class="rank">
        <div class="kicker">Ranking · {q.def.title}</div>
        {#each ranking(q).slice(0, 8) as [name, pts], i}
          <div class={["row", { top: i === 0 }]}><b>{i + 1}</b><span>{name}</span><em>{pts.toLocaleString("pt-BR")} pts</em></div>
        {:else}
          <div class="sub">Ninguém pontuou ainda.</div>
        {/each}
      </div>
    {:else if question}
      <div class="quiz">
        <div class="kicker">Pergunta {q.index + 1}</div>
        {#if !q.reveal}<div class="timer">{left}</div>{/if}
        <div class="qtext">{question.text}</div>
        <div class="opts">
          {#each question.options as o, i}
            <div class={["opt", `o${i}`, { dim: q.reveal && i !== question.correct, right: q.reveal && i === question.correct }]}>
              <span><b>{"ABCD"[i]}</b> {o}</span>
              {#if q.reveal}<em>{total ? Math.round((100 * c[i]) / total) : 0}%</em>{/if}
            </div>
          {/each}
        </div>
        {#if qr && !q.reveal}
          <div class="join"><span class="qr">{@html qr}</span><span>Vote pelo celular<br /><small>{total} {total === 1 ? "resposta" : "respostas"}</small></span></div>
        {/if}
      </div>
    {/if}
  {:else if it.showing === "raffle" && r}
    <div class="raffle">
      <div class="kicker">{spinning ? "Sorteando…" : "Sorteado"}</div>
      <div class={["winner", { spinning }]}>{spinning ? spinName : r.picked[r.picked.length - 1]}</div>
      {#if !spinning && r.picked.length > 1}<div class="sub">Antes: {r.picked.slice(0, -1).slice(-4).join(" · ")}</div>{/if}
    </div>
  {/if}
</div>

<style>
  .it { position: absolute; inset: 0; z-index: 5; color: #fff; font-family: "Inter", system-ui, sans-serif;
    background: radial-gradient(120% 100% at 30% 10%, #2a2366, #12132a 60%, #0b0c16); }
  .kicker { font-size: 34px; font-weight: 800; letter-spacing: 0.24em; text-transform: uppercase; color: #ffb547; }
  .sub { font-size: 40px; color: rgba(255, 255, 255, 0.75); }
  .cd { position: absolute; inset: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 12px;
    background: linear-gradient(170deg, #1b3a4a, #0e1a28); }
  .cd .kicker { color: rgba(255, 255, 255, 0.85); }
  .big { font-size: 330px; font-weight: 900; line-height: 1; font-variant-numeric: tabular-nums; letter-spacing: -0.02em; }
  .quiz { position: absolute; inset: 90px 140px; display: flex; flex-direction: column; align-items: center; }
  .timer { position: absolute; right: 0; top: -20px; width: 110px; height: 110px; border-radius: 50%; background: rgba(255, 255, 255, 0.12);
    display: grid; place-items: center; font-size: 52px; font-weight: 900; }
  .qtext { margin: 26px 0 60px; font-size: 84px; font-weight: 800; text-align: center; line-height: 1.12; max-width: 1500px; }
  .opts { width: 100%; display: grid; grid-template-columns: 1fr 1fr; gap: 28px; }
  .opt { height: 150px; border-radius: 22px; padding: 0 40px; display: flex; align-items: center; justify-content: space-between;
    font-size: 54px; font-weight: 800; transition: opacity 0.4s, transform 0.4s; }
  .opt b { margin-right: 14px; opacity: 0.85; }
  .opt em { font-style: normal; }
  .o0 { background: #e5484d; } .o1 { background: #3e63dd; } .o2 { background: #f5a524; } .o3 { background: #30a46c; }
  .opt.dim { opacity: 0.28; }
  .opt.right { transform: scale(1.04); box-shadow: 0 0 0 8px #fff; }
  .join { position: absolute; left: 0; bottom: -40px; display: flex; align-items: center; gap: 22px; font-size: 36px; font-weight: 700; }
  .join small { font-size: 28px; font-weight: 500; color: rgba(255, 255, 255, 0.7); }
  .qr { width: 170px; height: 170px; background: #fff; border-radius: 16px; padding: 6px; box-sizing: border-box; display: block; }
  .qr :global(svg) { width: 100%; height: 100%; display: block; }
  .rank { position: absolute; inset: 110px 360px; display: flex; flex-direction: column; gap: 18px; }
  .rank .kicker { margin-bottom: 20px; text-align: center; }
  .row { display: flex; align-items: center; gap: 30px; padding: 18px 34px; border-radius: 18px; background: rgba(255, 255, 255, 0.08);
    font-size: 50px; font-weight: 700; }
  .row b { width: 60px; color: #ffb547; }
  .row span { flex: 1; }
  .row em { font-style: normal; color: rgba(255, 255, 255, 0.8); }
  .row.top { background: rgba(255, 181, 71, 0.22); }
  .raffle { position: absolute; inset: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 30px; }
  .winner { font-size: 170px; font-weight: 900; text-align: center; padding: 0 80px; line-height: 1.05; }
  .winner.spinning { color: rgba(255, 255, 255, 0.7); }
  .winner:not(.spinning) { animation: pop 0.6s cubic-bezier(0.2, 1.4, 0.4, 1); }
  @keyframes pop { from { transform: scale(0.6); opacity: 0; } }
</style>
