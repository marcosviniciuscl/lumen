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
  // Relatório de erro: grava um .txt na pasta de registro, para mandar a quem cuida do Lumen.
  let note = $state("");
  let reporting = $state(false);
  let report = $state<{ path: string; text: string } | null>(null);
  let copied = $state(false);
  async function makeReport() {
    reporting = true;
    copied = false;
    try {
      report = await api.bugReport(note);
    } catch (e) {
      live.showError(String(e));
    } finally {
      reporting = false;
    }
  }
  async function copyReport() {
    if (!report) return;
    try {
      await navigator.clipboard.writeText(report.text);
    } catch {
      // Sem permissão da área de transferência: copia pelo jeito antigo.
      const t = document.createElement("textarea");
      t.value = report.text;
      document.body.append(t);
      t.select();
      document.execCommand("copy");
      t.remove();
    }
    copied = true;
  }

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
    <Row label="Ao fechar a janela" changed={g.close_to_tray !== DEFAULT_GENERAL.close_to_tray} stack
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

  <Card title="Relatar um problema" onrestore={() => (g.debug_mode = DEFAULT_GENERAL.debug_mode)}>
    <Row label="Modo de depuração" changed={g.debug_mode !== DEFAULT_GENERAL.debug_mode}
      hint="Anota tudo o que o Lumen faz: comandos, celulares, telões, câmeras, vídeos e erros da tela. Ligue, repita o problema e gere o relatório. Depois desligue: o registro cresce rápido.">
      <input type="checkbox" class="switch" bind:checked={g.debug_mode} />
    </Row>
    <Row label="Gerar relatório de erro" stack
      hint="Junta o sistema, os monitores, as configurações e o registro num arquivo de texto para enviar. Senhas e o PIN não vão.">
      <div class="dbg-rep">
      <textarea class="dbg-note" rows="3" bind:value={note} maxlength="4000"
        placeholder="O que aconteceu? Ex.: projetei Salmos 23 pelo celular e o telão ficou preto."></textarea>
      {#if !g.debug_mode}
        <p class="gwarn">Com o modo de depuração desligado, o relatório sai com pouco detalhe.</p>
      {/if}
      <div class="rep">
        <button class="primary" disabled={!inTauri || reporting} onclick={makeReport}>{reporting ? "Gerando…" : "Gerar relatório"}</button>
        <button disabled={!inTauri} onclick={() => api.openReportsFolder().catch((e) => live.showError(String(e)))}>Abrir a pasta</button>
        {#if !inTauri}<span class="muted">Só no programa instalado.</span>{/if}
      </div>
      {#if report}
        <div class="rep-done">
          <span>Salvo em <code>{report.path}</code></span>
          <button class="ghost" onclick={copyReport}>{copied ? "Copiado" : "Copiar o texto"}</button>
        </div>
      {/if}
      </div>
    </Row>
  </Card>
</div>

<style>
  .dbg-rep { display: flex; flex-direction: column; gap: 10px; width: 100%; }
  .dbg-note { width: 100%; min-height: 76px; resize: vertical; padding: 10px 12px; border-radius: 10px; font: inherit; font-size: 14px;
    line-height: 1.45; background: var(--bg); border: 1px solid transparent; color: inherit; }
  .dbg-rep .gwarn { margin: 0; }
  .rep { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .rep .muted { font-size: 12px; }
  .rep-done { display: flex; align-items: center; gap: 10px; padding: 10px 12px; border-radius: 10px;
    background: color-mix(in srgb, var(--ok) 10%, transparent); font-size: 12.5px; line-height: 1.4; }
  .rep-done span { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  .rep-done code { font-size: 11.5px; user-select: all; }

  .gwarn { margin: 4px 0 8px; font-size: 12px; line-height: 1.5; color: var(--warn); }
  .gwarn code { font-size: 11px; padding: 1px 5px; border-radius: 5px; background: var(--s2); color: var(--tx); user-select: all; }
  .grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(420px, 1fr)); gap: 22px; align-items: start; }
  .wide { width: 100%; height: 42px !important; font-size: 15px; }
</style>
