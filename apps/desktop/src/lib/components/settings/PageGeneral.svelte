<script lang="ts">
  // Geral: nome da igreja e deste computador, o que acontece ao abrir.
  import { onMount } from "svelte";
  import { api, inTauri, onAutostart } from "../../api";
  import { live } from "../../live.svelte";
  import { DEFAULT_GENERAL } from "../../settings";
  import Card from "./Card.svelte";
  import PageHead from "./PageHead.svelte";
  import Row from "./Row.svelte";
  import Seg from "./Seg.svelte";

  let { onwizard }: { onwizard: () => void } = $props();
  const g = $derived(live.general!);

  // Abrir ao ligar o computador: fica no sistema (atalho de início no Linux,
  // registro no Windows), não no banco.
  let autostart = $state(false);
  let autoBusy = $state(false);
  // Sem lugar para o ícone (GNOME sem a extensão), fechar sai do programa.
  let trayOk = $state(true);
  onMount(() => {
    if (!inTauri) return;
    api.autostartEnabled().then((on) => (autostart = on)).catch(() => {});
    api.trayVisible().then((ok) => (trayOk = ok)).catch(() => {});
    onAutostart((on) => (autostart = on));
  });
  async function toggleAutostart(on: boolean) {
    autoBusy = true;
    try {
      autostart = await api.setAutostart(on);
    } catch (e) {
      live.showError(String(e));
    } finally {
      autoBusy = false;
    }
  }
</script>

<PageHead title="Geral" sub="O nome da igreja, deste computador e o que acontece ao abrir o Lumen." />

<div class="grid">
  <Card title="Igreja">
    <Row label="Nome da igreja" hint="Aparece na tela de logo (F3) e no app do celular." stack>
      <input class="wide" bind:value={g.church_name} placeholder="Ex.: Igreja Batista Esperança" />
    </Row>
    <Row label="Nome deste computador" hint="É assim que o celular encontra este computador na rede." stack>
      <input class="wide" bind:value={g.computer_name} placeholder="Ex.: Computador da mesa de som" />
    </Row>
  </Card>

  <Card title="Ao usar" onrestore={() => { g.show_service = DEFAULT_GENERAL.show_service; g.auto_open_output = DEFAULT_GENERAL.auto_open_output; g.close_to_tray = DEFAULT_GENERAL.close_to_tray; }}>
    <Row label="Mostrar a ordem do culto" changed={g.show_service !== DEFAULT_GENERAL.show_service}
      hint="Coluna com a lista do culto montada antes. Desligada, você projeta direto das músicas, da Bíblia e da mídia.">
      <input type="checkbox" class="switch" bind:checked={g.show_service} />
    </Row>
    <Row label="Abrir o telão sozinho ao iniciar" changed={g.auto_open_output !== DEFAULT_GENERAL.auto_open_output}
      hint="Quando o Lumen abrir e o monitor do telão estiver ligado.">
      <input type="checkbox" class="switch" bind:checked={g.auto_open_output} />
    </Row>
    <Row label="Abrir o Lumen ao ligar o computador" changed={autostart}
      hint={inTauri ? "Linux e Windows. O Lumen abre sozinho quando o computador liga." : "Só no programa instalado (Linux ou Windows)."}>
      <input type="checkbox" class="switch" checked={autostart} disabled={!inTauri || autoBusy}
        onchange={(e) => toggleAutostart(e.currentTarget.checked)} />
    </Row>
    <Row label="Ao fechar a janela" changed={g.close_to_tray !== DEFAULT_GENERAL.close_to_tray}
      hint="Na bandeja, o Lumen continua aberto (com os telões) e volta pelo ícone perto do relógio. No GNOME o ícone precisa da extensão AppIndicator.">
      <Seg value={g.close_to_tray ? "tray" : "quit"} onchange={(v) => (g.close_to_tray = v === "tray")}
        options={[{ value: "quit", label: "Sair do Lumen" }, { value: "tray", label: "Continuar na bandeja" }]} />
    </Row>
    {#if inTauri && !trayOk}
      <p class="gwarn">
        O ícone da bandeja não tem onde aparecer neste computador, então fechar a janela sai do Lumen. No GNOME, instale a
        extensão: <code>sudo apt install gnome-shell-extension-appindicator</code> e entre de novo na sessão.
      </p>
    {/if}
    <Row label="Refazer o assistente inicial" hint="Escolhe de novo o telão, o desempenho e o celular, passo a passo." advanced>
      <button onclick={onwizard}>Abrir assistente</button>
    </Row>
  </Card>
</div>

<style>
  .gwarn { margin: 4px 0 8px; font-size: 12px; line-height: 1.5; color: var(--warn); }
  .gwarn code { font-size: 11px; padding: 1px 5px; border-radius: 5px; background: var(--s2); color: var(--tx); user-select: all; }
  .grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(420px, 1fr)); gap: 22px; align-items: start; }
  .wide { width: 100%; height: 42px !important; font-size: 15px; }
</style>
