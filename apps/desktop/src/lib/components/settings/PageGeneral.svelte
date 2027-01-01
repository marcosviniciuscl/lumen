<script lang="ts">
  import { modules, useScenes } from "../../modules.svelte";
  // Geral: nome da igreja e deste computador, o que acontece ao abrir.
  import { onMount } from "svelte";
  import { api, inTauri, onAutostart } from "../../api";
  import { launcher, mb } from "../../launcher.svelte";
  import { live } from "../../live.svelte";
  import { DEFAULT_GENERAL } from "../../settings";
  import Card from "./Card.svelte";
  import PageHead from "./PageHead.svelte";
  import Row from "./Row.svelte";
  import Seg from "./Seg.svelte";

  let { onwizard }: { onwizard: () => void } = $props();
  const g = $derived(live.general!);
  // No Windows o telão só esconde o mouse (não há a barreira): a opção não faria nada.
  const onWindows = /Windows/.test(navigator.userAgent);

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
  // Instalado pelo launcher (AppImage na pasta pessoal): versão, atualização
  // automática e remover.
  let confirmRemove = $state(false);
  let removing = $state(false);
  let removed = $state(false);
  onMount(() => launcher.init());
  const up = $derived(launcher.info.update);
  const upPct = $derived(up.size > 0 ? Math.min(100, Math.round((up.done / up.size) * 100)) : 0);
  const checkedAt = $derived(
    up.checked_ms ? new Date(up.checked_ms).toLocaleString("pt-BR", { day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit" }) : "",
  );
  const upText = $derived.by(() => {
    switch (up.state) {
      case "checking":
        return "Procurando…";
      case "latest":
        return `Você está na versão mais nova.${checkedAt ? ` Procurou em ${checkedAt}.` : ""}`;
      case "available":
        return `A versão ${up.version} está disponível (${mb(up.size)}).`;
      case "downloading":
        return `Baixando a versão ${up.version}: ${upPct}% (pode continuar usando).`;
      case "ready":
        return `A versão ${up.version} está pronta: entra quando o Lumen abrir de novo.`;
      case "failed":
        return up.message || "Não deu para procurar.";
      case "off":
        return "Esta versão não procura atualizações sozinha.";
      default:
        return "Procura ao abrir o Lumen e a cada 6 horas. Nada é baixado sem você aceitar.";
    }
  });
  const run = (f: () => Promise<void>) => f().catch((e) => live.showError(String(e)));

  async function uninstall() {
    removing = true;
    try {
      await api.launcherUninstall();
      removed = true;
      autostart = await api.autostartEnabled().catch(() => false);
    } catch (e) {
      live.showError(String(e));
    } finally {
      removing = false;
      confirmRemove = false;
    }
  }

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

  <Card title="Ao usar" onrestore={() => { g.show_service = DEFAULT_GENERAL.show_service; g.status_bar = DEFAULT_GENERAL.status_bar; g.auto_open_output = DEFAULT_GENERAL.auto_open_output; g.keep_mouse_out = DEFAULT_GENERAL.keep_mouse_out; g.close_to_tray = DEFAULT_GENERAL.close_to_tray; g.keep_screen_on = DEFAULT_GENERAL.keep_screen_on; g.keep_awake = DEFAULT_GENERAL.keep_awake; g.countdown_auto_off = DEFAULT_GENERAL.countdown_auto_off; g.quiz_public = DEFAULT_GENERAL.quiz_public; }}>
    <Row label="Mostrar a ordem do culto" changed={g.show_service !== DEFAULT_GENERAL.show_service}
      hint="Coluna com a lista do culto montada antes. Desligada, você projeta direto das músicas, da Bíblia e da mídia.">
      <input type="checkbox" class="switch" bind:checked={g.show_service} />
    </Row>
    <Row label="Usar cenas" changed={modules.on("scenes")}
      hint="Monta o telão com câmera, projeção e nome, e mostra a tela Cenas aqui e no celular. Ao ligar, o som do computador também passa a sair pelo Lumen (a chave fica na tela Som). Desligado, o telão mostra só o que você projeta.">
      <input type="checkbox" class="switch" checked={modules.on("scenes")} onchange={(e) => useScenes(e.currentTarget.checked)} />
    </Row>
    <Row label="Barra de status" changed={g.status_bar !== DEFAULT_GENERAL.status_bar}
      hint="Faixa embaixo da janela: telões, som, celulares, processador, bateria e hora.">
      <input type="checkbox" class="switch" bind:checked={g.status_bar} />
    </Row>
    <Row label="Abrir o telão sozinho ao iniciar" changed={g.auto_open_output !== DEFAULT_GENERAL.auto_open_output}
      hint="Quando o Lumen abrir e o monitor do telão estiver ligado.">
      <input type="checkbox" class="switch" bind:checked={g.auto_open_output} />
    </Row>
    {#if !onWindows}
      <Row label="Manter o mouse fora do telão" changed={g.keep_mouse_out !== DEFAULT_GENERAL.keep_mouse_out}
        hint="Com o telão aberto no projetor, o mouse para na borda da sua tela. Desligado, ele passa para lá, mas continua escondido em cima do telão.">
        <input type="checkbox" class="switch" bind:checked={g.keep_mouse_out} />
      </Row>
    {/if}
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
    <Row label="Não deixar a tela apagar" changed={g.keep_screen_on !== DEFAULT_GENERAL.keep_screen_on}
      hint="Com o Lumen aberto, a tela deste computador não escurece sozinha quando ninguém mexe.">
      <input type="checkbox" class="switch" bind:checked={g.keep_screen_on} />
    </Row>
    <Row label="Não deixar o computador suspender ou hibernar" changed={g.keep_awake !== DEFAULT_GENERAL.keep_awake}
      hint="Com o Lumen aberto, o computador não dorme sozinho. Fechar a tampa do notebook continua suspendendo.">
      <input type="checkbox" class="switch" bind:checked={g.keep_awake} />
    </Row>
    <Row label="Tirar a contagem do telão quando zerar" changed={g.countdown_auto_off !== DEFAULT_GENERAL.countdown_auto_off}
      hint="10 segundos depois de chegar a 00:00, a contagem sai sozinha e o telão volta ao que estava embaixo.">
      <input type="checkbox" class="switch" bind:checked={g.countdown_auto_off} />
    </Row>
    <Row label="Entrada no quiz" changed={g.quiz_public !== DEFAULT_GENERAL.quiz_public} stack
      hint="Pela internet, o Lumen cria um link público ao começar o quiz: entra quem está no 4G ou em qualquer Wi-Fi. Só na rede local, entra só quem está no mesmo Wi-Fi deste computador.">
      <Seg value={g.quiz_public ? "internet" : "local"} onchange={(v) => (g.quiz_public = v === "internet")}
        options={[{ value: "internet", label: "Pela internet" }, { value: "local", label: "Só na rede local" }]} />
    </Row>
    <Row label="Refazer o assistente inicial" hint="Escolhe de novo o telão, o desempenho e o celular, passo a passo." advanced>
      <button onclick={onwizard}>Abrir assistente</button>
    </Row>
  </Card>

  {#if launcher.info.install.state === "installed" || removed}
    <Card title="Programa">
      {#if removed}
        <p class="gnote">Removido. Quando você fechar, o Lumen some do menu de aplicativos. Músicas, cultos e configurações ficaram guardados.</p>
      {:else}
        <Row label={`Lumen ${launcher.info.install.installed}`} hint={upText} stack>
          <div class="gupd">
            {#if up.state === "available" || (up.state === "failed" && up.size > 0)}
              <button class="primary" onclick={() => run(api.launcherDownload)}>Baixar a versão {up.version}</button>
            {:else if up.state === "ready"}
              <button class="primary" onclick={() => run(api.launcherRestart)}>Reiniciar agora</button>
            {:else if up.state === "downloading"}
              <div class="gtrack"><i style:width={`${upPct}%`}></i></div>
            {/if}
            {#if up.state !== "off" && up.state !== "downloading"}
              <button disabled={up.state === "checking"} onclick={() => run(api.launcherCheck)}>
                {up.state === "checking" ? "Procurando…" : "Procurar atualização"}
              </button>
            {/if}
          </div>
        </Row>
        {#if up.state !== "off"}
          <Row label="Procurar atualizações sozinho" hint="Só avisa: baixar e instalar continua sendo com você.">
            <input type="checkbox" class="switch" checked={up.auto} onchange={(e) => run(() => api.launcherAuto(e.currentTarget.checked))} />
          </Row>
        {/if}
        <Row label="Instalado neste computador" hint={launcher.info.install.path} stack>
          {#if confirmRemove}
            <div class="gconfirm">
              <span>Tirar o Lumen do computador e do menu?</span>
              <button class="ghost" disabled={removing} onclick={() => (confirmRemove = false)}>Cancelar</button>
              <button class="gdanger" disabled={removing} onclick={uninstall}>{removing ? "Removendo…" : "Remover"}</button>
            </div>
          {:else if navigator.userAgent.includes("Windows")}
            <span class="muted small">Para remover: Configurações do Windows › Aplicativos.</span>
          {:else}
            <button onclick={() => (confirmRemove = true)}>Remover do computador</button>
          {/if}
        </Row>
      {/if}
    </Card>
  {/if}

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
  .gnote { margin: 4px 0; color: var(--mu); font-size: 13.5px; line-height: 1.5; }
  .gconfirm { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .gconfirm span { color: var(--mu); font-size: 13.5px; margin-right: 4px; }
  .gdanger { background: var(--live); color: #fff; }
  .gdanger:hover { background: color-mix(in srgb, var(--live) 85%, #fff); }
  .gupd { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .gtrack { width: 220px; height: 6px; border-radius: 6px; background: var(--s3); overflow: hidden; }
  .gtrack i { display: block; height: 100%; background: linear-gradient(90deg, var(--pr), #ffc66b); transition: width 0.3s; }
</style>
