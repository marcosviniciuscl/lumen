<script lang="ts">
  // Mexer numa página do navegador embutido: endereço, voltar, recarregar,
  // "Só o vídeo", som e a própria página. Clicar, rolar e digitar na imagem
  // vai para a página; no telão o mouse nunca aparece.
  import { api, type BrowserInfo, type BrowserInput } from "../api";
  import { live } from "../live.svelte";
  import { shortUrl } from "../sources";
  import CameraFeed from "./CameraFeed.svelte";
  import Icon from "./Icon.svelte";

  let { src }: { src: BrowserInfo } = $props();

  const st = $derived(src.state);
  let url = $state("");
  let editing = $state(false);
  $effect(() => {
    const u = st?.url || src.url;
    if (!editing) url = u;
  });

  const run = (p: Promise<unknown>) => p.catch((e) => live.showError(String(e)));
  const ctl = (op: "back" | "forward" | "reload" | "video") => run(api.browserControl(src.id, op));

  // Volume (como no mixer da tela Cenas). Vai ao Lumen 120 ms depois de parar.
  let vol = $state<number | null>(null);
  let volTimer: ReturnType<typeof setTimeout> | undefined;
  const shownVol = $derived(vol ?? (src.muted ? 0 : src.volume));
  function setVol(v: number, done = false) {
    vol = v;
    clearTimeout(volTimer);
    const send = () => run(api.browserAudio(src.id, { volume: v, muted: v > 0 ? false : undefined }));
    if (done) {
      send();
      vol = null;
    } else volTimer = setTimeout(send, 120);
  }

  function go(e: SubmitEvent) {
    e.preventDefault();
    editing = false;
    if (url.trim()) run(api.browserControl(src.id, "nav", { url }));
    (document.activeElement as HTMLElement | null)?.blur();
  }

  // ---- Mouse e teclado na imagem ----
  let view: HTMLDivElement | undefined = $state();
  let lastMove = 0;
  const mods = (e: MouseEvent | KeyboardEvent) =>
    [e.ctrlKey && "control", e.shiftKey && "shift", e.altKey && "alt", e.metaKey && "meta"].filter(Boolean) as string[];
  function at(e: MouseEvent) {
    const r = view!.getBoundingClientRect();
    return { x: Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)), y: Math.min(1, Math.max(0, (e.clientY - r.top) / r.height)) };
  }
  const button = (b: number) => (b === 1 ? "middle" : b === 2 ? "right" : "left");
  const input = (ev: BrowserInput) => api.browserInput(src.id, ev).catch(() => {});

  function down(e: PointerEvent) {
    view?.focus();
    view?.setPointerCapture(e.pointerId);
    input({ type: "down", ...at(e), button: button(e.button), clicks: Math.max(1, e.detail), mods: mods(e) });
  }
  function up(e: PointerEvent) {
    input({ type: "up", ...at(e), button: button(e.button), clicks: Math.max(1, e.detail), mods: mods(e) });
  }
  function move(e: PointerEvent) {
    const now = performance.now();
    if (now - lastMove < 33) return;
    lastMove = now;
    input({ type: "move", ...at(e), mods: mods(e) });
  }
  function wheel(e: WheelEvent) {
    e.preventDefault();
    const k = e.deltaMode === 1 ? 40 : e.deltaMode === 2 ? 400 : 1;
    input({ type: "wheel", ...at(e), dx: e.deltaX * k, dy: e.deltaY * k, mods: mods(e) });
  }
  function key(e: KeyboardEvent) {
    if (["Control", "Shift", "Alt", "Meta", "AltGraph", "CapsLock"].includes(e.key) || e.isComposing) return;
    // As teclas são da página (não passam slide nem abrem a busca).
    e.preventDefault();
    e.stopPropagation();
    const printable = e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey;
    input({ type: "key", key: e.key.length === 1 ? e.key.toUpperCase() : e.key, text: printable ? e.key : undefined, mods: mods(e) });
  }
</script>

<div class="bc">
  <form class="bc-bar" onsubmit={go}>
    <button type="button" class="bc-ic" title="Voltar" aria-label="Voltar" disabled={!st?.can_back} onclick={() => ctl("back")}>
      <span class="bc-flip"><Icon name="play" size={14} /></span>
    </button>
    <button type="button" class="bc-ic" title="Avançar" aria-label="Avançar" disabled={!st?.can_forward} onclick={() => ctl("forward")}>
      <Icon name="play" size={14} />
    </button>
    <button type="button" class="bc-ic" title="Recarregar" aria-label="Recarregar" disabled={!src.on} onclick={() => ctl("reload")}>
      <Icon name="restart" size={15} />
    </button>
    <input class="bc-url" bind:value={url} placeholder="Endereço ou busca" spellcheck="false"
      onfocus={(e) => { editing = true; e.currentTarget.select(); }} onblur={() => (editing = false)} />
    <button type="button" class={["bc-opt", { on: st?.video_only }]} disabled={!src.on} onclick={() => ctl("video")}
      title="Deixa só o vídeo da página no quadro (de novo: volta à página)">
      <Icon name="video" size={15} /> Só o vídeo
    </button>
    <span class="bc-snd" title={src.air ? "No ar: o som sai pelo aparelho escolhido em Vídeos e imagens" : "Fora do ar: a página fica sem som até ir ao ar (como no OBS)"}>
      <button type="button" class={["bc-ic", { off: src.muted }]} aria-label={src.muted ? "Ligar o som" : "Sem som"}
        onclick={() => run(api.browserAudio(src.id, { muted: !src.muted }))}>
        <Icon name={src.muted || src.volume === 0 ? "volumeOff" : "volume"} size={15} />
      </button>
      <input class="bc-vol" type="range" min="0" max="100" value={shownVol} style:--p={`${shownVol}%`} aria-label="Volume da página"
        oninput={(e) => setVol(+e.currentTarget.value)} onchange={(e) => setVol(+e.currentTarget.value, true)} />
      <span class={["bc-air", { on: src.air }]}>{src.muted ? "mudo" : src.air ? `${shownVol}%` : "fora do ar"}</span>
    </span>
  </form>
  <div class="bc-stage">
  <!-- A página inteira é a área de mexer (mouse, rodinha e teclado vão para ela). -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div class="bc-view" bind:this={view} role="application" aria-label="Página {src.name}" tabindex="0"
    onpointerdown={down} onpointerup={up} onpointermove={move} onpointerleave={(e) => input({ type: "leave", ...at(e) })}
    onwheel={wheel} onkeydown={key} oncontextmenu={(e) => e.preventDefault()}>
    {#if src.on}
      <CameraFeed id={src.camera} full />
    {:else}
      <div class="bc-off">Página desligada</div>
    {/if}
    {#if st?.loading}<span class="bc-load">Carregando…</span>{/if}
  </div>
  </div>
  <p class="bc-note">
    {#if st?.title}<b>{st.title}</b> · {/if}{shortUrl(st?.url || src.url)}
    <span class="bc-dim">· Clique na imagem para mexer na página (rolar, clicar, digitar). O mouse não aparece no telão.</span>
  </p>
</div>

<style>
  .bc { flex: 1; display: flex; flex-direction: column; gap: 10px; min-height: 0; }
  /* A página fica sempre 16:9, do maior tamanho que couber. */
  .bc-stage { flex: 1; min-height: 160px; container-type: size; display: grid; place-items: center; }
  .bc-bar { display: flex; align-items: center; gap: 6px; flex-shrink: 0; }
  .bc-ic { width: 34px; height: 34px; padding: 0; display: grid; place-items: center; flex-shrink: 0; }
  .bc-flip { display: grid; transform: scaleX(-1); }
  .bc-url { flex: 1; min-width: 120px; height: 34px; font-size: 13px; }
  .bc-opt { height: 34px; padding: 0 12px; font-size: 12px; display: inline-flex; align-items: center; gap: 6px; flex-shrink: 0; }
  .bc-opt.on { color: var(--ok); box-shadow: inset 0 0 0 1px var(--ok); background: color-mix(in srgb, var(--ok) 14%, transparent); }
  .bc-ic.off { color: var(--live); }
  .bc-snd { display: inline-flex; align-items: center; gap: 6px; flex-shrink: 0; }
  .bc-air { font-size: 12px; color: var(--mu); min-width: 64px; font-variant-numeric: tabular-nums; }
  .bc-air.on { color: var(--ok); }
  .bc-vol {
    -webkit-appearance: none; appearance: none; width: 96px; height: 5px; padding: 0; border: 0; border-radius: 999px; cursor: pointer;
    background: linear-gradient(to right, var(--pr) var(--p, 0%), var(--s3) var(--p, 0%));
  }
  .bc-vol::-webkit-slider-thumb {
    -webkit-appearance: none; appearance: none; width: 13px; height: 13px; border-radius: 50%; background: #fff; box-shadow: 0 1px 4px rgba(0, 0, 0, 0.45);
  }
  .bc-vol::-moz-range-thumb { width: 13px; height: 13px; border: 0; border-radius: 50%; background: #fff; }
  .bc-view { position: relative; width: min(100cqw, 100cqh * 16 / 9); aspect-ratio: 16 / 9; border-radius: 10px; overflow: hidden; background: #000;
    cursor: default; outline: none; touch-action: none; }
  .bc-view:focus-visible, .bc-view:focus { box-shadow: 0 0 0 2px var(--pr); }
  .bc-off { position: absolute; inset: 0; display: grid; place-items: center; color: var(--dim); font-size: 14px; }
  .bc-load { position: absolute; top: 10px; right: 10px; padding: 4px 9px; border-radius: 6px; background: rgba(0, 0, 0, 0.7); color: #fff; font-size: 11px; }
  .bc-note { margin: 0; font-size: 12px; color: var(--mu); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; flex-shrink: 0; }
  .bc-note b { color: var(--tx); font-weight: 600; }
  .bc-dim { color: var(--dim); }
</style>
