<script lang="ts">
  // Controle remoto (prancha 13c): o que os celulares e tablets podem fazer.
  import Seg from "./Seg.svelte";
  import { onMount } from "svelte";
  import { api, type AndroidApp, type Pairing, type PairedDevice, type Role, type ServerInfo } from "../../api";
  import { live } from "../../live.svelte";
  import { DEFAULT_REMOTE, ROLES } from "../../settings";
  import Icon from "../Icon.svelte";
  import Card from "./Card.svelte";
  import PageHead from "./PageHead.svelte";
  import Row from "./Row.svelte";
  import Select from "../Select.svelte";

  const g = $derived(live.general!);
  const r = $derived(g.remote);
  const ch = (k: keyof typeof r) => r[k] !== DEFAULT_REMOTE[k];

  let pairing = $state<Pairing | null>(null);
  let app = $state<AndroidApp | null>(null);
  let info = $state<ServerInfo>({ port: null, ip: null, remote: null, remote_qr: null });
  const load = () => api.getPairing().then((p) => (pairing = p)).catch(() => {});
  onMount(() => {
    load();
    api.androidApp().then((a) => (app = a)).catch(() => {});
    api.serverInfo().then((i) => (info = i)).catch(() => {});
    // Aparelho pareado agora aparece sem sair da tela.
    const t = setInterval(load, 3000);
    return () => clearInterval(t);
  });

  async function act(p: Promise<Pairing>) {
    try {
      pairing = await p;
    } catch (e) {
      live.showError(String(e));
    }
  }

  function setRole(d: PairedDevice, role: Role) {
    act(api.setDeviceRole(d.token, role === r.default_role ? null : role));
  }

  function restoreAll() {
    g.remote = { ...DEFAULT_REMOTE };
    g.remote_enabled = true;
    if (pairing && !pairing.require) act(api.setPairingRequired(true));
  }

  function ago(ms: number) {
    const m = Math.round((Date.now() - ms) / 60000);
    if (m < 2) return "agora";
    if (m < 60) return `há ${m} min`;
    const h = Math.round(m / 60);
    if (h < 24) return `há ${h} h`;
    if (h < 48) return "ontem";
    return new Date(ms).toLocaleDateString("pt-BR");
  }
  const icon = (name: string) => (/\b(tv|telão|projetor)\b/i.test(name) ? "monitor" : /navegador|browser|pc|computador/i.test(name) ? "globe" : "phone");
</script>

<PageHead title="Controle remoto"
  sub="O que os celulares e tablets conectados podem fazer. Os padrões deixam a equipe trabalhar junta sem travas.">
  {#snippet actions()}<button onclick={restoreAll}>Restaurar padrões</button>{/snippet}
</PageHead>

<div class="cols">
  <div class="col">
    <Card title="Mídia compartilhada" onrestore={() => (g.remote = { ...DEFAULT_REMOTE, default_role: r.default_role })}>
      <Row label="Enviar mídia do celular" hint="Fotos, vídeos e músicas chegam na hora e ficam salvos na biblioteca." changed={ch("allow_upload")}>
        <input type="checkbox" class="switch" bind:checked={r.allow_upload} />
      </Row>
      <Row label="Controlar mídia enviada por outros aparelhos" hint="Pausar, avançar, mudar o volume ou parar o que outra pessoa colocou."
        changed={ch("control_others")}>
        <input type="checkbox" class="switch" bind:checked={r.control_others} />
      </Row>
      <Row label="Avisar quem enviou quando alguém mexer" hint="Ex.: “Pedro pausou seu vídeo”." changed={ch("notify_sender")}>
        <input type="checkbox" class="switch" bind:checked={r.notify_sender} />
      </Row>
      <Row label="Projetar sem aprovação do computador" hint="Desligado: o operador aprova cada envio antes de ir ao telão."
        changed={ch("project_without_approval")}>
        <input type="checkbox" class="switch" bind:checked={r.project_without_approval} />
      </Row>
      <Row label="Guardar mídia enviada por" hint="Depois disso, o que veio do celular sai da biblioteca (o que está em uso fica)."
        changed={ch("keep_days")}>
        <Select value={r.keep_days} onchange={(v) => (r.keep_days = v)}
          options={[{ value: 1, label: "1 dia" }, { value: 7, label: "7 dias" }, { value: 30, label: "30 dias (padrão)" }, { value: 90, label: "90 dias" }, { value: 0, label: "Sempre" }]} />
      </Row>
    </Card>

    <Card title="Conexão">
      <Row label="Permitir controle remoto" hint="Desligado, ninguém se conecta a este computador pela rede." changed={!g.remote_enabled}>
        <input type="checkbox" class="switch" bind:checked={g.remote_enabled} />
      </Row>
      <Row label="Exigir PIN para novos aparelhos" hint="O PIN aparece aqui embaixo, na tela do computador." changed={pairing ? !pairing.require : false}>
        <input type="checkbox" class="switch" checked={pairing?.require ?? true} disabled={!pairing}
          onchange={(e) => act(api.setPairingRequired(e.currentTarget.checked))} />
      </Row>
      <Row label="Função padrão para novos aparelhos" changed={ch("default_role")}>
        <Select value={r.default_role} onchange={(v) => (r.default_role = v)} options={ROLES.map((x) => ({ value: x.id, label: x.label }))} />
      </Row>
    </Card>

    <Card title="Câmera do celular">
      <Row label="Transmissão da câmera" changed={ch("camera_link")}
        hint={r.camera_link === "srt"
          ? "SRT: aguenta melhor Wi-Fi ruim. Pelo cabo USB a imagem vai direto."
          : "WebRTC: menos atraso, e baixa a qualidade sozinho. Pelo cabo USB a imagem vai direto."}>
        <Seg value={r.camera_link} onchange={(v) => (r.camera_link = v as "srt" | "webrtc")}
          options={[{ value: "srt", label: "SRT" }, { value: "webrtc", label: "WebRTC" }]} />
      </Row>
      <Row label="Apagar a tela do celular" changed={ch("screen_off")}
        hint={r.screen_off === "lock"
          ? "Bloqueia a tela e continua filmando. O celular precisa autorizar uma vez; se o aparelho cortar a câmera, fica só no brilho."
          : "Tela preta com o brilho no mínimo."}>
        <Seg value={r.screen_off} onchange={(v) => (r.screen_off = v as "dim" | "lock")}
          options={[{ value: "dim", label: "Só o brilho" }, { value: "lock", label: "Bloquear a tela" }]} />
      </Row>
    </Card>

    {#if g.remote_enabled && pairing}
      <Card title="Conectar um aparelho">
        <div class="connect">
          <div class="pin-box">
            <span class="label">PIN</span>
            <span class={["pin", { off: !pairing.require }]}>{pairing.pin}</span>
            <button class="ghost sm" onclick={() => act(api.newPin())}>Gerar outro</button>
          </div>
          <ol>
            <li>Ligue o celular no <b>mesmo Wi-Fi</b> deste computador.</li>
            <li>Abra o app Lumen: <b>{g.computer_name || "este computador"}</b> aparece na lista.</li>
            <li>Digite o PIN. {#if info.ip}Se não aparecer, use o endereço <code>{info.ip}:{info.port ?? g.network.port}</code>.{/if}</li>
            {#if info.remote}<li><b>iPhone:</b> aponte a câmera para o QR “iPhone” e digite o PIN.</li>{/if}
          </ol>
          {#if app?.qr && app.url}
            <div class="qr" title="Instalar o app Android">{@html app.qr}<small>Android: instalar</small></div>
          {/if}
          {#if info.remote_qr}
            <div class="qr" title={info.remote}>{@html info.remote_qr}<small>iPhone: abrir</small></div>
          {/if}
        </div>
      </Card>
    {/if}
  </div>

  <div class="col">
    <Card title="Aparelhos e funções" sub="Cada aparelho pode ter uma função diferente do padrão.">
      <div id="cfg-aparelhos-e-funcoes" class="devices">
        {#each pairing?.devices ?? [] as d (d.token)}
          <div class="dev">
            {#if d.role && d.role !== r.default_role}<span class="bar" title="Diferente do padrão"></span>{/if}
            <Icon name={icon(d.name)} size={20} />
            <div class="dn"><strong>{d.name}</strong><small>{ago(d.last_ms)}</small></div>
            <Select value={d.role ?? r.default_role} onchange={(v) => setRole(d, v)} options={ROLES.map((x) => ({ value: x.id, label: x.label }))} />
          </div>
        {:else}
          <p class="muted empty">Nenhum aparelho conectado ainda. Abra o app Lumen no celular e digite o PIN.</p>
        {/each}
      </div>
      <span class="label can-title">O que cada função pode</span>
      <dl class="can">
        {#each ROLES as x}<dt>{x.label}</dt><dd>{x.can}</dd>{/each}
      </dl>
    </Card>
  </div>

  <section class="security">
    <h3><Icon name="lock" size={20} /> Segurança</h3>
    <p class="muted">Só aparelhos aprovados com PIN conseguem se conectar. Quem é Administrador pode tirar uma mídia do telão a
      qualquer momento, mesmo que a opção “Controlar mídia de outros” esteja desligada. Telas que só mostram (TV, navegador)
      nunca controlam nada. A função de cada aparelho é conferida no computador a cada comando, e o app mostra só o que ela
      permite. Mudou aqui, muda no celular na hora.</p>
    <p class="legend"><span class="lbar"></span> = diferente do padrão</p>
  </section>
</div>

<style>
  .cols { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 24px; align-items: start; }
  .col { display: flex; flex-direction: column; gap: 22px; min-width: 0; }
  .devices { display: flex; flex-direction: column; gap: 8px; margin-top: 6px; }
  .dev { position: relative; display: flex; align-items: center; gap: 14px; padding: 12px 14px 12px 18px; border-radius: 12px; background: var(--bg); }
  .dev :global(svg) { color: var(--mu); }
  .bar { position: absolute; left: 0; top: 14px; bottom: 14px; width: 3px; border-radius: 2px; background: var(--warn); }
  .dn { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .dn small { color: var(--mu); font-size: 12px; }
  .dev :global(.ui-select) { width: 180px; height: 36px; background: transparent; border-color: transparent; }
  .empty { font-size: 13px; margin: 4px 0; }
  .can-title { display: block; margin: 22px 0 10px; }
  .can { display: grid; grid-template-columns: 126px 1fr; gap: 14px 0; margin: 0; font-size: 13px; }
  .can dt { font-weight: 700; }
  .can dd { margin: 0; color: var(--mu); }
  .connect { display: flex; flex-wrap: wrap; gap: 20px; align-items: center; padding-top: 6px; }
  .pin-box { display: flex; flex-direction: column; align-items: center; gap: 4px; padding: 12px 18px; border-radius: 12px; background: var(--bg); }
  .pin { font-size: 36px; font-weight: 800; letter-spacing: 0.16em; color: var(--pr-l); font-variant-numeric: tabular-nums; }
  .pin.off { opacity: .35; text-decoration: line-through; }
  .sm { height: 28px; font-size: 12px; padding: 0 10px; }
  ol { flex: 1; margin: 0; padding-left: 18px; font-size: 13px; line-height: 1.7; color: var(--mu); }
  ol b { color: var(--tx); }
  code { background: var(--s3); color: var(--tx); padding: 1px 6px; border-radius: 5px; }
  .connect ol { flex: 1 1 260px; }
  .qr { width: 104px; flex: none; display: flex; flex-direction: column; align-items: center; gap: 4px; }
  .qr :global(svg) { width: 104px; height: 104px; background: #fff; border-radius: 8px; padding: 4px; box-sizing: border-box; }
  .qr small { font-size: 11px; color: var(--mu); }
  .security { grid-column: 1 / -1; background: var(--s1); border-radius: 16px; padding: 22px 24px; }
  .security h3 { margin: 0 0 12px; font-size: 16px; display: flex; gap: 10px; align-items: center; }
  .security h3 :global(svg) { color: var(--ok); }
  .security p { margin: 0; font-size: 13px; line-height: 1.6; }
  .legend { display: flex; gap: 8px; align-items: center; margin-top: 24px !important; font-size: 12px !important; color: var(--mu); }
  .lbar { width: 3px; height: 16px; border-radius: 2px; background: var(--warn); }
  @media (max-width: 1250px) { .cols { grid-template-columns: minmax(0, 1fr); } }
</style>
