<script lang="ts">
  // Telas e saídas (tela 05): cada tela tem uma função (apresentação,
  // pregador, técnico), um monitor e ajustes próprios.
  import { confirmed } from "../confirm";
  import { onMount } from "svelte";
  import { live } from "../live.svelte";
  import { api, type MonitorInfo, type NetworkInfo, type OutputConfig, type OutputRole } from "../api";
  import { modules, useScenes } from "../modules.svelte";
  import { roleLabel, screens } from "../screens.svelte";
  import Icon from "./Icon.svelte";
  import { openMenu, type MenuEntry } from "../context.svelte";
  import LiveOutput from "./LiveOutput.svelte";
  import PreacherView from "./PreacherView.svelte";
  import TechView from "./TechView.svelte";
  import Select from "./Select.svelte";

  let monitors = $state<MonitorInfo[]>([]);
  let selected = $state("main");
  const s = $derived(live.state);
  const cur = $derived(screens.get(selected) ?? screens.list[0] ?? null);

  // Telas pela rede: endereço, QR code e quem está conectado (atualiza a cada 2 s).
  let netInfo = $state<NetworkInfo | null>(null);
  let copied = $state(false);
  const screenUrl = (id: string) => (netInfo?.base_url ? `${netInfo.base_url}/#/output/${id}` : "");
  const netCount = (o: OutputConfig) => netInfo?.connected[o.id] ?? 0;
  async function copyUrl(id: string) {
    await navigator.clipboard?.writeText(screenUrl(id)).catch(() => {});
    copied = true;
    setTimeout(() => (copied = false), 1500);
  }

  onMount(() => {
    screens.init();
    api.monitors().then((m) => (monitors = m)).catch(() => {});
    const load = () => api.networkInfo().then((n) => (netInfo = n)).catch(() => {});
    load();
    const t = setInterval(load, 2000);
    return () => clearInterval(t);
  });
  // A lista mudou (tela nova): busca o QR code já.
  $effect(() => {
    void screens.list.length;
    api.networkInfo().then((n) => (netInfo = n)).catch(() => {});
  });

  async function update(patch: Partial<OutputConfig>) {
    if (!cur) return;
    const list = screens.list.map((o) => (o.id === cur.id ? { ...o, ...patch } : o));
    try {
      await screens.save(list);
    } catch (e) {
      live.showError(String(e));
    }
  }

  async function add(role: OutputRole = "preacher", network = false) {
    const n = screens.list.length + 1;
    const id = Math.random().toString(36).slice(2, 8);
    const used = new Set(screens.list.map((o) => o.monitor));
    const free = monitors.find((m) => !m.primary && !used.has(m.name));
    const o: OutputConfig = {
      id,
      name: network ? `TV / navegador ${n}` : role === "preacher" ? "Retorno pregador" : role === "technical" ? "Retorno técnico" : `Tela ${n}`,
      role,
      monitor: network ? null : (free?.name ?? null),
      auto_open: !network && !!free,
      network,
      scenes: false,
      quality: "auto",
      layers: { media: true, text: true, clock: false },
      safe_margin: 0,
      text_scale: 100,
    };
    try {
      await screens.save([...screens.list, o]);
      selected = id;
    } catch (e) {
      live.showError(String(e));
    }
  }

  async function remove(o: OutputConfig) {
    if (o.id === "main") return;
    if (!(await confirmed(`Remover a tela “${o.name}”?`))) return;
    const id = o.id;
    selected = "main";
    await screens.save(screens.list.filter((o) => o.id !== id)).catch((e) => live.showError(String(e)));
  }

  async function toggleOpen(o: OutputConfig) {
    try {
      if (screens.open.includes(o.id)) await api.closeScreen(o.id);
      else await api.openScreen(o.id);
    } catch (e) {
      live.showError(String(e));
    }
  }

  const options = (o: OutputConfig): MenuEntry[] => [
    !o.network && { label: screens.open.includes(o.id) ? "Fechar" : "Abrir", icon: "monitor", run: () => toggleOpen(o) },
    o.id !== "main" && { label: "Remover", icon: "trash", danger: true, run: () => remove(o) },
  ];

  // Celular no modo tela (o app cria a tela com este id): recebe o telão em vídeo.
  const isPhone = (o: OutputConfig) => o.network && o.id.startsWith("cel-");
  const linkName = { cable: "Cabo USB", srt: "Wi-Fi (SRT)", webrtc: "Wi-Fi (WebRTC)", direct: "Wi-Fi" };
  const linkText = (o: OutputConfig) => {
    const l = netInfo?.links[o.id];
    return l ? `${linkName[l.path]}${l.height ? ` · ${l.height}p` : ""}` : null;
  };

  const where = (o: OutputConfig) =>
    o.network
      ? linkText(o) ?? (netCount(o)
        ? `${netCount(o)} aparelho${netCount(o) > 1 ? "s" : ""} conectado${netCount(o) > 1 ? "s" : ""}`
        : isPhone(o) ? "Aguardando o celular abrir o modo tela" : "Aguardando um aparelho abrir o endereço")
      : monitorLabel(o.monitor);
  const isOn = (o: OutputConfig) => (o.network ? netCount(o) > 0 : screens.open.includes(o.id));

  const monitorLabel = (name: string | null) => {
    if (!name) return "Janela comum";
    const m = monitors.find((x) => x.name === name);
    return m ? `${m.name} · ${m.width}×${m.height}` : `${name} (desconectado)`;
  };
  const connected = (o: OutputConfig) => !o.monitor || monitors.some((m) => m.name === o.monitor);

  const layerRows: { key: keyof OutputConfig["layers"]; label: string }[] = [
    { key: "media", label: "Papel de parede, foto e vídeo" },
    { key: "text", label: "Texto (letra, Bíblia)" },
    { key: "clock", label: "Relógio" },
  ];
</script>

<div class="page scroll">
  <div class="head">
    <div>
      <h1>Telas e saídas</h1>
      <p class="muted">Cada tela recebe uma função. O telão mostra papel de parede, mídia e texto; o retorno do pregador mostra
        o texto, o próximo, o cronômetro e recados; o retorno técnico mostra tudo que está acontecendo.</p>
    </div>
    <span class="grow"></span>
    <button onclick={() => api.identifyMonitors().catch((e) => live.showError(String(e)))}>
      <Icon name="monitor" size={16} /> Identificar telas
    </button>
    <button class="primary" onclick={() => add()}><Icon name="plus" size={16} /> Adicionar tela</button>
  </div>

  <div class="body">
    <div class="grid">
      {#each screens.list as o (o.id)}
        <div class={["card", { sel: o.id === cur?.id }]} role="button" tabindex="0"
          oncontextmenu={(e) => { selected = o.id; openMenu(e, options(o)); }}
          onclick={() => (selected = o.id)} onkeydown={(e) => e.key === "Enter" && (selected = o.id)}>
          <div class="pv">
            {#if s}
              {#if o.role === "preacher"}
                <PreacherView textScale={o.text_scale} />
              {:else if o.role === "technical"}
                <TechView mini />
              {:else}
                <LiveOutput cfg={o} />
              {/if}
            {/if}
          </div>
          <div class="info">
            <div class="nm"><strong>{o.name}</strong><span class={["dot", { on: isOn(o), warn: !o.network && !connected(o) }]}
              title={o.network ? (isOn(o) ? "Conectada" : "Ninguém conectado") : screens.open.includes(o.id) ? "Aberta" : connected(o) ? "Fechada" : "Monitor desconectado"}></span></div>
            <div class="muted small">{where(o)}</div>
            <div class="tags">
              <span class={["tag", o.network ? "net" : "hdmi"]}>{o.network ? "Rede" : o.monitor ? "HDMI" : "Janela"}</span>
              <span class="tag">{roleLabel[o.role]}</span>
              <span class="grow"></span>
              {#if !o.network}
                <button class={["sm", screens.open.includes(o.id) ? "ghost" : "primary"]} onclick={(e) => { e.stopPropagation(); toggleOpen(o); }}>
                  {screens.open.includes(o.id) ? "Fechar" : "Abrir"}
                </button>
              {/if}
            </div>
          </div>
        </div>
      {/each}
    </div>

    {#if cur}
      <aside class="cfg">
        <input class="title" value={cur.name} aria-label="Nome da tela"
          onchange={(e) => update({ name: e.currentTarget.value.trim() || cur.name })} />
        <div class="muted small">{where(cur)}</div>

        <span class="label">Função</span>
        <div class="roles">
          {#each ["presentation", "preacher", "technical"] as const as r}
            <button class={{ on: cur.role === r }} onclick={() => update({ role: r })}>{roleLabel[r]}</button>
          {/each}
          <button disabled title="Em breve">Músicos</button>
        </div>

        {#if cur.network}
          <span class="label">Abrir no aparelho</span>
          {#if !netInfo?.running}
            <div class="warnbox">O acesso pela rede está desligado. Ligue em <b>Configurações › Controle remoto</b> para TVs e navegadores
              conseguirem conectar.</div>
          {:else if netInfo.base_url}
            <div class="netbox">
              {#if netInfo.qr[cur.id]}<div class="qr">{@html netInfo.qr[cur.id]}</div>{/if}
              <span class="small">No navegador da TV, celular ou outro computador (mesma rede Wi-Fi), abra:</span>
              <button class="url" title="Copiar" onclick={() => copyUrl(cur.id)}>
                <code>{screenUrl(cur.id)}</code><span class="small">{copied ? "Copiado" : "Copiar"}</span>
              </button>
              <span class="muted small">Ou só <code>{netInfo.base_url}</code> e escolha a tela.</span>
            </div>
          {:else}
            <div class="warnbox">Não achei o endereço deste computador na rede. Ele está conectado ao Wi-Fi ou cabo?</div>
          {/if}
        {:else}
          <span class="label">Monitor</span>
          <Select value={cur.monitor ?? ""} onchange={(v) => update({ monitor: v || null })}
            options={[{ value: "", label: "Janela comum (sem tela cheia)" }, ...monitors.map((m) => ({ value: m.name, label: `${m.name} · ${m.width}×${m.height}${m.primary ? " (principal)" : ""}` })),
              ...(cur.monitor && !monitors.some((m) => m.name === cur.monitor) ? [{ value: cur.monitor, label: `${cur.monitor} (desconectado)` }] : [])]} />
          <label class="sw-row">
            <span>Abrir quando o Lumen iniciar</span>
            <input type="checkbox" class="switch" checked={cur.auto_open} onchange={() => update({ auto_open: !cur.auto_open })} />
          </label>

        {/if}

        {#if cur.role === "presentation"}
          <span class="label">Cenas</span>
          <label class="sw-row">
            <span>Usar cenas <span class="muted small">(em todos os telões; desligado, eles mostram só o que é projetado)</span></span>
            <input type="checkbox" class="switch" checked={modules.on("scenes")} onchange={(e) => useScenes(e.currentTarget.checked)} />
          </label>
          {#if modules.on("scenes")}<label class="sw-row">
            <span>Segue as cenas <span class="muted small">(câmera, câmera + legenda… na tela Cenas)</span></span>
            <input type="checkbox" class="switch" checked={cur.scenes} onchange={() => update({ scenes: !cur.scenes })} />
          </label>{/if}
          <span class="label">Camadas</span>
          {#each layerRows as l}
            <label class="sw-row">
              <span>{l.label}</span>
              <input type="checkbox" class="switch" checked={cur.layers[l.key]}
                onchange={() => update({ layers: { ...cur.layers, [l.key]: !cur.layers[l.key] } })} />
            </label>
          {/each}
        {/if}

        {#if cur.role !== "technical"}
          <span class="label">Ajustes</span>
          {#if cur.role === "presentation"}
            <div class="adj">
              <span>Margem segura</span>
              <Select value={cur.safe_margin} onchange={(v) => update({ safe_margin: v })} options={[0, 3, 5, 8, 10].map((v) => ({ value: v, label: `${v}%` }))} />
            </div>
          {/if}
          {#if cur.role === "presentation" && isPhone(cur)}
            <div class="adj">
              <span>Vídeo no celular</span>
              <Select value={cur.quality} onchange={(v) => update({ quality: v })}
                options={[{ value: "auto", label: "Auto" }, { value: "p720", label: "720p" }, { value: "p1080", label: "1080p" }]} />
            </div>
            <span class="muted small">Auto escolhe o maior que a rede aguentar e baixa sozinho quando ela piora. Em computador sem placa NVIDIA,
              o vídeo fica em 720p. Até 2 celulares ao mesmo tempo.</span>
          {/if}
          <div class="adj">
            <span>Escala do texto</span>
            <Select value={cur.text_scale} onchange={(v) => update({ text_scale: v })}
              options={[70, 80, 90, 100, 115, 130, 150].map((v) => ({ value: v, label: `${v}%` }))} />
          </div>
        {/if}

        <div class="actions">
          {#if !cur.network}
            <button onclick={() => toggleOpen(cur)}>
              <Icon name="monitor" size={16} /> {screens.open.includes(cur.id) ? "Fechar" : "Abrir"}
            </button>
          {/if}
          {#if cur.id !== "main"}
            <button class="ghost" onclick={() => remove(cur)}><Icon name="trash" size={16} /> Remover</button>
          {/if}
        </div>
      </aside>
    {/if}
  </div>

  <div class="connect">
    <span class="label">Conectar nova tela</span>
    <div class="ways">
      <button onclick={() => add("presentation")}><Icon name="monitor" size={20} /><span>HDMI</span></button>
      <button onclick={() => add("preacher")}><Icon name="type" size={20} /><span>Pregador</span></button>
      <button onclick={() => add("technical")}><Icon name="settings" size={20} /><span>Técnico</span></button>
      <button onclick={() => add("presentation", true)} title="Smart TV, celular, tablet ou outro computador">
        <Icon name="wifi" size={20} /><span>TV / Navegador</span></button>
      <button disabled title="Chromecast: em estudo. Hoje, use o navegador da TV ou espelhe uma aba do Chrome."><Icon name="monitor" size={20} /><span>Cast</span></button>
    </div>
    <span class="muted small">TV / Navegador: qualquer aparelho na mesma rede abre a tela pelo navegador (precisa do acesso pela rede ligado
      em Configurações › Controle remoto). Telas pela rede não contam no limite de janelas: máximo de {live.perf.max_outputs} janelas abertas aqui.</span>
  </div>
</div>

<style>
  .page { height: 100%; padding: 28px 32px; box-sizing: border-box; display: flex; flex-direction: column; gap: 20px; }
  .head { display: flex; align-items: flex-start; gap: 12px; }
  .head h1 { margin: 0 0 6px; font-size: 26px; }
  .head p { margin: 0; max-width: 820px; font-size: 13px; }
  .grow { flex: 1; }
  .body { display: grid; grid-template-columns: minmax(0, 1fr) 320px; gap: 20px; align-items: start; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(280px, 1fr)); gap: 16px; }
  .card { background: var(--s1); border: 2px solid transparent; border-radius: 16px; padding: 12px; cursor: pointer;
    display: flex; flex-direction: column; gap: 10px; }
  .card.sel { border-color: var(--pr); }
  .pv { border-radius: 10px; overflow: hidden; pointer-events: none; }
  .info { display: flex; flex-direction: column; gap: 4px; }
  .nm { display: flex; align-items: center; justify-content: space-between; }
  .dot { width: 9px; height: 9px; border-radius: 50%; background: var(--s3); }
  .dot.on { background: var(--ok); }
  .dot.warn { background: var(--warn); }
  .tags { display: flex; align-items: center; gap: 6px; margin-top: 6px; }
  .tag { font-size: 11px; font-weight: 700; padding: 3px 10px; border-radius: 999px; background: var(--s2); color: var(--mu); }
  .tag.net { color: var(--ok); background: color-mix(in srgb, var(--ok) 16%, transparent); }
  .warnbox { font-size: 12px; line-height: 1.45; padding: 10px 12px; border-radius: 10px;
    background: color-mix(in srgb, var(--warn) 14%, transparent); color: var(--tx); }
  .netbox { display: flex; flex-direction: column; gap: 8px; align-items: stretch; }
  .qr { align-self: center; width: 168px; height: 168px; padding: 6px; border-radius: 12px; background: #fff; }
  .qr :global(svg) { width: 100%; height: 100%; display: block; }
  .url { height: auto; padding: 8px 10px; justify-content: space-between; gap: 8px; text-align: left; font-weight: 500; }
  .url code { font-size: 12px; word-break: break-all; white-space: normal; color: var(--pr-l); }
  .tag.hdmi { color: var(--pr-l); background: color-mix(in srgb, var(--pr) 18%, transparent); }
  .sm { height: 28px; padding: 0 12px; font-size: 12px; }
  .small { font-size: 12px; }
  .cfg { background: var(--s1); border-radius: 16px; padding: 18px; display: flex; flex-direction: column; gap: 8px; position: sticky; top: 0; }
  .cfg .title { font-size: 18px; font-weight: 700; background: transparent; border: 1px solid transparent; padding: 4px 6px; margin-left: -6px; }
  .cfg .title:hover, .cfg .title:focus { border-color: var(--bd); }
  .label { margin-top: 10px; font-size: 11px; font-weight: 800; letter-spacing: 0.1em; color: var(--dim); text-transform: uppercase; }
  .roles { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
  .roles button { height: 36px; }
  .roles .on { border-color: var(--pr); background: color-mix(in srgb, var(--pr) 20%, transparent); color: var(--pr-l); }
  .sw-row { display: flex; align-items: center; justify-content: space-between; gap: 10px; font-size: 13px; min-height: 30px; }
  .adj { display: flex; align-items: center; justify-content: space-between; background: var(--bg); border-radius: 8px; padding: 4px 4px 4px 12px; font-size: 13px; }
  .adj :global(.ui-select) { width: 110px; }
  .actions { display: flex; gap: 8px; margin-top: 14px; }
  .actions button { flex: 1; }
  .connect { background: var(--s1); border-radius: 16px; padding: 16px 18px; display: flex; flex-direction: column; gap: 10px; }
  .connect .label { margin-top: 0; }
  .ways { display: flex; gap: 8px; flex-wrap: wrap; }
  .ways button { width: 86px; height: 64px; flex-direction: column; gap: 4px; font-size: 11px; display: flex; align-items: center; justify-content: center; }
</style>
