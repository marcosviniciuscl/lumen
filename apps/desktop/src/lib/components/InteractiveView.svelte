<script lang="ts">
  // Interativos (prancha 10): contagem regressiva, quiz bíblico com votação
  // pelo celular (QR, sem app) e sorteio. Uma coisa por vez (pedido do usuário; a prancha
  // mostra tudo junto): à esquerda os três cartões, no meio as opções do escolhido e à direita a
  // prévia (no quiz, também o QR e o link público). Abre no que está no telão; sem nada no
  // telão, nenhum vem escolhido.
  import { live } from "../live.svelte";
  import { countdownLeft, fmtClock, type Interactive, type Showing } from "../interactive";
  import { quizLink } from "../quizlink.svelte";
  import { ticker } from "../time.svelte";
  import { untrack } from "svelte";
  import Icon from "./Icon.svelte";
  import SlideView from "./SlideView.svelte";
  import QuizPanel from "./QuizPanel.svelte";

  const s = $derived(live.state);
  const it = $derived(s?.interactive);
  let tab = $state<Showing | null>(live.state?.interactive.showing ?? null);
  // Enquanto a pessoa não escolheu: o estado chegou depois, ou algo foi ao telão por outra tela.
  let chosen = false;
  $effect(() => {
    const w = live.state?.interactive.showing;
    if (!chosen && w && untrack(() => tab) === null) tab = w;
  });
  const choose = (id: Showing) => {
    chosen = true;
    tab = id;
  };
  $effect(() => quizLink.load());
  const clock = ticker(500);
  const KINDS: [Showing, string, string, string][] = [
    ["countdown", "clock", "Contagem regressiva", "Antes do culto, com título e horário"],
    ["quiz", "help", "Quiz bíblico", "Perguntas com votação pelo celular (QR)"],
    ["raffle", "gift", "Sorteio", "Nomes ou números"],
  ];
  /** Selo do cartão que está no telão (a contagem diz quanto falta). */
  function onAir(id: Showing) {
    if (it?.showing !== id) return "";
    return id === "countdown" && it.countdown ? `no telão · ${fmtClock(countdownLeft(it.countdown, clock.now))}` : "no telão";
  }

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
    <div class={["grid", { "g-none": !tab }]}>
      <div class="col">
        {#each KINDS as [id, icon, title, sub]}
          <button class={["kind", `k-${id}`, { on: tab === id }]} onclick={() => choose(id)}>
            <span class="ki"><Icon name={icon} size={22} /></span>
            <span class="kt"><b>{title}</b><small>{sub}</small>{#if onAir(id)}<em>{onAir(id)}</em>{/if}</span>
          </button>
        {/each}
      </div>

      {#if !tab}
        <div class="pick-hint">
          <Icon name="play" size={22} />
          <b>Escolha contagem, quiz ou sorteio</b>
          <p class="muted">As opções de cada um aparecem aqui.</p>
        </div>
      {:else if tab === "countdown"}
        <div class="col">
          <div class="box">
            <span class="label">Contagem regressiva</span>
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
        </div>
      {:else if tab === "raffle"}
        <div class="col">
          <div class="box">
            <span class="label">Sorteio</span>
            <div class="chips">
              <button class={{ on: rMode === "names" }} onclick={() => (rMode = "names")}>Nomes</button>
              <button class={{ on: rMode === "numbers" }} onclick={() => (rMode = "numbers")}>Números</button>
            </div>
            {#if rMode === "names"}
              <textarea rows="8" bind:value={names} placeholder="Um nome por linha"></textarea>
              <span class="muted small">{names.split(/\n|,/).filter((x) => x.trim()).length} nomes{it.raffle ? ` · faltam ${it.raffle.pool.length}` : ""}</span>
            {:else}
              <div class="range">De <input type="number" bind:value={from} /> até <input type="number" bind:value={to} /></div>
            {/if}
            <label class="check"><input type="checkbox" bind:checked={remove} /> Remover sorteado da lista</label>
            {#if it.raffle?.picked.length}<span class="muted small">Sorteados: {it.raffle.picked.join(", ")}</span>{/if}
            <button class="pickbtn" onclick={pick}><Icon name="gift" size={16} /> Sortear agora</button>
          </div>
        </div>
      {:else}
        <div class="col quiz">
          <QuizPanel {it} />
        </div>
      {/if}

      {#if tab}
        <div class="col side">
          {#if tab === "quiz"}
            <span class="label">Participação pelo celular</span>
            <div class="join">
              {#if quizLink.qr}<span class="qr">{@html quizLink.qr}</span>{:else}<span class="qr empty"><Icon name="wifi" size={28} /></span>{/if}
              <div>
                <b>Aponte a câmera{quizLink.url ? " ou abra" : ""}</b>
                {#if quizLink.url}<code>{quizLink.url}</code>{/if}
                <p class="muted small">
                  {#if quizLink.tunnel.state === "on"}Sem app e de qualquer lugar com internet: é o link público.
                  {:else if quizLink.preparing}Criando o link público: o QR aparece em alguns segundos.
                  {:else}Sem app: funciona no navegador do celular, na mesma rede Wi-Fi.
                    {#if !quizLink.url}Ligue o controle pelo celular em Configurações para gerar o endereço.{/if}{/if}</p>
              </div>
            </div>
            <div class="pub">
              <div class="pubh"><Icon name="globe" size={18} /><b>Link público</b>{#if quizLink.tunnel.state === "on"}<em>ligado</em>{/if}</div>
              <p class="muted small">
                {live.general?.quiz_public === false
                  ? "O quiz está só na rede local (Configurações › Geral). Ligue aqui para quem está no 4G."
                  : "Liga sozinho ao começar o quiz, para quem está no 4G ou em outro Wi-Fi. O endereço muda a cada vez que liga."}
                Pela internet só abre a página do quiz.</p>
              {#if quizLink.tunnel.state === "error"}<p class="err small">{quizLink.tunnel.error}</p>{/if}
              <button class={{ on: quizLink.tunnel.state === "on" }} disabled={quizLink.tunnel.state === "starting"}
                onclick={() => quizLink.setTunnel(quizLink.tunnel.state !== "on")}>
                <Icon name="globe" size={15} />
                {quizLink.tunnel.state === "starting" ? "Criando o link…" : quizLink.tunnel.state === "on" ? "Desligar o link público" : "Criar link público"}
              </button>
            </div>
          {/if}
          <span class="label">Prévia do telão</span>
          <div class="pv">
            <SlideView slide={null} wallpaper={s.wallpaper} interactive={preview(tab)} />
          </div>
        </div>
      {/if}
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
  .grid.g-none { grid-template-columns: 420px minmax(0, 1fr); }
  /* Nada escolhido: o recado ocupa o lugar das opções. */
  .pick-hint { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 8px; min-height: 320px;
    padding: 24px; border-radius: 14px; border: 2px dashed var(--bd); color: var(--mu); text-align: center; }
  .pick-hint b { font-size: 17px; color: var(--tx); }
  .pick-hint p { margin: 0; font-size: 14px; }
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
  .btns button, .pickbtn { display: inline-flex; align-items: center; justify-content: center; gap: 6px; }
  .chips { display: flex; gap: 8px; }
  .chips button { height: 32px; padding: 0 16px; font-size: 13px; }
  .chips button.on { background: color-mix(in srgb, var(--ok) 20%, transparent); color: var(--ok); }
  textarea { resize: vertical; font: inherit; font-size: 13px; padding: 8px; border-radius: 8px; background: var(--s2); color: var(--tx); border: 1px solid var(--bd); }
  .range { display: flex; align-items: center; gap: 8px; font-size: 13px; }
  .range input { width: 80px; height: 32px; }
  .check { display: flex; align-items: center; gap: 8px; font-size: 13px; color: var(--mu); }
  .pickbtn { height: 46px; background: var(--warn); color: #1a1200; font-weight: 700; }
  .quiz { padding: 22px 24px; border-radius: 14px; background: var(--s1); min-height: 600px; }
  .side { padding: 22px; border-radius: 14px; background: var(--s1); }
  .join { display: flex; gap: 18px; align-items: center; }
  .join b { display: block; font-size: 15px; margin-bottom: 4px; }
  .join code { display: block; font-size: 13px; color: var(--pr-l); margin-bottom: 6px; word-break: break-all; }
  .qr { width: 170px; height: 170px; flex: none; background: #fff; border-radius: 12px; padding: 6px; box-sizing: border-box; }
  .qr.empty { background: var(--s2); display: grid; place-items: center; color: var(--dim); }
  .qr :global(svg) { width: 100%; height: 100%; display: block; }
  .pv { border-radius: 12px; overflow: hidden; }
  .pub { display: flex; flex-direction: column; gap: 8px; padding: 14px; border-radius: 12px; background: var(--s2); }
  .pubh { display: flex; align-items: center; gap: 8px; font-size: 15px; }
  .pubh em { margin-left: auto; font-style: normal; font-size: 11px; font-weight: 800; color: var(--ok); text-transform: uppercase; }
  .pub p { margin: 0; }
  .pub .err { color: var(--live); }
  .pub button { display: inline-flex; align-items: center; justify-content: center; gap: 6px; height: 40px; }
  .pub button.on { background: color-mix(in srgb, var(--live) 16%, transparent); color: var(--live); }
</style>
