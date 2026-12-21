<script lang="ts">
  // Cenas da transmissão: o que vai para as saídas que seguem as cenas (OBS,
  // TV do hall...). O telão da igreja não muda.
  import { onMount } from "svelte";
  import { live } from "../live.svelte";
  import { api, inNet, type LocalCamera, type SceneLayout } from "../api";
  import { screens } from "../screens.svelte";
  import Icon from "./Icon.svelte";
  import LiveOutput from "./LiveOutput.svelte";
  import CameraFeed from "./CameraFeed.svelte";

  const s = $derived(live.state);
  const layouts: { id: SceneLayout; label: string; hint: string; key: string }[] = [
    { id: "projection", label: "Projeção", hint: "Igual ao telão", key: "1" },
    { id: "camera", label: "Câmera", hint: "Só a câmera", key: "2" },
    { id: "camera_caption", label: "Câmera + legenda", hint: "Letra ou versículo numa faixa embaixo", key: "3" },
    { id: "side_by_side", label: "Lado a lado", hint: "Câmera e projeção", key: "4" },
    { id: "pip", label: "Projeção + câmera", hint: "Câmera pequena no canto", key: "5" },
    { id: "caption", label: "Só legenda", hint: "Fundo transparente, por cima da câmera do OBS", key: "6" },
  ];

  const streamOutputs = $derived(screens.list.filter((o) => o.scenes));
  $effect(() => screens.init());

  let locals = $state<LocalCamera[]>([]);
  let busy = $state<string | null>(null);
  const loadLocals = () => api.localCameras().then((l) => (locals = l)).catch(() => {});
  onMount(() => {
    if (!inNet) loadLocals();
  });

  async function toggleLocal(c: LocalCamera) {
    busy = c.device;
    try {
      await api.setLocalCamera(c.device, c.name, !c.on);
    } catch (e) {
      live.showError(String(e));
    } finally {
      busy = null;
      await loadLocals();
    }
  }

  function setScene(layout: SceneLayout, camera?: string) {
    live.send({ type: "set_scene", layout, camera: camera ?? s?.scene.camera ?? null });
  }

  async function addStream() {
    const id = Math.random().toString(36).slice(2, 8);
    try {
      await screens.save([
        ...screens.list,
        {
          id, name: "Transmissão (OBS)", role: "presentation", monitor: null, auto_open: false, network: true,
          scenes: true, transparent: false, layers: { media: true, text: true, alerts: true, clock: false },
          safe_margin: 0, text_scale: 100,
        },
      ]);
      live.showInfo("Saída criada: veja o endereço para o OBS em Telas e saídas.");
    } catch (e) {
      live.showError(String(e));
    }
  }

  function onKey(e: KeyboardEvent) {
    // Alt+1…6 troca a cena (sem atrapalhar os atalhos do telão).
    if (!e.altKey || e.ctrlKey || e.metaKey) return;
    const l = layouts.find((x) => x.key === e.key);
    if (l) {
      e.preventDefault();
      setScene(l.id);
    }
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="view scroll">
  <div class="head">
    <h1>Cenas</h1>
    <p class="muted">Monte o que vai para a transmissão: câmera, projeção ou os dois. Só mudam as saídas marcadas “Segue as cenas”;
      o telão da igreja continua igual. Atalho: Alt + 1 a 6.</p>
  </div>

  {#if s}
    <div class="program">
      <div class="pv">
        <span class="tag"><span class="dot"></span> TRANSMISSÃO</span>
        <LiveOutput forceScene={s.scene} cfg={streamOutputs[0] ?? null} motion={live.perf.live_thumbnails} />
      </div>
      <div class="side">
        {#if !streamOutputs.length}
          <div class="warnbox">
            Nenhuma saída segue as cenas ainda.
            <button class="primary sm" onclick={addStream}><Icon name="plus" size={14} /> Criar saída para o OBS</button>
          </div>
        {:else}
          <span class="label">Saídas que seguem as cenas</span>
          {#each streamOutputs as o}<span class="out"><Icon name={o.network ? "wifi" : "monitor"} size={14} /> {o.name}</span>{/each}
        {/if}
      </div>
    </div>

    <span class="label">Cena</span>
    <div class="layouts">
      {#each layouts as l}
        <button class={["lay", { on: s.scene.layout === l.id }]} onclick={() => setScene(l.id)} title={l.hint}>
          <span class={["mini", l.id]}><i class="p"></i><i class="c"></i><i class="t"></i></span>
          <span class="nm">{l.label} <kbd>Alt {l.key}</kbd></span>
          <span class="muted small">{l.hint}</span>
        </button>
      {/each}
    </div>

    <span class="label">Câmeras</span>
    {#if !s.cameras.length}
      <p class="muted small">Nenhuma câmera ligada. Ligue uma câmera deste computador abaixo ou abra o app Lumen no celular e toque no
        ícone de câmera.</p>
    {/if}
    <div class="cams">
      {#each s.cameras as c (c.id)}
        <button class={["cam", { on: s.scene.camera === c.id }]} onclick={() => setScene(s.scene.layout === "projection" ? "camera" : s.scene.layout, c.id)}>
          <span class="feed"><CameraFeed id={c.id} live={live.perf.live_thumbnails} cover /></span>
          <span class="nm"><Icon name="camera" size={14} /> {c.name}</span>
        </button>
      {/each}
    </div>

    {#if !inNet}
      <span class="label">Câmeras deste computador</span>
      <div class="locals">
        {#each locals as c (c.device)}
          <div class="local">
            <Icon name="camera" size={16} />
            <span class="grow">{c.name} <span class="muted small">{c.device === "test" ? "" : c.device}</span></span>
            <button class={["sm", { primary: !c.on }]} disabled={busy === c.device} onclick={() => toggleLocal(c)}>
              {busy === c.device ? "Abrindo…" : c.on ? "Desligar" : "Ligar"}
            </button>
          </div>
        {:else}
          <p class="muted small">Nenhuma webcam ou placa de captura encontrada.</p>
        {/each}
        <p class="muted small">Webcam ou placa de captura HDMI-USB (para ligar uma filmadora). Usa o ffmpeg; feche outros programas que
          estejam usando a câmera.</p>
      </div>
    {/if}
  {/if}
</div>

<style>
  .view { height: 100%; box-sizing: border-box; padding: 20px 24px; display: flex; flex-direction: column; gap: 14px; }
  h1 { margin: 0 0 4px; font-size: 24px; }
  .head p { margin: 0; font-size: 13px; max-width: 760px; }
  .label { font-size: 11px; font-weight: 800; letter-spacing: 0.1em; color: var(--dim); text-transform: uppercase; }
  .small { font-size: 12px; }
  .program { display: grid; grid-template-columns: minmax(0, 1fr) 220px; gap: 16px; align-items: start; }
  .pv { position: relative; border-radius: 12px; overflow: hidden; box-shadow: 0 0 0 2px var(--live);
    background: repeating-conic-gradient(#1a1d25 0 25%, #12141a 0 50%) 0 0 / 24px 24px; }
  .tag { position: absolute; z-index: 2; left: 10px; top: 10px; display: flex; align-items: center; gap: 6px; padding: 3px 9px;
    border-radius: 999px; background: rgba(0, 0, 0, 0.6); font-size: 11px; font-weight: 800; letter-spacing: 0.08em; color: #fff; }
  .dot { width: 8px; height: 8px; border-radius: 50%; background: var(--live); }
  .side { display: flex; flex-direction: column; gap: 8px; }
  .out { display: flex; align-items: center; gap: 6px; font-size: 13px; }
  .warnbox { display: flex; flex-direction: column; gap: 10px; padding: 12px; border-radius: 12px; font-size: 13px;
    background: color-mix(in srgb, var(--warn) 12%, transparent); }
  .layouts { display: grid; grid-template-columns: repeat(auto-fill, minmax(170px, 1fr)); gap: 10px; }
  .lay { display: flex; flex-direction: column; align-items: flex-start; gap: 4px; height: auto; padding: 10px; text-align: left;
    background: var(--s1); border: 2px solid transparent; border-radius: 12px; }
  .lay.on { border-color: var(--live); }
  .nm { display: flex; align-items: center; gap: 6px; font-weight: 600; }
  kbd { font-size: 10px; padding: 1px 5px; border-radius: 4px; background: var(--s3); color: var(--mu); font-family: inherit; }
  /* Desenho de cada cena: p = projeção, c = câmera, t = legenda. */
  .mini { position: relative; width: 100%; aspect-ratio: 16 / 9; border-radius: 6px; background: #000; overflow: hidden; margin-bottom: 4px; }
  .mini i { position: absolute; display: none; border-radius: 3px; }
  .mini .p { background: linear-gradient(135deg, #3b2f7a, #6b4fd8); }
  .mini .c { background: linear-gradient(135deg, #1f5e4a, #2bd68a); }
  .mini .t { background: rgba(255, 255, 255, 0.85); height: 14%; left: 8%; right: 8%; bottom: 8%; }
  .mini.projection .p, .mini.pip .p { display: block; inset: 0; }
  .mini.camera .c, .mini.camera_caption .c { display: block; inset: 0; }
  .mini.camera_caption .t, .mini.caption .t { display: block; }
  .mini.caption { background: repeating-conic-gradient(#2a2d36 0 25%, #1a1c22 0 50%) 0 0 / 10px 10px; }
  .mini.side_by_side .c { display: block; left: 2%; top: 25%; width: 47%; height: 50%; }
  .mini.side_by_side .p { display: block; right: 2%; top: 25%; width: 47%; height: 50%; }
  .mini.pip .c { display: block; right: 5%; bottom: 7%; width: 30%; height: 30%; box-shadow: 0 0 0 1px #fff; }
  .cams { display: flex; gap: 12px; flex-wrap: wrap; }
  .cam { width: 220px; height: auto; padding: 0; display: flex; flex-direction: column; overflow: hidden; border-radius: 12px;
    background: var(--s1); border: 2px solid transparent; }
  .cam.on { border-color: var(--live); }
  .feed { display: block; width: 100%; aspect-ratio: 16 / 9; }
  .cam .nm { padding: 8px 10px; font-size: 13px; }
  .locals { display: flex; flex-direction: column; gap: 8px; max-width: 640px; }
  .local { display: flex; align-items: center; gap: 10px; padding: 10px 12px; background: var(--s1); border-radius: 12px; }
  .grow { flex: 1; }
  .sm { height: 30px; padding: 0 12px; font-size: 12px; }
</style>
