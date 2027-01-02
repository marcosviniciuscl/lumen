<script lang="ts">
  // Controle da câmera de um celular: zoom, lente, flash, foco, brilho, qualidade, bateria…
  // O que o celular conta chega a cada 2 s; o que se muda aqui aparece na hora.
  import { onMount } from "svelte";
  import { phoneControl, phoneList, type Phone, type PhoneControl, type PhoneStatus } from "../api";
  import { live } from "../live.svelte";
  import CameraFeed from "./CameraFeed.svelte";
  import Select from "./Select.svelte";
  import Icon from "./Icon.svelte";

  let { id, name, onclose }: { id: string; name: string; onclose: () => void } = $props();

  let dialog: HTMLDialogElement | undefined = $state();
  let phone = $state<Phone | null>(null);
  let gone = $state(false);
  /** O que foi mudado aqui e o celular ainda não confirmou. */
  let pending = $state<Partial<PhoneStatus>>({});
  let until = 0;
  let last = 0;
  let later: ReturnType<typeof setTimeout> | undefined;

  const s = $derived(phone?.status ? { ...phone.status, ...pending } : null);

  onMount(() => {
    dialog?.showModal();
    const load = async () => {
      const found = (await phoneList().catch(() => [])).find((p) => p.id === id) ?? null;
      gone = !found;
      phone = found;
      if (Date.now() > until) pending = {};
    };
    void load();
    const t = setInterval(() => void load(), 700);
    return () => {
      clearInterval(t);
      clearTimeout(later);
    };
  });

  function send(order: PhoneControl) {
    const { focus_lock, focus, pin, ...shown } = order;
    pending = { ...pending, ...shown, ...(focus_lock === undefined ? {} : { focus_locked: focus_lock }),
      ...(pin === undefined ? {} : { pinned: pin }) };
    until = Date.now() + 3000;
    void phoneControl(id, order).catch((e) => live.showError(String(e)));
  }

  /** Barra arrastada: no máximo uma ordem a cada décimo de segundo, e a última sempre vai. */
  function slide(order: PhoneControl) {
    clearTimeout(later);
    const now = Date.now();
    if (now - last >= 100) {
      last = now;
      send(order);
    } else later = setTimeout(() => send(order), 100);
  }

  /** Clique na imagem: focar ali. */
  function focusAt(e: MouseEvent) {
    const box = e.currentTarget as HTMLElement;
    const img = box.querySelector("img");
    if (!img?.naturalWidth) return;
    const r = box.getBoundingClientRect();
    const scale = Math.min(r.width / img.naturalWidth, r.height / img.naturalHeight);
    const w = img.naturalWidth * scale, h = img.naturalHeight * scale;
    const x = (e.clientX - r.left - (r.width - w) / 2) / w;
    const y = (e.clientY - r.top - (r.height - h) / 2) / h;
    if (x >= 0 && x <= 1 && y >= 0 && y <= 1) send({ focus: [x, y], focus_lock: false });
  }

  const PATH = { cable: "Cabo USB", srt: "Wi-Fi (SRT)", webrtc: "Wi-Fi (WebRTC)", direct: "Wi-Fi (direto)", "": "—" };
  const QUALITY = [{ value: "auto", label: "Auto" }, { value: "low", label: "Leve" }, { value: "mid", label: "Normal" }, { value: "high", label: "Alta" }];
  const FPS = [{ value: 0, label: "Da qualidade" }, { value: 30, label: "30" }, { value: 24, label: "24" }, { value: 15, label: "15" }];
  const WHITE = [
    { value: "auto", label: "Automática" }, { value: "incandescent", label: "Lâmpada amarela" }, { value: "fluorescent", label: "Fluorescente" },
    { value: "daylight", label: "Luz do dia" }, { value: "cloudy", label: "Nublado" },
  ];
  const dec = (n: number) => n.toFixed(1).replace(".", ",");
  /** Onde fica o botão da barra, de 0 a 1. */
  const part = (v: number, min: number, max: number) => (max > min ? Math.min(1, Math.max(0, (v - min) / (max - min))) : 0);
</script>

<dialog class="ph" bind:this={dialog} oncancel={(e) => { e.preventDefault(); onclose(); }}>
  <header>
    <h2>{name}</h2>
    <button class="ghost ph-close" onclick={onclose} aria-label="Fechar"><Icon name="x" /></button>
  </header>
  <div class="ph-body">
    <div class="ph-view">
      <button class="ph-feed" onclick={focusAt} disabled={!s} title="Clique para focar neste ponto">
        <CameraFeed {id} full />
      </button>
      {#if s}
        <div class="ph-info">
          <span class={{ bad: s.battery !== null && s.battery <= 20 && !s.charging }}>
            Bateria {s.battery === null ? "—" : `${s.battery}%`}{s.charging ? " (carregando)" : ""}
          </span>
          <span class={{ bad: s.temp !== null && s.temp >= 43 }}>{s.temp === null ? "" : `${Math.round(s.temp)} °C`}</span>
          <span>{PATH[s.path]}{s.path !== "cable" && s.signal !== null ? ` · sinal ${s.signal}%` : ""}</span>
          <span class={{ bad: s.weak }}>{s.fps} qps · {dec(s.kbps / 1000)} Mbit/s{s.weak ? " · rede fraca" : ""}</span>
        </div>
      {/if}
    </div>

    <div class="ph-side">
      {#if gone}
        <p class="ph-note">O celular não está conectado. Abra o modo câmera no app.</p>
      {:else if !s}
        <p class="ph-note">Esperando o celular. Se demorar, atualize o app: o controle precisa da versão 0.9.22.</p>
      {:else}
        <span class="label">Imagem</span>
        <div class="ph-row">
          <span>Câmera</span>
          <Select value={s.lens} label="Câmera" options={s.lenses.map((l) => ({ value: l.id, label: l.label }))}
            onchange={(v) => send({ lens: String(v) })} />
        </div>
        <label class="ph-row">
          <span>Zoom {dec(s.zoom)}×</span>
          <input type="range" min={s.zoom_min} max={s.zoom_max} step="0.1" value={s.zoom} disabled={s.zoom_max <= s.zoom_min}
            style:--p={part(s.zoom, s.zoom_min, s.zoom_max)}
            oninput={(e) => slide({ zoom: Number(e.currentTarget.value) })} />
        </label>
        <label class="ph-row">
          <span>Brilho {s.exposure > 0 ? "+" : ""}{s.exposure}</span>
          <input type="range" min={s.exposure_min} max={s.exposure_max} step="1" value={s.exposure} disabled={s.exposure_max <= s.exposure_min}
            style:--p={part(s.exposure, s.exposure_min, s.exposure_max)}
            oninput={(e) => slide({ exposure: Number(e.currentTarget.value) })} />
        </label>
        <div class="ph-row">
          <span>Cor do branco</span>
          <Select value={s.white} label="Cor do branco" options={WHITE} onchange={(v) => send({ white: String(v) })} />
        </div>
        <label class="ph-row">
          <span>Travar foco e brilho</span>
          <input type="checkbox" class="switch" checked={s.focus_locked} onchange={(e) => send({ focus_lock: e.currentTarget.checked })} />
        </label>
        <label class="ph-row">
          <span>Flash</span>
          <input type="checkbox" class="switch" checked={s.torch} disabled={!s.has_torch} onchange={(e) => send({ torch: e.currentTarget.checked })} />
        </label>

        <span class="label">Transmissão</span>
        <div class="ph-row">
          <span>Qualidade</span>
          <Select value={s.quality} label="Qualidade" options={QUALITY} onchange={(v) => send({ quality: String(v) })} />
        </div>
        <div class="ph-row">
          <span>Quadros por segundo</span>
          <Select value={s.fps_limit} label="Quadros por segundo" options={FPS} onchange={(v) => send({ fps_limit: Number(v) })} />
        </div>
        <span class="label">Aparelho</span>
        <label class="ph-row">
          <span>Apagar a tela do celular</span>
          <input type="checkbox" class="switch" checked={s.dark} onchange={(e) => send({ dark: e.currentTarget.checked })} />
        </label>
        {#if s.screen_locked}<p class="ph-note">Tela bloqueada, filmando. Para desbloquear, só no próprio celular.</p>{/if}
        {#if s.lock_problem === "permission"}<p class="ph-note bad">Autorize no celular para bloquear. Por enquanto, só o brilho.</p>{/if}
        {#if s.lock_problem === "camera"}<p class="ph-note bad">Este aparelho corta a câmera bloqueado: ficou só no brilho.</p>{/if}
        <label class="ph-row">
          <span>Fixar o app na tela</span>
          <input type="checkbox" class="switch" checked={s.pinned} onchange={(e) => send({ pin: e.currentTarget.checked })} />
        </label>
        <label class="ph-row">
          <span>Não perturbar</span>
          <input type="checkbox" class="switch" checked={s.quiet} onchange={(e) => send({ quiet: e.currentTarget.checked })} />
        </label>
        {#if s.quiet_problem}<p class="ph-note bad">Autorize no celular para ligar o "Não perturbar".</p>{/if}
        <button class={{ primary: s.paused }} onclick={() => send({ paused: !s.paused })}>
          {s.paused ? "Voltar a transmitir" : "Pausar a transmissão"}
        </button>
        {#if s.paused}<p class="ph-note">Pausada: o telão fica com a última imagem.</p>{/if}
      {/if}
    </div>
  </div>
</dialog>

<style>
  .ph { width: min(1100px, 94vw); height: min(760px, 92vh); padding: 0; background: var(--s1); color: var(--tx);
    border: 1px solid var(--bd); border-radius: 14px; display: flex; flex-direction: column; }
  .ph:not([open]) { display: none; }
  .ph::backdrop { background: rgba(0, 0, 0, 0.6); }
  header { display: flex; align-items: center; gap: 10px; padding: 14px 20px 8px; }
  h2 { margin: 0; flex: 1; font-size: 18px; }
  .ph-close { width: 36px; padding: 0; }
  .ph-body { flex: 1; min-height: 0; display: grid; grid-template-columns: minmax(0, 1fr) 340px; gap: 18px; padding: 0 20px 20px; }
  .ph-view { display: flex; flex-direction: column; gap: 10px; min-height: 0; }
  .ph-feed { flex: 1; min-height: 0; padding: 0; border: 0; background: #000; overflow: hidden; cursor: crosshair; }
  .ph-info { display: flex; flex-wrap: wrap; gap: 6px 18px; font-size: 13px; color: var(--mu); }
  .bad { color: var(--warn); font-weight: 600; }
  .ph-side { overflow-y: auto; display: flex; flex-direction: column; gap: 10px; padding-right: 4px; }
  .ph-side .label { margin-top: 4px; }
  .ph-row { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
  /* Desenhada aqui: a barra padrão sai borrada na WebView do Linux. */
  .ph-row input[type="range"] { -webkit-appearance: none; appearance: none; width: 170px; height: 20px; margin: 0; padding: 0; border: 0; background: transparent; cursor: pointer; }
  .ph-row input[type="range"]::-webkit-slider-runnable-track { height: 6px; border-radius: 3px;
    background: linear-gradient(to right, var(--pr) calc(9px + var(--p) * (100% - 18px)), var(--s3) calc(9px + var(--p) * (100% - 18px))); }
  .ph-row input[type="range"]::-webkit-slider-thumb { -webkit-appearance: none; appearance: none; width: 18px; height: 18px; margin-top: -6px; border-radius: 50%;
    background: #fff; border: 2px solid var(--pr); box-sizing: border-box; }
  .ph-row input[type="range"]:disabled { opacity: 0.4; cursor: default; }
  .ph-note { margin: 0; font-size: 13px; color: var(--mu); }
</style>
