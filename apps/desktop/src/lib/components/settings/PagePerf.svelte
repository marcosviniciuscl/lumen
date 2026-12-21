<script lang="ts">
  // Desempenho e rede (prancha 13b): opções para técnicos, em formulário ou
  // no arquivo lumen.toml.
  import { onMount, untrack } from "svelte";
  import { api, inTauri, type NetworkInfo, type Pairing } from "../../api";
  import { live } from "../../live.svelte";
  import { forProfile, PROFILE_INFO, webglRenderer, type PerfSettings, type Profile, type Recommendation } from "../../perf";
  import { DEFAULT_NETWORK } from "../../settings";
  import { apply, parse, stringify, toDoc } from "../../toml";
  import Icon from "../Icon.svelte";
  import Card from "./Card.svelte";
  import PageHead from "./PageHead.svelte";
  import Row from "./Row.svelte";
  import Seg from "./Seg.svelte";
  import { tweakPerf } from "./perf";

  const g = $derived(live.general!);
  const p = $derived(live.perf);
  const base = $derived(forProfile(p.profile === "custom" ? "balanced" : p.profile));
  const pc = (k: keyof PerfSettings) => p[k] !== base[k];

  let mode = $state<"form" | "file">("form");
  let pairing = $state<Pairing | null>(null);
  let ifaces = $state<{ name: string; ip: string }[]>([]);
  let rec = $state<Recommendation | null>(null);
  let scanning = $state(false);
  const loadPairing = () => api.getPairing().then((x) => (pairing = x)).catch(() => {});
  onMount(() => {
    loadPairing();
    api.networkInterfaces().then((l) => (ifaces = l)).catch(() => {});
    const t = setInterval(loadPairing, 5000);
    return () => clearInterval(t);
  });

  async function act(x: Promise<Pairing>) {
    try {
      pairing = await x;
    } catch (e) {
      live.showError(String(e));
    }
  }

  async function scan() {
    scanning = true;
    try {
      rec = await api.detectHardware(webglRenderer());
    } catch {
      rec = null;
    } finally {
      scanning = false;
    }
  }

  function pickProfile(pr: Exclude<Profile, "custom">) {
    // Motor, taxa de quadros e telão nativo não dependem do perfil.
    live.perf = { ...forProfile(pr), native_render: p.native_render, render_backend: p.render_backend, output_fps: p.output_fps };
  }

  function restoreRender() {
    tweakPerf({ hw_decode: base.hw_decode, transitions: base.transitions, text_effects: base.text_effects });
    live.perf = { ...live.perf, render_backend: "auto", output_fps: 0 };
  }
  function restoreNetwork() {
    g.network = { ...DEFAULT_NETWORK };
    if (pairing && !pairing.require) act(api.setPairingRequired(true));
  }
  function restoreAll() {
    if (!confirm("Voltar desempenho, rede e diagnóstico aos padrões de fábrica? Nome da igreja, músicas e aparelhos continuam.")) return;
    live.perf = forProfile("balanced");
    restoreNetwork();
    g.log_level = "normal";
  }

  // Porta: grava só ao sair do campo (cada número no meio reiniciaria o servidor).
  function setPort(v: string) {
    const n = Math.round(Number(v));
    if (n >= 1024 && n <= 65535) g.network = { ...g.network, port: n };
    else live.showError("Porta inválida: use um número de 1024 a 65535.");
  }

  // ---------- Diagnóstico ----------
  let net = $state<NetworkInfo | null>(null);
  let monitors = $state<number | null>(null);
  let testing = $state(false);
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
  const phones = $derived(net ? Object.values(net.connected).reduce((a, b) => a + b, 0) : 0);

  // ---------- Arquivo ----------
  const doc = $derived(toDoc(g, p, pairing?.require ?? true));
  const preview = $derived(stringify(doc, { render: ["backend", "fps", "hw_decode"], network: ["port", "mdns", "require_pin"] }));
  let text = $state("");
  let fileMsg = $state<{ ok: boolean; text: string } | null>(null);
  const fileText = () =>
    "# lumen.toml: as configurações do Lumen em texto.\n# Atalhos, telas e aparelhos ficam nas outras páginas.\n\n" + stringify(doc);
  // O texto nasce ao abrir a aba; depois é de quem está editando.
  $effect(() => {
    if (mode === "file") {
      text = untrack(fileText);
      fileMsg = null;
    }
  });

  function applyText() {
    try {
      const r = apply(parse(text), g, p, pairing?.require ?? true);
      live.general = r.general;
      live.perf = r.perf;
      if (pairing && r.requirePin !== pairing.require) act(api.setPairingRequired(r.requirePin));
      fileMsg = { ok: !r.warnings.length, text: r.warnings.length ? `Aplicado. Ignorado: ${r.warnings.join("; ")}.` : "Aplicado." };
    } catch (e) {
      fileMsg = { ok: false, text: String(e).replace(/^Error: /, "") };
    }
  }

  async function exportFile() {
    const content = stringify(toDoc(g, p, pairing?.require ?? true));
    if (inTauri) {
      try {
        const { save } = await import("@tauri-apps/plugin-dialog");
        const path = await save({ defaultPath: "lumen.toml", filters: [{ name: "Configuração", extensions: ["toml"] }] });
        if (path) {
          await api.saveText(path, content);
          live.showInfo("Configuração exportada.");
        }
      } catch (e) {
        live.showError(String(e));
      }
      return;
    }
    const a = document.createElement("a");
    a.href = URL.createObjectURL(new Blob([content], { type: "text/plain" }));
    a.download = "lumen.toml";
    a.click();
    URL.revokeObjectURL(a.href);
  }

  const ago = (ms: number) => {
    const m = Math.round((Date.now() - ms) / 60000);
    return m < 2 ? "agora" : m < 60 ? `há ${m} min` : m < 1440 ? `há ${Math.round(m / 60)} h` : new Date(ms).toLocaleDateString("pt-BR");
  };
</script>

<PageHead title="Desempenho e rede" sub="Opções para técnicos. Se algo der errado, “Restaurar padrões” volta tudo ao estado de fábrica.">
  {#snippet actions()}
    <button onclick={exportFile}><Icon name="upload" size={16} /> Exportar</button>
    <button onclick={restoreAll}>Restaurar padrões</button>
  {/snippet}
</PageHead>

<div class="tabs">
  <Seg value={mode} onchange={(v) => (mode = v)} options={[{ value: "form", label: "Formulário" }, { value: "file", label: "Arquivo (TOML)" }]} />
</div>

{#if mode === "form"}
<div class="cols">
  <div class="col">
    <Card title="Renderização e vídeo" onrestore={restoreRender}>
      <Row label="Motor gráfico" hint="Automático escolhe o melhor para sua placa. Vale ao abrir o Lumen de novo." advanced
        changed={p.render_backend !== "auto"}>
        <select value={p.render_backend} onchange={(e) => (live.perf = { ...p, render_backend: e.currentTarget.value as PerfSettings["render_backend"] })}>
          <option value="auto">Automático</option>
          <option value="vulkan">Vulkan</option>
          <option value="gl">OpenGL</option>
          <option value="dx12">DirectX 12 (Windows)</option>
        </select>
      </Row>
      <Row label="Taxa de quadros das saídas" hint="Telões HDMI. Menos quadros, menos uso da placa." advanced changed={p.output_fps !== 0}>
        <Seg value={p.output_fps} onchange={(v) => (live.perf = { ...p, output_fps: v })}
          options={[{ value: 30, label: "30" }, { value: 60, label: "60" }, { value: 0, label: "Igual ao monitor" }]} />
      </Row>
      <Row label="Decodificação de vídeo por hardware" hint="Usa a placa de vídeo (VA-API / DXVA / NVDEC)." changed={pc("hw_decode")}>
        <input type="checkbox" class="switch" checked={p.hw_decode} onchange={(e) => tweakPerf({ hw_decode: e.currentTarget.checked })} />
      </Row>
      <Row label="Transição suave entre slides" hint="Desligado: troca em corte seco." changed={pc("transitions")}>
        <input type="checkbox" class="switch" checked={p.transitions} onchange={(e) => tweakPerf({ transitions: e.currentTarget.checked })} />
      </Row>
      <Row label="Sombra e brilho no texto do telão" hint="Desligado, a opção de Texto e slides também fica sem efeito." changed={pc("text_effects")}>
        <input type="checkbox" class="switch" checked={p.text_effects} onchange={(e) => tweakPerf({ text_effects: e.currentTarget.checked })} />
      </Row>
      <Row label="Câmeras ao mesmo tempo" advanced changed={pc("max_cameras")}>
        <select value={p.max_cameras} onchange={(e) => tweakPerf({ max_cameras: Number(e.currentTarget.value) })}>
          {#each [0, 1, 2, 3, 4] as n}<option value={n}>{n === 0 ? "Nenhuma" : n}</option>{/each}
        </select>
      </Row>
      <Row label="Prévia das câmeras" hint="Quadros por segundo no operador e no celular." advanced changed={pc("camera_preview_fps")}>
        <select value={p.camera_preview_fps} onchange={(e) => tweakPerf({ camera_preview_fps: Number(e.currentTarget.value) })}>
          <option value={0}>Desligada</option>
          {#each [1, 5, 15, 30] as n}<option value={n}>{n} por segundo</option>{/each}
        </select>
      </Row>
    </Card>

    <Card title="Rede e controle remoto" onrestore={restoreNetwork}>
      <Row label="Porta do servidor" hint="Usada pelo app Android, navegador e telas Wi-Fi." advanced changed={g.network.port !== DEFAULT_NETWORK.port}>
        <input class="num" type="number" min="1024" max="65535" value={g.network.port} onchange={(e) => setPort(e.currentTarget.value)} />
      </Row>
      <Row label="Descoberta automática (mDNS)" hint="O app encontra o computador sozinho." changed={!g.network.mdns}>
        <input type="checkbox" class="switch" checked={g.network.mdns} onchange={(e) => (g.network = { ...g.network, mdns: e.currentTarget.checked })} />
      </Row>
      <Row label="Exigir PIN para novos aparelhos" changed={pairing ? !pairing.require : false}>
        <input type="checkbox" class="switch" checked={pairing?.require ?? true} disabled={!pairing}
          onchange={(e) => act(api.setPairingRequired(e.currentTarget.checked))} />
      </Row>
      <Row label="Interface de rede" hint="O endereço que vai nos QR codes. Automático serve para quase todos." advanced changed={!!g.network.interface}>
        <select value={g.network.interface ?? ""} onchange={(e) => (g.network = { ...g.network, interface: e.currentTarget.value || null })}>
          <option value="">Automático</option>
          {#each ifaces as i}<option value={i.ip}>{i.name} · {i.ip}</option>{/each}
          {#if g.network.interface && !ifaces.some((i) => i.ip === g.network.interface)}<option value={g.network.interface}>{g.network.interface} (desligada)</option>{/if}
        </select>
      </Row>
    </Card>
    <Card title="Perfil de desempenho">
      <Row label="Perfil de desempenho" hint={p.profile === "custom" ? "Personalizado: você mudou algum recurso." : PROFILE_INFO[p.profile].desc}>
        <Seg value={p.profile === "custom" ? "" : p.profile} onchange={(v) => v && pickProfile(v as Exclude<Profile, "custom">)}
          options={[{ value: "light", label: "Leve" }, { value: "balanced", label: "Equilibrado" }, { value: "full", label: "Completo" }]} />
      </Row>
      <div class="scan">
        {#if rec}
          <span>Este computador: <b>{rec.hardware.threads} núcleos</b>, <b>{rec.hardware.gpu_name || "placa não identificada"}</b>.
            Recomendado: <b>{PROFILE_INFO[rec.profile as Exclude<Profile, "custom">]?.name ?? rec.profile}</b>.</span>
        {:else}
          <span class="muted">O Lumen pode examinar este computador e recomendar um perfil.</span>
        {/if}
        <button class="ghost sm" onclick={scan} disabled={scanning}>{scanning ? "Examinando…" : "Examinar"}</button>
      </div>
    </Card>
  </div>

  <div class="col">
    <Card title="Aparelhos autorizados" count={pairing?.devices.length ?? 0}>
      <div id="cfg-aparelhos-autorizados" class="devices">
        {#each pairing?.devices ?? [] as d (d.token)}
          <div class="dev">
            <Icon name="phone" size={18} />
            <div class="dn"><strong>{d.name}</strong><small>{ago(d.last_ms)}</small></div>
            <button class="remove" onclick={() => confirm(`Tirar a autorização de “${d.name}”? Ele perde o controle na hora.`) && act(api.removeDevice(d.token))}>Remover</button>
          </div>
        {:else}
          <p class="muted small">Nenhum aparelho autorizado.</p>
        {/each}
      </div>
    </Card>

    <Card title="Diagnóstico">
      <Row label="Nível de log" hint="Detalhado ajuda a achar problemas, mas o arquivo cresce mais rápido." advanced changed={g.log_level !== "normal"}>
        <Seg value={g.log_level} onchange={(v) => (g.log_level = v)}
          options={[{ value: "errors", label: "Erros" }, { value: "normal", label: "Normal" }, { value: "verbose", label: "Detalhado" }]} />
      </Row>
      <div class="btns">
        {#if inTauri}<button onclick={() => api.openLogsFolder().catch((e) => live.showError(String(e)))}>Abrir pasta de logs</button>{/if}
        <button onclick={test} disabled={testing}><Icon name="activity" size={16} /> {testing ? "Testando…" : "Testar telas e rede"}</button>
      </div>
      {#if net || monitors !== null}
        <div class="diag">
          <span>Controle e telas pela rede</span><span class={net?.running ? "ok" : "bad"}>{net ? (net.running ? `ligado · ${net.base_url ?? ""}` : "desligado") : "—"}</span>
          <span>Aparelhos conectados agora</span><span>{phones}</span>
          <span>Monitores neste computador</span><span>{monitors ?? "—"}</span>
          <span>Resolução das saídas</span><span>{p.output_resolution === "native" ? "igual ao monitor" : p.output_resolution.slice(1) + "p"}</span>
        </div>
      {/if}
    </Card>

    <section class="toml">
      <span class="tt">lumen.toml — mesma configuração em texto</span>
      <pre>{preview}</pre>
    </section>
  </div>
</div>
{:else}
  <section class="file">
    <p class="muted small">Edite e toque em Aplicar: vale na hora, como no formulário.</p>
    <textarea id="cfg-arquivo-toml" spellcheck="false" bind:value={text}></textarea>
    {#if fileMsg}<p class={["msg", { err: !fileMsg.ok }]}>{fileMsg.text}</p>{/if}
    <div class="btns"><button class="primary" onclick={applyText}>Aplicar</button></div>
  </section>
{/if}

<style>
  .tabs { margin: -6px 0 22px; }
  .cols { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 24px; align-items: start; }
  .col { display: flex; flex-direction: column; gap: 22px; min-width: 0; }
  .scan { display: flex; align-items: center; gap: 12px; font-size: 12.5px; padding: 4px 0 6px; line-height: 1.5; }
  .scan span { flex: 1; }
  .sm { height: 30px; font-size: 12px; }
  .devices { display: flex; flex-direction: column; gap: 8px; margin-top: 4px; }
  .dev { display: flex; align-items: center; gap: 14px; padding: 12px 16px; border-radius: 12px; background: var(--bg); }
  .dev :global(svg) { color: var(--mu); }
  .dn { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .dn small { color: var(--mu); font-size: 12px; }
  .remove { background: transparent; color: var(--live); height: 30px; font-size: 13px; }
  .btns { display: flex; gap: 10px; flex-wrap: wrap; padding: 8px 0 4px; }
  .btns button { height: 40px; padding: 0 22px; }
  .diag { display: grid; grid-template-columns: auto 1fr; gap: 6px 24px; font-size: 13px; margin-top: 12px; }
  .diag span:nth-child(odd) { color: var(--mu); }
  .ok { color: var(--ok); }
  .bad { color: var(--warn); }
  .small { font-size: 12px; }
  .toml { background: var(--s1); border-radius: 16px; padding: 20px 20px 16px; }
  .tt { font-size: 12px; color: var(--mu); }
  pre { margin: 12px 0 0; font: 13px/1.6 ui-monospace, "JetBrains Mono", monospace; color: var(--tx); white-space: pre-wrap; }
  .file { display: flex; flex-direction: column; gap: 10px; max-width: 960px; }
  textarea { min-height: 520px; font: 13px/1.6 ui-monospace, "JetBrains Mono", monospace; background: var(--s1); border-color: transparent; }
  .msg { margin: 0; font-size: 13px; color: var(--ok); }
  .msg.err { color: var(--live); }
  @media (max-width: 1250px) { .cols { grid-template-columns: minmax(0, 1fr); } }
</style>
