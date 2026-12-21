<script lang="ts">
  import type { GeneralSettings, Theme } from "../../api";
  import { applyTheme } from "../../theme";

  let { general = $bindable() }: { general: GeneralSettings } = $props();

  const themes: { id: Theme; label: string; hint: string }[] = [
    { id: "dark", label: "Escuro", hint: "Melhor em ambiente escuro" },
    { id: "light", label: "Claro", hint: "Melhor em ambiente bem iluminado" },
    { id: "system", label: "Automático", hint: "Segue o tema do computador" },
  ];

  function pick(t: Theme) {
    general.theme = t;
    applyTheme(t); // mostra na hora
  }
</script>

<div class="step">
  <label class="field">
    Nome da igreja
    <input bind:value={general.church_name} placeholder="Ex.: Igreja Batista Esperança" />
    <small>Aparece na tela de logo (F3) e no app do celular.</small>
  </label>
  <label class="field">
    Nome deste computador
    <input bind:value={general.computer_name} placeholder="Ex.: Computador da mesa de som" />
    <small>É assim que o celular encontra este computador na rede.</small>
  </label>

  <div class="field">
    Aparência
    <div class="themes">
      {#each themes as t}
        <button class={["theme", { on: general.theme === t.id }]} onclick={() => pick(t.id)}>
          <span class={["sample", t.id]}>
            <span class="bar"></span><span class="side"></span><span class="main"></span>
          </span>
          <strong>{t.label}</strong>
          <small>{t.hint}</small>
        </button>
      {/each}
    </div>
    <small>Só muda a tela do operador. O telão continua igual.</small>
  </div>

  <label class="sw-row">
    <span>
      Mostrar a ordem do culto
      <small>Coluna com a lista do culto montada antes. Desligada, você projeta direto das músicas, da Bíblia e da mídia
        (dá para abrir a qualquer momento no botão <b>Culto</b> da barra de cima).</small>
    </span>
    <input type="checkbox" class="switch" bind:checked={general.show_service} />
  </label>
</div>

<style>
  .step { display: flex; flex-direction: column; gap: 22px; max-width: 620px; }
  .sw-row { display: flex; align-items: center; justify-content: space-between; gap: 20px; cursor: pointer; }
  .sw-row span { display: flex; flex-direction: column; gap: 4px; font-weight: 600; }
  .sw-row small { color: var(--mu); font-weight: 400; font-size: 12px; line-height: 1.4; }
  .themes { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 12px; }
  .theme {
    height: auto; flex-direction: column; align-items: flex-start; justify-content: flex-start; gap: 4px; padding: 10px 10px 12px;
    background: var(--s2); border: 2px solid transparent; border-radius: 14px; text-align: left; font-weight: 400;
  }
  .theme.on { border-color: var(--pr); }
  .theme strong { color: var(--tx); font-size: 14px; margin-top: 6px; }
  .theme small { color: var(--mu); font-size: 11px; line-height: 1.35; white-space: normal; }
  /* Miniatura da interface em cada tema. */
  .sample {
    width: 100%; aspect-ratio: 16 / 9; border-radius: 8px; overflow: hidden; position: relative;
    display: grid; grid-template-columns: 22% 1fr; grid-template-rows: 16% 1fr;
    box-shadow: inset 0 0 0 1px rgba(127, 127, 127, 0.25);
  }
  .sample .bar { grid-column: 1 / 3; }
  .sample.dark { background: #0b0d12; }
  .sample.dark .bar, .sample.dark .side { background: #12151c; }
  .sample.dark .main { background: #1a1e27; margin: 8%; border-radius: 4px; }
  .sample.light { background: #eef0f5; }
  .sample.light .bar, .sample.light .side { background: #ffffff; }
  .sample.light .main { background: #e6e8ef; margin: 8%; border-radius: 4px; }
  .sample.system { background: linear-gradient(135deg, #0b0d12 50%, #eef0f5 50%); }
  .sample.system .bar, .sample.system .side { background: rgba(127, 127, 127, 0.25); }
  .sample.system .main { margin: 8%; border-radius: 4px; background: rgba(127, 127, 127, 0.3); }
  .sample .main::after {
    content: ""; position: absolute; right: 10%; bottom: 14%; width: 22%; height: 10%;
    border-radius: 3px; background: #7c5cff;
  }
</style>
