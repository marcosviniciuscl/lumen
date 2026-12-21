<script lang="ts">
  // Transmissão (prancha 08): letra por cima da câmera no OBS (Browser Source),
  // controle do OBS (obs-websocket), transmitir direto sem OBS e NDI.
  import { onMount } from "svelte";
  import { live } from "../live.svelte";
  import { api, inTauri, type MonitorInfo, type NetworkInfo } from "../api";
  import { obs, obsTriggerLabel, type ObsTrigger } from "../obs.svelte";
  import { now as clockNow } from "../clock";
  import Icon from "./Icon.svelte";
  import CameraFeed from "./CameraFeed.svelte";
  import Overlay from "./Overlay.svelte";

  const s = $derived(live.state);
  const styles = [
    { id: "faixa", label: "Faixa inferior" },
    { id: "legenda", label: "Legenda" },
    { id: "centro", label: "Centro" },
    { id: "canto", label: "Canto" },
  ];
  let style = $state(localStorage.getItem("lumen-overlay-style") ?? "faixa");
  let withName = $state(localStorage.getItem("lumen-overlay-name") === "1");
  $effect(() => {
    localStorage.setItem("lumen-overlay-style", style);
    localStorage.setItem("lumen-overlay-name", withName ? "1" : "0");
  });

  let net = $state<NetworkInfo | null>(null);
  let monitors = $state<MonitorInfo[]>([]);
  let inputs = $state<{ id: string; name: string; default: boolean }[]>([]);
  let ndi = $state<boolean | null>(null);
  const overlayUrl = $derived(
    net?.base_url ? `${net.base_url}/overlay/letra?estilo=${style}${withName ? "&nome=1" : ""}` : null,
  );

  // ---- Transmitir direto ----
  const saved = JSON.parse(localStorage.getItem("lumen-rtmp") ?? "null") ?? {};
  let rtmpUrl = $state<string>(saved.url ?? "rtmp://a.rtmp.youtube.com/live2");
  let rtmpKey = $state<string>(saved.key ?? "");
  let monitor = $state<number>(saved.monitor ?? 0);
  let audio = $state<string>(saved.audio ?? "");
  let bitrate = $state<number>(saved.bitrate ?? 4500);
  let showKey = $state(false);
  $effect(() => {
    localStorage.setItem("lumen-rtmp", JSON.stringify({ url: rtmpUrl, key: rtmpKey, monitor, audio, bitrate }));
  });
  let stream = $state<{ running: boolean; since_ms: number | null; error: string | null }>({ running: false, since_ms: null, error: null });
  let busy = $state(false);

  let now = $state(clockNow());
  onMount(() => {
    const t = setInterval(() => (now = clockNow()), 1000);
    if (inTauri) {
      api.networkInfo().then((n) => (net = n)).catch(() => {});
      api.monitors().then((m) => (monitors = m)).catch(() => {});
      api.audioInputs().then((l) => {
        inputs = l;
        if (!audio && l.length) audio = (l.find((x) => x.default) ?? l[0]).id;
      });
      api.ndiRuntime().then((v) => (ndi = v));
      const poll = () => api.streamStatus().then((st) => (stream = st)).catch(() => {});
      poll();
      const p = setInterval(poll, 2000);
      return () => { clearInterval(t); clearInterval(p); };
    }
    return () => clearInterval(t);
  });

  async function toggleDirect() {
    busy = true;
    try {
      if (stream.running) await api.streamStop();
      else await api.streamStart({ url: rtmpUrl, key: rtmpKey, monitor, audio: audio || null, bitrate });
      stream = await api.streamStatus();
    } catch (e) {
      live.showError(String(e));
    } finally {
      busy = false;
    }
  }

  const dur = (ms: number) => {
    const t = Math.max(0, Math.floor(ms / 1000));
    return `${Math.floor(t / 3600)}:${String(Math.floor(t / 60) % 60).padStart(2, "0")}:${String(t % 60).padStart(2, "0")}`;
  };
  function copy(text: string | null) {
    if (!text) return;
    navigator.clipboard.writeText(text).then(() => live.showInfo("Copiado.")).catch(() => {});
  }
  const cam = $derived(s?.cameras.find((c) => c.id === s.scene_set.slots[0]) ?? s?.cameras[0] ?? null);
  const triggers: ObsTrigger[] = ["video", "bible", "song", "black"];
</script>

<div class="view scroll">
  <div class="head">
    <div>
      <h1>Transmissão</h1>
      <p class="muted">Letra e versículo sobrepostos ao vídeo da câmera, com fundo transparente. Ou transmita direto daqui.</p>
    </div>
    {#if obs.status === "on"}
      <span class="pill ok">● OBS conectado{obs.streaming && obs.streamSince ? ` · ao vivo ${dur(now - obs.streamSince)}` : ""}</span>
    {:else if stream.running && stream.since_ms}
      <span class="pill live">● Ao vivo direto · {dur(now - stream.since_ms)}</span>
    {/if}
  </div>

  <div class="grid">
    <div class="col">
      <div class="preview">
        {#if cam}
          <CameraFeed id={cam.id} live={live.perf.live_thumbnails} cover />
          <span class="tag">{cam.name.toUpperCase()}</span>
        {:else}
          <div class="fake"></div>
          <span class="tag">CÂMERA (simulação)</span>
        {/if}
        <Overlay estilo={style} nome={withName} embedded />
      </div>
      <span class="label">Estilo do overlay</span>
      <div class="styles">
        {#each styles as st}
          <button class={["st", st.id, { on: style === st.id }]} onclick={() => (style = st.id)}>
            <span class="mini"><i></i></span>{st.label}
          </button>
        {/each}
        <div class="notes muted">
          <span>Mostrar: letra · versículo · avisos</span>
          <label><input type="checkbox" bind:checked={withName} /> nome do pregador (quando não há letra)</label>
          <span class="small">Dica: passe um slide de letra para ver o overlay aqui.</span>
        </div>
      </div>
    </div>

    <div class="col side">
      <div class="card">
        <div class="ch">
          <span class="ic ok"><Icon name="monitor" size={20} /></span>
          <div><b>Browser Source (recomendado)</b><small>Adicione no OBS uma fonte “Navegador” com este endereço (1920×1080). Zero instalação, fundo transparente.</small></div>
          <span class={["chip", net?.running ? "ok" : "off"]}>{net?.running ? "Ativo" : "Desligado"}</span>
        </div>
        <div class="row"><code>{overlayUrl ?? "Ligue o controle pelo celular (Configurações) para ter o endereço"}</code><button onclick={() => copy(overlayUrl)} disabled={!overlayUrl}>Copiar</button></div>
      </div>

      <div class="card">
        <div class="ch">
          <span class="ic live"><Icon name="radio" size={20} /></span>
          <div><b>Transmitir direto (sem OBS)</b><small>Manda a tela escolhida e o som da mesa para YouTube, Facebook ou qualquer servidor RTMP.</small></div>
          <span class={["chip", stream.running ? "live" : "off"]}>{stream.running ? "Ao vivo" : "Parado"}</span>
        </div>
        {#if inTauri}
          <div class="form">
            <label>Servidor<input bind:value={rtmpUrl} placeholder="rtmp://a.rtmp.youtube.com/live2" disabled={stream.running} /></label>
            <label>Chave
              <span class="key"><input type={showKey ? "text" : "password"} bind:value={rtmpKey} placeholder="xxxx-xxxx-xxxx" disabled={stream.running} />
                <button class="eye" onclick={() => (showKey = !showKey)} title="Mostrar"><Icon name={showKey ? "eyeOff" : "eye"} size={15} /></button></span>
            </label>
            <label>Tela<select bind:value={monitor} disabled={stream.running}>
              {#each monitors as m}<option value={m.index}>{m.name} · {m.width}×{m.height}{m.primary ? " (principal)" : ""}</option>{/each}
            </select></label>
            <label>Som da mesa<select bind:value={audio} disabled={stream.running}>
              <option value="">Sem som</option>
              {#each inputs as a}<option value={a.id}>{a.name}</option>{/each}
            </select></label>
            <label>Qualidade<select bind:value={bitrate} disabled={stream.running}>
              <option value={2500}>Internet fraca · 2,5 Mbps</option>
              <option value={4500}>Normal · 4,5 Mbps</option>
              <option value={6000}>Alta · 6 Mbps</option>
            </select></label>
          </div>
          {#if stream.error}<p class="err">Parou: {stream.error}</p>{/if}
          <button class={["go", stream.running ? "stop" : "primary"]} disabled={busy} onclick={toggleDirect}>
            {stream.running ? "Parar transmissão" : "Começar transmissão"}
          </button>
          <p class="muted small">Deixe o telão (ou uma tela que segue as Cenas) aberto na tela escolhida: é ela que vai ao ar.</p>
        {:else}
          <p class="muted small">Disponível no programa do computador.</p>
        {/if}
      </div>

      <div class="card">
        <div class="ch">
          <span class="ic ok"><Icon name="settings" size={20} /></span>
          <div><b>Controle do OBS (obs-websocket)</b><small>O Lumen troca cenas e liga/desliga transmissão e gravação. No OBS: Ferramentas › Configurações do WebSocket.</small></div>
          <span class={["chip", obs.status === "on" ? "ok" : obs.status === "error" ? "live" : "off"]}>
            {obs.status === "on" ? "Conectado" : obs.status === "connecting" ? "Conectando…" : obs.status === "error" ? "Erro" : "Desligado"}
          </span>
        </div>
        <div class="form two">
          <label>Endereço<input bind:value={obs.url} placeholder="ws://127.0.0.1:4455" /></label>
          <label>Senha<input type="password" bind:value={obs.password} placeholder="a do OBS" /></label>
        </div>
        {#if obs.error && obs.status === "error"}<p class="err">{obs.error}</p>{/if}
        <div class="btns">
          {#if obs.status === "on" || obs.status === "connecting"}
            <button onclick={() => obs.disconnect()}>Desconectar</button>
          {:else}
            <button class="primary" onclick={() => obs.connect()}>Conectar</button>
          {/if}
          {#if obs.status === "on"}
            <button class={{ live: obs.streaming }} onclick={() => obs.toggleStream().catch((e) => live.showError(String(e)))}>
              {obs.streaming ? "Parar transmissão" : "Transmitir"}</button>
            <button class={{ live: obs.recording }} onclick={() => obs.toggleRecord().catch((e) => live.showError(String(e)))}>
              {obs.recording ? "Parar gravação" : "Gravar"}</button>
          {/if}
        </div>
      </div>

      <div class="card">
        <div class="ch">
          <span class="ic pr"><Icon name="radio" size={20} /></span>
          <div><b>NDI®</b><small>Envio NDI ainda não está no Lumen. Para OBS, vMix ou Resolume use o Browser Source acima (também tem fundo transparente).</small></div>
          <span class="chip off">{ndi ? "Runtime instalado" : "Em breve"}</span>
        </div>
      </div>

      <div class="card">
        <span class="label">Automações de cena (OBS)</span>
        {#each triggers as t}
          <div class="auto">
            <span class="at">{obsTriggerLabel[t]}</span>
            <Icon name="chevronRight" size={14} />
            <select value={obs.auto[t]?.scene ?? ""} disabled={!obs.scenes.length}
              onchange={(e) => obs.setAuto(t, { scene: e.currentTarget.value, on: obs.auto[t]?.on ?? true })}>
              <option value="">{obs.scenes.length ? "Escolha a cena do OBS" : "Conecte ao OBS"}</option>
              {#each obs.scenes as sc}<option value={sc}>Cena “{sc}”</option>{/each}
            </select>
            <input type="checkbox" class="switch" checked={!!obs.auto[t]?.on && !!obs.auto[t]?.scene} disabled={!obs.auto[t]?.scene}
              onchange={(e) => obs.setAuto(t, { scene: obs.auto[t]?.scene ?? "", on: e.currentTarget.checked })} />
          </div>
        {/each}
        <p class="muted small">As cenas do próprio Lumen (telão de fora, transmissão) também trocam sozinhas: veja em Cenas › editar › Automação.</p>
      </div>
    </div>
  </div>
</div>

<style>
  .view { height: 100%; box-sizing: border-box; padding: 24px 40px; display: flex; flex-direction: column; gap: 22px; }
  .view > * { flex-shrink: 0; }
  .head { display: flex; justify-content: space-between; align-items: flex-start; gap: 20px; }
  h1 { margin: 0 0 6px; font-size: 28px; font-weight: 800; }
  .head p { margin: 0; font-size: 14px; }
  .pill { padding: 8px 18px; border-radius: 10px; font-size: 12px; font-weight: 700; }
  .pill.ok { color: var(--ok); background: color-mix(in srgb, var(--ok) 16%, transparent); }
  .pill.live { color: var(--live); background: color-mix(in srgb, var(--live) 16%, transparent); }
  .grid { display: grid; grid-template-columns: minmax(0, 1fr) 640px; gap: 24px; align-items: start; }
  .col { display: flex; flex-direction: column; gap: 14px; min-width: 0; }
  .label { font-size: 11px; font-weight: 800; letter-spacing: 0.12em; color: var(--dim); text-transform: uppercase; }
  .small { font-size: 12px; }
  .preview { position: relative; aspect-ratio: 16 / 9; border-radius: 14px; overflow: hidden; background: #000; }
  .fake { position: absolute; inset: 0; background: radial-gradient(60% 70% at 55% 20%, #6b5530, #1d2230 70%); }
  .tag { position: absolute; left: 18px; top: 16px; z-index: 2; font-size: 12px; font-weight: 800; letter-spacing: 0.12em; color: rgba(255, 255, 255, 0.75); }
  .styles { display: flex; gap: 14px; align-items: flex-start; flex-wrap: wrap; }
  .st { width: 170px; height: auto; display: flex; flex-direction: column; align-items: flex-start; gap: 10px; padding: 10px; border-radius: 12px;
    background: var(--s1); border: 2px solid transparent; font-size: 13px; color: var(--mu); }
  .st.on { border-color: var(--pr); color: var(--pr-l); }
  .mini { position: relative; display: block; width: 100%; aspect-ratio: 16 / 9; border-radius: 6px; background: var(--s3); }
  .mini i { position: absolute; background: #0d0f16; border-radius: 2px; }
  .faixa .mini i { left: 8%; right: 8%; bottom: 10%; height: 16%; }
  .legenda .mini i { left: 25%; right: 25%; bottom: 10%; height: 9%; }
  .centro .mini i { left: 15%; right: 15%; top: 38%; height: 24%; }
  .canto .mini i { right: 6%; bottom: 10%; width: 35%; height: 18%; }
  .notes { display: flex; flex-direction: column; gap: 8px; font-size: 13px; padding: 10px 0 0 16px; }
  .notes label { display: flex; gap: 8px; align-items: center; }
  .card { display: flex; flex-direction: column; gap: 14px; padding: 20px; border-radius: 14px; background: var(--s1); }
  .ch { display: flex; gap: 14px; align-items: flex-start; }
  .ch div { flex: 1; display: flex; flex-direction: column; gap: 4px; }
  .ch b { font-size: 16px; }
  .ch small { color: var(--mu); font-size: 13px; line-height: 1.45; }
  .ic { width: 44px; height: 44px; border-radius: 12px; display: grid; place-items: center; flex: none; }
  .ic.ok { color: var(--ok); background: color-mix(in srgb, var(--ok) 14%, transparent); }
  .ic.live { color: var(--live); background: color-mix(in srgb, var(--live) 14%, transparent); }
  .ic.pr { color: var(--pr-l); background: color-mix(in srgb, var(--pr) 16%, transparent); }
  .chip { padding: 4px 12px; border-radius: 999px; font-size: 11px; font-weight: 700; white-space: nowrap; }
  .chip.ok { color: var(--ok); background: color-mix(in srgb, var(--ok) 15%, transparent); }
  .chip.live { color: var(--live); background: color-mix(in srgb, var(--live) 15%, transparent); }
  .chip.off { color: var(--mu); background: var(--s2); }
  .row { display: flex; gap: 10px; }
  .row code { flex: 1; min-width: 0; padding: 12px 14px; border-radius: 8px; background: var(--bg); font-size: 13px; overflow: hidden; text-overflow: ellipsis;
    white-space: nowrap; }
  .form { display: grid; grid-template-columns: 1fr; gap: 10px; }
  .form.two { grid-template-columns: 1fr 1fr; }
  .form label { display: flex; flex-direction: column; gap: 5px; font-size: 12px; color: var(--mu); }
  .form input, .form select { height: 38px; }
  .key { display: flex; gap: 6px; }
  .key input { flex: 1; }
  .eye { width: 38px; height: 38px; padding: 0; display: grid; place-items: center; }
  .go { height: 46px; font-weight: 700; }
  .go.stop, .btns .live { background: var(--live); color: #fff; }
  .btns { display: flex; gap: 10px; flex-wrap: wrap; }
  .err { margin: 0; color: var(--live); font-size: 13px; }
  .auto { display: flex; align-items: center; gap: 12px; padding: 10px 14px; border-radius: 10px; background: var(--bg); color: var(--mu); }
  .at { width: 170px; font-size: 13px; font-weight: 600; color: var(--tx); }
  .auto select { flex: 1; height: 34px; color: var(--pr-l); }
</style>
