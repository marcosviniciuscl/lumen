<script lang="ts">
  // Ajustes avançados (prancha 13b): a configuração inteira em texto,
  // exportar, restaurar padrões e um teste rápido de telas e rede.
  import { onMount } from "svelte";
  import { api, inTauri, type GeneralSettings, type NetworkInfo } from "../../api";
  import { forProfile, type PerfSettings } from "../../perf";

  let { general = $bindable(), perf = $bindable() }: { general: GeneralSettings; perf: PerfSettings } = $props();
  let mode = $state<"form" | "file">("form");
  let text = $state("");
  let textErr = $state<string | null>(null);
  let net = $state<NetworkInfo | null>(null);
  let monitors = $state<number | null>(null);
  let testing = $state(false);

  const current = () => JSON.stringify({ general: $state.snapshot(general), perf: $state.snapshot(perf) }, null, 2);
  $effect(() => {
    if (mode === "file") {
      text = current();
      textErr = null;
    }
  });

  function applyText() {
    try {
      const v = JSON.parse(text);
      if (v.general) general = { ...general, ...v.general };
      if (v.perf) perf = { ...perf, ...v.perf, profile: v.perf.profile ?? "custom" };
      textErr = null;
    } catch (e) {
      textErr = "Texto inválido: " + String(e).replace(/^SyntaxError: /, "");
    }
  }

  function exportFile() {
    const blob = new Blob([current()], { type: "application/json" });
    const a = document.createElement("a");
    a.href = URL.createObjectURL(blob);
    a.download = "lumen-config.json";
    a.click();
    URL.revokeObjectURL(a.href);
  }

  function restore() {
    if (!confirm("Voltar desempenho e aparência aos padrões? Nome da igreja, telas e aparelhos continuam.")) return;
    perf = forProfile("balanced");
    general = { ...general, theme: "dark", show_service: false, auto_open_output: true };
  }

  async function test() {
    testing = true;
    try {
      [net, monitors] = await Promise.all([
        api.networkInfo().catch(() => null),
        inTauri ? api.monitors().then((m) => m.length).catch(() => null) : Promise.resolve(null),
      ]);
    } finally {
      testing = false;
    }
  }
  onMount(test);
  const phones = $derived(net ? Object.values(net.connected).reduce((a, b) => a + b, 0) : 0);
</script>

<div class="step">
  <div class="head">
    <div class="seg">
      <button class={{ on: mode === "form" }} onclick={() => (mode = "form")}>Formulário</button>
      <button class={{ on: mode === "file" }} onclick={() => (mode = "file")}>Arquivo (texto)</button>
    </div>
    <span class="grow"></span>
    <button onclick={exportFile}>Exportar</button>
    <button onclick={restore}>Restaurar padrões</button>
  </div>

  {#if mode === "form"}
    <div class="box">
      <b>Diagnóstico</b>
      <div class="diag">
        <span>Controle e telas pela rede</span><span class={net?.running ? "ok" : "bad"}>{net ? (net.running ? `ligado · ${net.base_url ?? ""}` : "desligado") : "—"}</span>
        <span>Aparelhos conectados agora</span><span>{phones}</span>
        <span>Monitores neste computador</span><span>{monitors ?? "—"}</span>
        <span>Decodificação de vídeo por hardware</span><span>{perf.hw_decode ? "ligada" : "desligada"}</span>
        <span>Resolução das saídas</span><span>{perf.output_resolution === "native" ? "igual ao monitor" : perf.output_resolution.slice(1) + "p"}</span>
      </div>
      <button class="sm" onclick={test} disabled={testing}>{testing ? "Testando…" : "Testar telas e rede"}</button>
    </div>
    <p class="muted small">Ajustes finos de desempenho ficam em <b>Desempenho</b>; aparelhos e PIN em <b>Celular</b>.
      Se algo der errado, “Restaurar padrões” volta ao estado de fábrica.</p>
  {:else}
    <p class="muted small">A mesma configuração em texto. Edite e toque em Aplicar; nada é gravado até você Salvar.</p>
    <textarea spellcheck="false" bind:value={text}></textarea>
    {#if textErr}<p class="err">{textErr}</p>{/if}
    <div><button class="primary sm" onclick={applyText}>Aplicar</button></div>
  {/if}
</div>

<style>
  .step { display: flex; flex-direction: column; gap: 16px; }
  .head { display: flex; gap: 10px; align-items: center; }
  .grow { flex: 1; }
  .seg { display: flex; gap: 4px; padding: 4px; border-radius: 10px; background: var(--bg); }
  .seg button { height: 32px; background: transparent; color: var(--mu); }
  .seg button.on { background: var(--s2); color: var(--tx); font-weight: 700; }
  .box { display: flex; flex-direction: column; gap: 14px; padding: 20px; border-radius: 14px; background: var(--bg); align-items: flex-start; }
  .diag { display: grid; grid-template-columns: auto 1fr; gap: 8px 28px; font-size: 14px; }
  .diag span:nth-child(odd) { color: var(--mu); }
  .ok { color: var(--ok); }
  .bad { color: var(--warn); }
  textarea { min-height: 320px; font-family: ui-monospace, monospace; font-size: 13px; line-height: 1.5; }
  .err { margin: 0; color: var(--live); font-size: 13px; }
  .small { font-size: 12px; }
</style>
