<script lang="ts">
  // Transição, cronômetro e recado da pregação, aviso rápido na tela.
  // Usado no painel da direita e na tela Ao vivo.
  import { live } from "../live.svelte";
  import { timerElapsed } from "../api";
  import { clockDur, ticker } from "../time.svelte";
  import Icon from "./Icon.svelte";
  import Select from "./Select.svelte";

  const s = $derived(live.state);

  // Retornos: cronômetro da pregação e recado ao pregador.
  const clock = ticker(1000);
  const preach = $derived(s ? timerElapsed(s.stage.preach, clock.now) : 0);
  let stageText = $state("");
  function sendStage() {
    if (s?.stage.message && !stageText.trim()) live.send({ type: "clear_stage_message" });
    else if (stageText.trim()) {
      live.send({ type: "stage_message", text: stageText });
      stageText = "";
    }
  }

  let alertText = $state("");
  function sendAlert() {
    if (s?.alert) live.send({ type: "hide_alert" });
    else if (alertText.trim()) live.send({ type: "show_alert", text: alertText });
  }
</script>

{#if s}
  <div class="lt-section">
    <span class="label">Transição</span>
    {#if !live.perf.transitions}
      <span class="muted lt-small">Desligada pelo modo de desempenho: as trocas são em corte seco.</span>
    {/if}
    <div class="lt-seg">
      <button class={{ on: s.transition === "cut" }} onclick={() => live.send({ type: "set_transition", transition: "cut", ms: s.transition_ms })}>Corte</button>
      <button class={{ on: s.transition === "fade" }} disabled={!live.perf.transitions} onclick={() => live.send({ type: "set_transition", transition: "fade", ms: s.transition_ms })}>Fade</button>
      <Select title="Duração da transição" value={s.transition_ms} onchange={(v) => live.send({ type: "set_transition", transition: s.transition, ms: v })}
        options={[150, 300, 500, 800, 1200].map((ms) => ({ value: ms, label: `${ms} ms` }))} />
    </div>
  </div>

  <div class="lt-section">
    <span class="label">Retornos · pregação</span>
    <div class="lt-preach">
      <span class={["lt-pt", { run: s.stage.preach.running, over: !!s.stage.preach.goal_ms && preach > s.stage.preach.goal_ms }]}>{clockDur(preach)}</span>
      <button class="icon" title={s.stage.preach.running ? "Pausar" : "Iniciar"}
        onclick={() => live.send({ type: s.stage.preach.running ? "preach_pause" : "preach_start" })}>
        <Icon name={s.stage.preach.running ? "pause" : "play"} size={15} />
      </button>
      <button class="icon" title="Zerar" onclick={() => live.send({ type: "preach_reset" })}><Icon name="restart" size={15} /></button>
      <Select title="Meta da pregação" value={s.stage.preach.goal_ms / 60000} onchange={(v) => live.send({ type: "set_preach_goal", minutes: v })}
        options={[{ value: 0, label: "sem meta" }, ...[20, 25, 30, 35, 40, 45, 50, 60, 75, 90].map((m) => ({ value: m, label: `meta ${m} min` }))]} />
    </div>
    <div class="lt-row">
      <input bind:value={stageText} placeholder={s.stage.message ? `Na tela: ${s.stage.message.text}` : "Recado ao pregador (só nos retornos)"}
        onkeydown={(e) => e.key === "Enter" && sendStage()} />
      <button class={s.stage.message && !stageText.trim() ? "live" : ""} onclick={sendStage}>
        {s.stage.message && !stageText.trim() ? "Apagar" : "Enviar"}
      </button>
    </div>
  </div>

  <div class="lt-section">
    <span class="label">Aviso rápido na tela</span>
    <div class="lt-row">
      <input bind:value={alertText} placeholder="Ex.: Mãe do Pedro, comparecer ao berçário"
        onkeydown={(e) => e.key === "Enter" && sendAlert()} disabled={!!s.alert} />
      <button class={s.alert ? "live" : "warn"} onclick={sendAlert}>{s.alert ? "Remover" : "Exibir"}</button>
    </div>
  </div>
{/if}

<style>
  .lt-section { display: flex; flex-direction: column; gap: 10px; padding-top: 12px; border-top: 1px solid var(--bd); flex-shrink: 0; }
  .lt-small { font-size: 12px; font-weight: 600; }
  .lt-seg { display: flex; gap: 6px; }
  .lt-seg button { flex: 1; color: var(--mu); }
  .lt-seg button.on { color: var(--pr-l); background: color-mix(in srgb, var(--pr) 20%, transparent); box-shadow: inset 0 0 0 1px var(--pr); }
  .lt-preach { display: flex; align-items: center; gap: 6px; }
  .lt-pt { font-size: 22px; font-weight: 800; font-variant-numeric: tabular-nums; min-width: 84px; color: var(--mu); }
  .lt-pt.run { color: var(--ok); }
  .lt-pt.over { color: var(--live); }
  .lt-preach :global(.ui-select) { margin-left: auto; width: auto; }
  .lt-row { display: flex; gap: 8px; }
  .lt-row input { flex: 1; min-width: 0; height: 40px; }
  .lt-row button { height: 40px; min-width: 92px; }
</style>
