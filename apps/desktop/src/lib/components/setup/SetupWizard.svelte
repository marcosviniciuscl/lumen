<script lang="ts">
  // Assistente da primeira vez: deixa o Lumen pronto para o culto em poucos passos.
  import { onMount } from "svelte";
  import { api, inTauri, type GeneralSettings } from "../../api";
  import WindowControls from "../WindowControls.svelte";
  import { live } from "../../live.svelte";
  import { PROFILE_INFO, type PerfSettings } from "../../perf";
  import StepChurch from "./StepChurch.svelte";
  import StepPerformance from "./StepPerformance.svelte";
  import StepScreens from "./StepScreens.svelte";
  import StepBible from "./StepBible.svelte";
  import StepPhone from "./StepPhone.svelte";

  let { onclose }: { onclose: () => void } = $props();

  // svelte-ignore state_referenced_locally
  let general = $state<GeneralSettings>({ ...live.general! });
  // svelte-ignore state_referenced_locally
  let perf = $state<PerfSettings>({ ...live.perf });
  let step = $state(0);
  let saving = $state(false);
  let dialog: HTMLDialogElement | undefined = $state();

  const steps = [
    { title: "Boas-vindas", sub: "Como sua igreja e este computador vão aparecer" },
    { title: "Este computador", sub: "O Lumen examinou a máquina e sugere o melhor modo. Computador fraco? Use o Leve." },
    { title: "Telão", sub: "Em qual tela a letra e a Bíblia vão aparecer" },
    { title: "Bíblia", sub: "Instale a versão que a igreja usa" },
    { title: "Celular", sub: "Controle o culto pelo celular Android" },
    { title: "Tudo pronto", sub: "Confira e comece a usar. Tudo pode ser mudado depois em Ajustes." },
  ];
  const last = steps.length - 1;

  onMount(() => dialog?.showModal());

  async function finish() {
    saving = true;
    try {
      await live.saveSettings({ ...$state.snapshot(general), setup_done: true }, $state.snapshot(perf));
      dialog?.close();
      onclose();
    } catch (e) {
      live.showError(String(e));
    } finally {
      saving = false;
    }
  }

  const profileName = $derived(perf.profile === "custom" ? "Personalizado" : PROFILE_INFO[perf.profile].name);
</script>

<dialog bind:this={dialog} oncancel={(e) => e.preventDefault()}>
  {#if inTauri}
    <!-- O assistente cobre a janela (que não tem moldura): arrastar e os botões dela. -->
    <div class="winbar" data-tauri-drag-region="deep"><WindowControls /></div>
  {/if}
  <aside>
    <div class="brand"><img class="logo" src="/logo.svg" alt="" /><strong>Lumen</strong></div>
    <ol>
      {#each steps as s, i}
        <li class={{ on: i === step, done: i < step }}>
          <span class="dot">{#if i < step}✓{:else}{i + 1}{/if}</span>{s.title}
        </li>
      {/each}
    </ol>
  </aside>

  <section>
    <header>
      <span class="label">Etapa {step + 1} de {steps.length}</span>
      <h1>{steps[step].title}</h1>
      <p class="muted">{steps[step].sub}</p>
    </header>

    <div class="body scroll">
      {#if step === 0}
        <StepChurch bind:general />
      {:else if step === 1}
        <StepPerformance bind:perf autoApply={!live.general?.setup_done} />
      {:else if step === 2}
        <StepScreens bind:general />
      {:else if step === 3}
        <StepBible />
      {:else if step === 4}
        <StepPhone bind:general />
      {:else}
        <dl class="summary">
          <dt>Igreja</dt><dd>{general.church_name || "—"}</dd>
          <dt>Computador</dt><dd>{general.computer_name}</dd>
          <dt>Modo</dt><dd>{profileName}</dd>
          <dt>Telão</dt><dd>{general.output_monitor ?? "Escolher depois"}{general.output_monitor && general.auto_open_output ? " · abre sozinho" : ""}</dd>
          <dt>Celular</dt><dd>{general.remote_enabled ? "Permitido na rede local" : "Desligado"}</dd>
        </dl>
        <p class="muted tips">Dicas: <b>→</b> passa o slide, <b>F1</b> esconde o texto, <b>F4</b> deixa a tela preta,
          <b>Ctrl K</b> busca música.</p>
      {/if}
    </div>

    <footer>
      {#if step > 0}<button onclick={() => step--}>Voltar</button>{/if}
      <span class="spacer"></span>
      {#if step === 3 || step === 2}<button class="ghost" onclick={() => step++}>Pular</button>{/if}
      {#if step < last}
        <button class="primary" onclick={() => step++}>Continuar</button>
      {:else}
        <button class="primary" onclick={finish} disabled={saving}>Começar a usar</button>
      {/if}
    </footer>
  </section>
</dialog>

<style>
  dialog {
    width: min(1040px, 94vw); height: min(720px, 92vh); padding: 0; display: flex;
    background: var(--s1); color: var(--tx); border: 1px solid var(--bd); border-radius: 18px; overflow: hidden;
  }
  dialog:not([open]) { display: none; }
  .winbar { position: fixed; top: 0; left: 0; right: 0; height: 48px; padding: 0 12px; display: flex; align-items: center; justify-content: flex-end; }
  dialog::backdrop { background: rgba(5, 6, 10, 0.85); }
  aside { width: 240px; flex: none; background: var(--bg); padding: 24px 18px; }
  .brand { display: flex; align-items: center; gap: 10px; margin-bottom: 32px; font-size: 17px; }
  .logo { width: 34px; height: 34px; flex-shrink: 0; display: block; }
  ol { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 4px; }
  li { display: flex; align-items: center; gap: 12px; padding: 10px; border-radius: 10px; color: var(--dim); font-weight: 600; }
  li.on { background: var(--s2); color: var(--tx); }
  li.done { color: var(--mu); }
  .dot { width: 24px; height: 24px; border-radius: 50%; display: grid; place-items: center; font-size: 12px;
    background: var(--s3); color: var(--mu); flex: none; }
  li.on .dot { background: var(--pr); color: #fff; }
  li.done .dot { background: color-mix(in srgb, var(--ok) 20%, transparent); color: var(--ok); }
  section { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  header { padding: 28px 32px 8px; }
  h1 { margin: 6px 0 4px; font-size: 26px; }
  header p { margin: 0; }
  .body { flex: 1; padding: 18px 32px; }
  footer { display: flex; gap: 10px; padding: 16px 32px; border-top: 1px solid var(--bd); }
  footer button { height: 42px; min-width: 110px; }
  .spacer { flex: 1; }
  .summary { display: grid; grid-template-columns: 140px 1fr; gap: 12px 16px; margin: 0; font-size: 15px; }
  dt { color: var(--mu); }
  dd { margin: 0; font-weight: 600; }
  .tips { margin-top: 28px; line-height: 1.6; }
</style>
