<script lang="ts">
  // Escolhe o monitor do telão e testa na hora.
  import { onMount } from "svelte";
  import { api, type GeneralSettings, type MonitorInfo } from "../../api";
  import { live } from "../../live.svelte";
  import Icon from "../Icon.svelte";

  let { general = $bindable() }: { general: GeneralSettings } = $props();
  let monitors = $state<MonitorInfo[]>([]);
  let loaded = $state(false);
  let windowed = $state(false);

  onMount(async () => {
    try {
      monitors = await api.monitors();
      // Sugere o primeiro monitor que não é o do operador.
      if (general.output_monitor === null) {
        const other = monitors.find((m) => !m.primary);
        if (other) general.output_monitor = other.name;
      }
    } catch (e) {
      live.showError(String(e));
    } finally {
      loaded = true;
    }
  });

  async function test(m: MonitorInfo) {
    general.output_monitor = m.name;
    try {
      windowed = !(await api.openOutput(m.index));
    } catch (e) {
      live.showError(String(e));
    }
  }
</script>

<div class="step">
  {#if loaded && monitors.length < 2}
    <div class="note">
      <Icon name="monitor" size={20} />
      <span>Só uma tela foi encontrada. Ligue o projetor ou a TV no cabo HDMI e clique em <b>Procurar de novo</b>.
        Você também pode pular e escolher depois no botão <b>Telas</b>.</span>
    </div>
  {/if}

  <div class="list">
    {#each monitors as m}
      <div class={["mon", { on: general.output_monitor === m.name }]}>
        <button class="pick" onclick={() => (general.output_monitor = m.name)}>
          <span class="radio"></span>
          <Icon name="monitor" size={22} />
          <span class="txt">
            <strong>{m.name}</strong>
            <span class="muted">{m.width}×{m.height}{m.primary ? " · tela do operador" : ""}</span>
          </span>
        </button>
        <button onclick={() => test(m)}><Icon name="play" size={12} /> Testar</button>
      </div>
    {/each}
    <div class={["mon", { on: general.output_monitor === null }]}>
      <button class="pick" onclick={() => (general.output_monitor = null)}>
        <span class="radio"></span>
        <Icon name="x" size={22} />
        <span class="txt"><strong>Escolher depois</strong><span class="muted">O telão só abre quando você mandar</span></span>
      </button>
    </div>
  </div>

  {#if windowed}
    <div class="note info">
      <Icon name="monitor" size={20} />
      <span>Essa é a mesma tela onde está o Lumen, então o telão de teste abriu numa <b>janela comum</b> para não cobrir tudo.
        No culto, com o projetor ligado, ele ocupa a tela inteira do projetor. Para fechar: <b>Esc</b> ou duplo clique no telão.</span>
    </div>
  {/if}

  <div class="row">
    <button class="ghost" onclick={async () => (monitors = await api.monitors())}>
      <Icon name="search" size={14} /> Procurar de novo
    </button>
    <button class="ghost" onclick={() => api.closeOutput()}>Fechar telão de teste</button>
  </div>

  <label class="option-row">
    <span class="txt">
      <strong>Abrir o telão sozinho ao iniciar</strong>
      <span>Quando o Lumen abrir e esse monitor estiver ligado</span>
    </span>
    <input type="checkbox" class="switch" bind:checked={general.auto_open_output} disabled={general.output_monitor === null} />
  </label>
</div>

<style>
  .step { display: flex; flex-direction: column; gap: 14px; }
  .note { display: flex; gap: 12px; align-items: flex-start; padding: 14px; border-radius: 12px;
    background: color-mix(in srgb, var(--warn) 12%, transparent); color: var(--tx); line-height: 1.5; }
  .note :global(svg) { color: var(--warn); margin-top: 2px; }
  .note.info { background: color-mix(in srgb, var(--pr) 12%, transparent); }
  .note.info :global(svg) { color: var(--pr); }
  .list { display: flex; flex-direction: column; gap: 8px; }
  .mon { display: flex; align-items: center; gap: 8px; padding-right: 10px; background: var(--s2); border-radius: 12px; border: 2px solid transparent; }
  .mon.on { border-color: var(--pr); }
  .pick { flex: 1; height: auto; justify-content: flex-start; gap: 14px; padding: 14px 16px; background: transparent; text-align: left; }
  .radio { width: 16px; height: 16px; border-radius: 50%; border: 2px solid var(--dim); flex: none; }
  .mon.on .radio { border: 5px solid var(--pr); }
  .txt { display: flex; flex-direction: column; gap: 2px; font-weight: 400; }
  .row { display: flex; gap: 8px; }
</style>
