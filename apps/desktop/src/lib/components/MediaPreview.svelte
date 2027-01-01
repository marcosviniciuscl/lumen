<script lang="ts">
  // Visualizar: confere a foto, o vídeo ou a música sem mandar nada para o telão. O som sai só pela
  // saída do técnico (`preview.rs`). Aqui também se escolhe o volume com que a mídia entra no ar.
  // Na demonstração (sem o programa), toca pelo navegador.
  import { onMount, untrack } from "svelte";
  import { api, inTauri, onPreview, type MediaItem, type PreviewControl, type PreviewState } from "../api";
  import { live } from "../live.svelte";
  import { sound } from "../sound.svelte";
  import { fmtTime, mediaUrl } from "../media";
  import Icon from "./Icon.svelte";
  import Select from "./Select.svelte";

  let { media, onproject, onclose }: { media: MediaItem; onproject: () => void; onclose: () => void } = $props();
  // O diálogo é de uma mídia só (`{#key}` na Mídia).
  const m = untrack(() => media);
  const moves = m.kind !== "image";

  let dialog: HTMLDialogElement | undefined = $state();
  let web: HTMLMediaElement | undefined = $state();
  let frame = $state<string | null>(null);
  let now = $state<PreviewState>({ id: m.id, playing: true, position_ms: 0, ended: false, ear: inTauri ? "unset" : "ok" });
  let failed = $state<string | null>(null);
  /** Arrastando a barra: ela não volta para onde o vídeo está. */
  let dragging = $state<number | null>(null);

  let own = $state(m.volume != null);
  let volume = $state(m.volume ?? 100);
  const playing = $derived(m.kind === "audio" ? live.state?.audio_playback.volume : live.state?.playback.volume);

  onMount(() => {
    dialog?.showModal();
    void web?.play().catch(() => {});
    if (!moves || !inTauri) return;
    sound.init();
    void sound.refresh();
    let stopped = false;
    let unlisten: (() => void) | undefined;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let url = "";
    // Busca sempre, também na música: é como o programa sabe que a janela continua aberta.
    const look = async () => {
      const data = await api.previewFrame().catch(() => new ArrayBuffer(0));
      if (stopped) return;
      if (data.byteLength) {
        const old = url;
        frame = url = URL.createObjectURL(new Blob([data], { type: "image/jpeg" }));
        if (old) setTimeout(() => URL.revokeObjectURL(old), 1000);
      }
      timer = setTimeout(look, m.kind === "audio" ? 1000 : 60);
    };
    void (async () => {
      unlisten = await onPreview((s) => s.id === m.id && (now = s));
      if (stopped) return unlisten();
      try {
        await api.previewOpen(m.id, level());
        if (stopped) return void api.previewClose();
        void look();
      } catch (e) {
        failed = String(e);
      }
    })();
    return () => {
      stopped = true;
      clearTimeout(timer);
      unlisten?.();
      if (url) URL.revokeObjectURL(url);
      void api.previewClose().catch(() => {});
    };
  });

  /** Volume que a igreja ouviria ao projetar. */
  const level = () => (own ? volume : (playing ?? 100));

  function control(c: PreviewControl) {
    if (inTauri) return void api.previewControl(c).catch((e) => live.showError(String(e)));
    if (!web) return;
    if (c.type === "play") void web.play();
    else if (c.type === "pause") web.pause();
    else if (c.type === "seek") web.currentTime = c.ms / 1000;
    else web.volume = c.volume / 100;
  }
  const toggle = () => control({ type: now.playing ? "pause" : "play" });
  function seek(ms: number) {
    dragging = null;
    now = { ...now, position_ms: ms, ended: false };
    control({ type: "seek", ms });
  }

  let saving: ReturnType<typeof setTimeout> | undefined;
  function setVolume(on: boolean, v: number) {
    own = on;
    volume = v;
    control({ type: "volume", volume: level() });
    clearTimeout(saving);
    saving = setTimeout(save, 300);
  }
  function save() {
    saving = undefined;
    api.setMediaVolume(m.id, own ? volume : null).catch((e) => live.showError(String(e)));
  }

  function close() {
    // O volume escolhido por último, mesmo fechando logo depois.
    if (saving) {
      clearTimeout(saving);
      save();
    }
    dialog?.close();
    onclose();
  }
  async function project() {
    if (saving) {
      clearTimeout(saving);
      saving = undefined;
      await api.setMediaVolume(m.id, own ? volume : null).catch((e) => live.showError(String(e)));
    }
    dialog?.close();
    onproject();
    onclose();
  }

  function onKey(e: KeyboardEvent) {
    // Os atalhos do telão não valem aqui dentro.
    e.stopPropagation();
    const t = e.target as HTMLElement;
    if (e.key === " " && moves && t.tagName !== "BUTTON") {
      e.preventDefault();
      toggle();
    }
  }

  const EAR = {
    ok: "O som sai só pela saída do técnico.",
    unset: "Sem som: escolha por onde você quer ouvir.",
    missing: "Sem som: a saída do técnico está desligada.",
    church: "Sem som: essa é a saída da igreja. Escolha outra.",
  };
  const tech = $derived(live.general?.tech_device ?? "");
  const church = $derived(live.general?.audio_device);
  const devices = $derived([
    { value: "", label: "Nenhuma (sem som)" },
    ...sound.devices.filter((d) => d.name !== church).map((d) => ({ value: d.name, label: d.description || d.name })),
    ...(tech && !sound.devices.some((d) => d.name === tech && d.name !== church) ? [{ value: tech, label: "Saída desligada" }] : []),
  ]);
  const at = $derived(dragging ?? Math.min(now.position_ms, m.duration_ms || now.position_ms));
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<dialog class="mp" bind:this={dialog} aria-label={`Visualizar ${m.name}`} onkeydown={onKey}
  oncancel={(e) => { e.preventDefault(); close(); }}>
  <header>
    <span class="mp-ic"><Icon name="eye" size={18} /></span>
    <div class="mp-grow">
      <h2>{m.name}</h2>
      <span class="muted mp-small">Só nesta tela: nada vai para o telão.</span>
    </div>
    <button class="ghost mp-x" onclick={close} aria-label="Fechar"><Icon name="x" /></button>
  </header>

  <div class={["mp-pic", { "mp-audio": m.kind === "audio" }]}>
    {#if m.kind === "image"}
      <img src={mediaUrl(m.file)} alt={m.name} />
    {:else if failed}
      <p class="mp-err">{failed}</p>
    {:else if m.kind === "audio"}
      <Icon name="music" size={44} />
      {#if !inTauri}<audio bind:this={web} src={mediaUrl(m.file)} ontimeupdate={() => web && (now = { ...now, position_ms: web.currentTime * 1000 })}
        onplay={() => (now = { ...now, playing: true })} onpause={() => (now = { ...now, playing: false })}></audio>{/if}
    {:else if !inTauri}
      <!-- svelte-ignore a11y_media_has_caption -->
      <video bind:this={web} src={mediaUrl(m.file)} ontimeupdate={() => web && (now = { ...now, position_ms: web.currentTime * 1000 })}
        onplay={() => (now = { ...now, playing: true })} onpause={() => (now = { ...now, playing: false })}></video>
    {:else if frame ?? m.thumb}
      <img src={frame ?? mediaUrl(m.thumb!)} alt="" draggable="false" />
    {/if}
  </div>

  {#if moves && !failed}
    <div class="mp-bar">
      <button class="mp-play" onclick={toggle} aria-label={now.playing ? "Pausar" : "Tocar"}><Icon name={now.playing ? "pause" : "play"} size={16} /></button>
      <span class="mp-time">{fmtTime(at)}</span>
      <input class="range mp-grow" type="range" min="0" max={m.duration_ms || 1} value={at} disabled={!m.duration_ms}
        style:--p={`${m.duration_ms ? (at / m.duration_ms) * 100 : 0}%`} aria-label="Posição"
        oninput={(e) => (dragging = Number(e.currentTarget.value))} onchange={(e) => seek(Number(e.currentTarget.value))} />
      <span class="mp-time">{m.duration_ms ? fmtTime(m.duration_ms) : ""}</span>
    </div>

    <div class="mp-row">
      <label class="mp-own">
        <input type="checkbox" class="switch" checked={own} onchange={(e) => setVolume(e.currentTarget.checked, e.currentTarget.checked ? volume : (playing ?? 100))} />
        <span>Volume próprio ao projetar<small class="muted">{own ? "Entra no ar sempre neste volume." : "Entra no volume que estiver no controle."}</small></span>
      </label>
      <input class="range mp-vol" type="range" min="0" max="100" value={own ? volume : (playing ?? 100)} disabled={!own}
        style:--p={`${own ? volume : (playing ?? 100)}%`} aria-label="Volume ao projetar"
        oninput={(e) => setVolume(true, Number(e.currentTarget.value))} />
      <b class="mp-pct">{own ? volume : (playing ?? 100)}%</b>
    </div>

    {#if inTauri}
      <div class="mp-row">
        <span class={["mp-ear", { "mp-off": now.ear !== "ok" }]}><Icon name="volume" size={15} /> {EAR[now.ear]}</span>
        <div class="mp-dev">
          <Select value={tech} disabled={!sound.available} options={devices} title="Saída do técnico"
            onchange={(v) => live.patchGeneral({ tech_device: v || null })} />
        </div>
      </div>
    {/if}
  {/if}

  <footer>
    <button onclick={close}>Fechar</button>
    <button class="primary" onclick={project}><Icon name="play" size={14} /> {m.kind === "audio" ? "Tocar na igreja" : "Projetar"}</button>
  </footer>
</dialog>

<style>
  .mp { width: min(760px, 94vw); max-height: 94vh; padding: 0; background: var(--s1); color: var(--tx); border: 1px solid var(--bd); border-radius: 16px; }
  .mp::backdrop { background: rgba(0, 0, 0, 0.6); }
  header { display: flex; align-items: center; gap: 12px; padding: 16px 20px 12px; }
  header h2 { margin: 0; font-size: 17px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .mp-grow { flex: 1; min-width: 0; }
  .mp-small { font-size: 12px; }
  .mp-ic { width: 38px; height: 38px; display: grid; place-items: center; border-radius: 10px; background: var(--s2); color: var(--pr-l); flex: none; }
  .mp-x { width: 36px; padding: 0; }
  .mp-pic { margin: 0 20px; aspect-ratio: 16 / 9; max-height: 52vh; display: grid; place-items: center; overflow: hidden; border-radius: 12px; background: #000; }
  .mp-pic img, .mp-pic video { width: 100%; height: 100%; min-height: 0; object-fit: contain; display: block; }
  .mp-audio { aspect-ratio: auto; height: 120px; color: #4fc3f7; background: linear-gradient(135deg, #10202c, #142a3a); }
  .mp-err { margin: 0; padding: 20px; color: #fff; text-align: center; }
  .mp-bar { display: flex; align-items: center; gap: 12px; padding: 14px 20px 4px; }
  .mp-play { width: 40px; height: 40px; padding: 0; border-radius: 50%; flex: none; }
  .mp-time { min-width: 42px; font-size: 13px; color: var(--mu); font-variant-numeric: tabular-nums; text-align: center; }
  .range {
    -webkit-appearance: none; appearance: none; width: 100%; height: 6px; padding: 0; border: 0; border-radius: 999px; cursor: pointer;
    background: linear-gradient(to right, var(--pr) var(--p, 0%), var(--s3) var(--p, 0%));
  }
  .range::-webkit-slider-thumb {
    -webkit-appearance: none; appearance: none; width: 14px; height: 14px; border-radius: 50%;
    background: #fff; box-shadow: 0 1px 4px rgba(0, 0, 0, 0.45);
  }
  .range::-moz-range-thumb { width: 14px; height: 14px; border: 0; border-radius: 50%; background: #fff; }
  .range:disabled { opacity: 0.45; }
  .mp-row { display: flex; align-items: center; gap: 14px; padding: 10px 20px 0; }
  .mp-own { flex: 1; display: flex; align-items: center; gap: 12px; font-weight: 600; font-size: 14px; }
  .mp-own small { display: block; font-size: 12px; font-weight: 400; }
  .mp-vol { width: 200px; }
  .mp-pct { min-width: 44px; text-align: right; font-size: 13px; font-variant-numeric: tabular-nums; }
  .mp-ear { flex: 1; display: flex; align-items: center; gap: 8px; font-size: 13px; color: var(--mu); }
  .mp-ear.mp-off { color: var(--warn); }
  .mp-dev { width: 260px; flex: none; }
  .mp-dev :global(.ui-select) { width: 100%; }
  footer { display: flex; justify-content: flex-end; gap: 10px; padding: 18px 20px; }
</style>
