<script lang="ts">
  // Controle pelo celular e telas Wi-Fi.
  import { confirmed } from "../../confirm";
  import { onMount } from "svelte";
  import { api, type AndroidApp, type GeneralSettings, type Pairing } from "../../api";
  import { live } from "../../live.svelte";
  import Icon from "../Icon.svelte";

  let { general = $bindable() }: { general: GeneralSettings } = $props();
  let info = $state<{ port: number | null; ip: string | null }>({ port: null, ip: null });

  let pairing = $state<Pairing | null>(null);
  let app = $state<AndroidApp | null>(null);
  const loadPairing = () => api.getPairing().then((p) => (pairing = p)).catch(() => {});

  onMount(() => {
    api.serverInfo().then((i) => (info = i)).catch(() => {});
    api.androidApp().then((a) => (app = a)).catch(() => {});
    loadPairing();
    // Um celular pareado agora aparece na lista sem fechar a janela.
    const t = setInterval(loadPairing, 3000);
    return () => clearInterval(t);
  });

  async function act(p: Promise<Pairing>) {
    try {
      pairing = await p;
    } catch (e) {
      live.showError(String(e));
    }
  }

  function ago(ms: number) {
    const m = Math.round((Date.now() - ms) / 60000);
    if (m < 2) return "agora há pouco";
    if (m < 60) return `há ${m} min`;
    const h = Math.round(m / 60);
    if (h < 24) return `há ${h} h`;
    return new Date(ms).toLocaleDateString("pt-BR");
  }
</script>

<div class="step">
  <label class="option-row">
    <span class="txt">
      <strong>Permitir controle pelo celular</strong>
      <span>O app Lumen para Android passa slides, troca cenas, envia fotos e vídeos e pode virar uma tela extra</span>
    </span>
    <input type="checkbox" class="switch" bind:checked={general.remote_enabled} />
  </label>

  {#if general.remote_enabled}
    {#if app?.qr && app.url}
      <div class="install">
        <div class="qr">{@html app.qr}</div>
        <div>
          <strong>Instalar o app no celular</strong>
          <p class="muted small">Aponte a câmera do celular para o código (ou abra <code>{app.url}</code> no navegador dele)
            e toque em Baixar. Versão {app.version_name}. Depois o app se atualiza sozinho por aqui.</p>
        </div>
      </div>
    {/if}
    <div class="how">
      <div class="num">1</div>
      <div>Ligue o celular no <b>mesmo Wi-Fi</b> deste computador.</div>
      <div class="num">2</div>
      <div>Abra o app Lumen. <b>{general.computer_name || "Este computador"}</b> aparece sozinho na lista.</div>
      <div class="num">3</div>
      <div>
        Na primeira vez, o celular pede o código abaixo. Depois ele fica autorizado.
        {#if info.ip}
          <br /><span class="muted">Se não aparecer na lista, digite o endereço
            <code>{info.ip}:{info.port ?? 7070}</code></span>
        {/if}
      </div>
    </div>
    {#if pairing}
      <div class="pair">
        <div class="pin-box">
          <span class="lbl">Código para parear</span>
          <span class={["pin", { off: !pairing.require }]}>{pairing.pin}</span>
          <button class="ghost sm" onclick={() => act(api.newPin())}>Gerar outro código</button>
        </div>
        <div class="devices">
          <span class="lbl">Celulares autorizados</span>
          {#each pairing.devices as d (d.token)}
            <div class="dev">
              <div><strong>{d.name}</strong><span class="muted small">visto {ago(d.last_ms)}</span></div>
              <button class="ghost sm" onclick={async () => (await confirmed(`Tirar a autorização de “${d.name}”? Ele perde o controle na hora.`)) && act(api.removeDevice(d.token))}>
                Remover
              </button>
            </div>
          {:else}
            <span class="muted small">Nenhum ainda.</span>
          {/each}
        </div>
      </div>
      <label class="option-row">
        <span class="txt">
          <strong>Exigir código</strong>
          <span>Recomendado. Desligado, qualquer celular no mesmo Wi-Fi controla o telão. TVs e navegadores que só
            mostram a tela nunca precisam de código.</span>
        </span>
        <input type="checkbox" class="switch" checked={pairing.require}
          onchange={(e) => act(api.setPairingRequired(e.currentTarget.checked))} />
      </label>
    {/if}
    <p class="muted foot"><Icon name="wifi" size={14} /> Tudo funciona só na rede local, sem precisar de internet.</p>
  {:else}
    <p class="muted">Ninguém consegue se conectar a este computador pela rede. Dá para ligar depois em Ajustes.</p>
  {/if}
</div>

<style>
  .step { display: flex; flex-direction: column; gap: 16px; max-width: 640px; }
  .how { display: grid; grid-template-columns: 28px 1fr; gap: 14px 12px; align-items: start; line-height: 1.5; }
  .num { width: 26px; height: 26px; border-radius: 50%; display: grid; place-items: center;
    background: color-mix(in srgb, var(--pr) 20%, transparent); color: var(--pr-l); font-weight: 800; font-size: 13px; }
  code { background: var(--s3); padding: 2px 8px; border-radius: 6px; color: var(--tx); }
  .install { display: flex; gap: 16px; align-items: center; background: var(--s2); border-radius: 14px; padding: 14px 16px; }
  .install p { margin: 4px 0 0; line-height: 1.5; }
  .qr { width: 112px; height: 112px; flex: none; background: #fff; border-radius: 8px; padding: 4px; box-sizing: border-box; }
  .qr :global(svg) { width: 100%; height: 100%; display: block; }
  .pair { display: grid; grid-template-columns: 220px 1fr; gap: 14px; }
  .pin-box, .devices { background: var(--s2); border-radius: 14px; padding: 14px 16px; display: flex; flex-direction: column; gap: 8px; }
  .pin-box { align-items: center; text-align: center; }
  .lbl { font-size: 11px; font-weight: 800; letter-spacing: 0.1em; color: var(--dim); text-transform: uppercase; }
  .pin { font-size: 44px; font-weight: 800; letter-spacing: 0.18em; font-variant-numeric: tabular-nums; color: var(--pr-l); }
  .pin.off { opacity: 0.35; text-decoration: line-through; }
  .sm { height: 30px; padding: 0 10px; font-size: 12px; }
  .dev { display: flex; align-items: center; justify-content: space-between; gap: 10px; }
  .dev div { display: flex; flex-direction: column; }
  .small { font-size: 12px; }
  .foot { display: flex; align-items: center; gap: 8px; margin: 0; font-size: 13px; }
</style>
