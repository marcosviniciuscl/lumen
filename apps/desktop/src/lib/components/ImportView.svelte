<script lang="ts">
  // Importar apresentação (prancha 09): PowerPoint, ODP, Keynote exportado ou
  // PDF viram slides do Lumen, em imagem (fiel ao original) ou em texto.
  import { onMount } from "svelte";
  import { live } from "../live.svelte";
  import { api, inTauri, type Presentation } from "../api";
  import { mediaUrl } from "../media";
  import Icon from "./Icon.svelte";
  import SlideView from "./SlideView.svelte";

  let mode = $state<"image" | "text">((localStorage.getItem("lumen-import-mode") as "image" | "text") ?? "image");
  $effect(() => localStorage.setItem("lumen-import-mode", mode));
  let file = $state<string | null>(null);
  let busy = $state(false);
  let error = $state<string | null>(null);
  let result = $state<Presentation | null>(null);
  let skipped = $state<Set<number>>(new Set());
  let over = $state(false);

  const exts = ["pptx", "ppt", "pps", "ppsx", "odp", "key", "pdf"];
  const name = (p: string) => p.split(/[\\/]/).pop() ?? p;

  async function convert(path: string) {
    file = path;
    busy = true;
    error = null;
    result = null;
    skipped = new Set();
    try {
      result = await api.importPresentation(path, mode);
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  async function choose() {
    if (!inTauri) return;
    const { open } = await import("@tauri-apps/plugin-dialog");
    const p = await open({ multiple: false, filters: [{ name: "Apresentações", extensions: exts }] });
    if (typeof p === "string") convert(p);
  }

  onMount(() => {
    if (!inTauri) return;
    let stop: (() => void) | undefined;
    import("@tauri-apps/api/webview").then(({ getCurrentWebview }) =>
      getCurrentWebview()
        .onDragDropEvent((e) => {
          if (e.payload.type === "over") over = true;
          else if (e.payload.type === "leave") over = false;
          else if (e.payload.type === "drop") {
            over = false;
            const p = e.payload.paths.find((x) => exts.includes(x.split(".").pop()?.toLowerCase() ?? ""));
            if (p) convert(p);
            else if (e.payload.paths.length) error = "Formato não suportado: use PowerPoint, ODP, Keynote exportado ou PDF.";
          }
        })
        .then((u) => (stop = u)),
    );
    return () => stop?.();
  });

  function toggle(i: number) {
    const n = new Set(skipped);
    if (n.has(i)) n.delete(i);
    else n.add(i);
    skipped = n;
  }

  function add() {
    if (!result) return;
    const slides = result.slides.filter((_, i) => !skipped.has(i));
    live.send({ type: "add_presentation", title: result.title, slides });
    live.showInfo(`“${result.title}” entrou no culto com ${slides.length} slides.`);
    result = null;
    file = null;
  }
</script>

<div class="view scroll">
  <div class="head">
    <h1>Importar apresentação</h1>
    <p class="muted">PowerPoint (.pptx, .ppt, .odp), PDF e Keynote exportado. Arraste o arquivo para cá ou clique para escolher.</p>
  </div>

  <div class="grid">
    <div class="col">
      <button class={["drop", { over }]} onclick={choose} disabled={!inTauri || busy}>
        <span class="up"><Icon name="upload" size={26} /></span>
        <b>{busy ? "Convertendo…" : "Solte o arquivo aqui"}</b>
        <span class="muted small">{inTauri ? "ou clique para escolher · até 500 MB" : "Disponível no programa do computador (não na demonstração)"}</span>
        <span class="tags">{#each ["PPTX", "PDF", "ODP", "KEY*"] as t}<i>{t}</i>{/each}</span>
      </button>

      <span class="label">Como importar</span>
      <button class={["opt", { on: mode === "image" }]} onclick={() => (mode = "image")}>
        <span class="radio"></span>
        <span><b>Fiel ao original (imagem)</b><small>Cada slide vira uma imagem Full HD. Fica idêntico ao PowerPoint. Ideal para pregações prontas.</small></span>
      </button>
      <button class={["opt", { on: mode === "text" }]} onclick={() => (mode = "text")}>
        <span class="radio"></span>
        <span><b>Texto editável</b><small>Extrai o texto de cada slide para slides do Lumen, com o seu tema. Ideal para letras e avisos.</small></span>
      </button>
      {#if file && !busy}<button class="sm" onclick={() => convert(file!)}>Converter de novo neste modo</button>{/if}
      <p class="muted small">* Keynote: exporte para PowerPoint ou PDF no próprio Keynote antes. A conversão usa o LibreOffice e o poppler
        (pdftoppm/pdftotext), sem abrir janelas.</p>
    </div>

    <div class="panel">
      {#if busy}
        <div class="fhead"><Icon name="file" size={22} /><div><b>{name(file ?? "")}</b><span class="muted small">Convertendo… pode levar alguns segundos.</span></div></div>
        <div class="bar"><i class="run"></i></div>
      {:else if error}
        <div class="fhead"><Icon name="file" size={22} /><div><b>{file ? name(file) : "Arquivo"}</b><span class="err">{error}</span></div></div>
      {:else if result}
        <div class="fhead">
          <Icon name="file" size={22} />
          <div>
            <b>{name(file ?? result.title)}</b>
            <span class="muted small">{result.slides.length} slides · {(result.size / 1048576).toFixed(1)} MB · convertido em {(result.ms / 1000).toFixed(1)} s ({result.tools})</span>
          </div>
          <span class="ok">✓ Pronto</span>
        </div>
        <div class="bar"><i></i></div>
        <div class="slides">
          {#each result.slides as sl, i}
            <button class={["sl", { off: skipped.has(i) }]} onclick={() => toggle(i)} title={skipped.has(i) ? "Fora (clique para incluir)" : "Clique para deixar de fora"}>
              <span class="th">
                {#if sl.image}<img src={mediaUrl(sl.image)} alt="" loading="lazy" />
                {:else}<SlideView slide={sl} wallpaper={live.state?.wallpaper ?? { type: "color", color: "#000" }} />{/if}
              </span>
              <span class="n"><span>{i + 1}</span><span class="lb">{sl.label}</span>{#if skipped.has(i)}<em>fora</em>{/if}</span>
            </button>
          {/each}
        </div>
        <div class="foot">
          <span class="muted small">{skipped.size ? `${skipped.size} fora · ` : ""}clique num slide para deixar de fora</span>
          <span class="grow"></span>
          <button onclick={() => { result = null; file = null; }}>Cancelar</button>
          <button class="primary" disabled={skipped.size === result.slides.length} onclick={add}><Icon name="plus" size={16} /> Adicionar ao culto</button>
        </div>
      {:else}
        <div class="empty"><Icon name="file" size={40} /><span>Os slides aparecem aqui depois da conversão.</span></div>
      {/if}
    </div>
  </div>
</div>

<style>
  .view { height: 100%; box-sizing: border-box; padding: 24px 40px; display: flex; flex-direction: column; gap: 22px; }
  .view > * { flex-shrink: 0; }
  h1 { margin: 0 0 6px; font-size: 28px; font-weight: 800; }
  .head p { margin: 0; font-size: 14px; }
  .grid { display: grid; grid-template-columns: 560px minmax(0, 1fr); gap: 40px; align-items: start; }
  .col { display: flex; flex-direction: column; gap: 14px; }
  .label { font-size: 11px; font-weight: 800; letter-spacing: 0.12em; color: var(--dim); text-transform: uppercase; margin-top: 10px; }
  .small { font-size: 12px; }
  .drop { height: 300px; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 10px; border-radius: 16px;
    border: 2px dashed var(--pr); background: transparent; }
  .drop.over { background: color-mix(in srgb, var(--pr) 12%, transparent); }
  .up { width: 64px; height: 64px; border-radius: 16px; display: grid; place-items: center; background: color-mix(in srgb, var(--pr) 22%, transparent);
    color: var(--pr-l); margin-bottom: 14px; }
  .drop b { font-size: 18px; }
  .tags { display: flex; gap: 8px; margin-top: 18px; }
  .tags i { font-style: normal; font-size: 11px; font-weight: 700; padding: 5px 10px; border-radius: 999px; background: var(--s2); color: var(--mu); }
  .opt { height: auto; display: flex; gap: 14px; align-items: flex-start; text-align: left; padding: 22px 20px; border-radius: 14px;
    background: var(--s1); border: 2px solid transparent; }
  .opt.on { border-color: var(--pr); }
  .opt b { display: block; font-size: 15px; margin-bottom: 6px; }
  .opt small { color: var(--mu); font-size: 13px; line-height: 1.45; }
  .radio { width: 18px; height: 18px; border-radius: 50%; background: var(--s3); flex: none; margin-top: 1px; box-sizing: border-box; }
  .opt.on .radio { background: #fff; border: 5px solid var(--pr); }
  .sm { align-self: flex-start; height: 32px; font-size: 12px; }
  .panel { min-height: 640px; display: flex; flex-direction: column; gap: 16px; padding: 24px; border-radius: 16px; background: var(--s1); }
  .fhead { display: flex; align-items: center; gap: 14px; color: var(--live); }
  .fhead div { display: flex; flex-direction: column; gap: 3px; color: var(--tx); flex: 1; }
  .fhead b { font-size: 17px; }
  .ok { padding: 4px 12px; border-radius: 999px; font-size: 12px; font-weight: 700; color: var(--ok); background: color-mix(in srgb, var(--ok) 15%, transparent); }
  .err { color: var(--live); font-size: 13px; }
  .bar { height: 5px; border-radius: 3px; background: var(--s3); overflow: hidden; }
  .bar i { display: block; height: 100%; width: 100%; background: var(--ok); }
  .bar i.run { width: 40%; background: var(--pr); animation: run 1.2s ease-in-out infinite; }
  @keyframes run { from { transform: translateX(-100%); } to { transform: translateX(250%); } }
  .slides { display: grid; grid-template-columns: repeat(auto-fill, minmax(230px, 1fr)); gap: 16px; overflow-y: auto; max-height: 640px; padding: 2px; }
  .sl { height: auto; display: flex; flex-direction: column; gap: 8px; padding: 6px; border-radius: 12px; background: var(--s2); text-align: left;
    border: 2px solid transparent; }
  .sl:hover { border-color: var(--pr); }
  .sl.off { opacity: 0.4; }
  .th { display: block; aspect-ratio: 16 / 9; border-radius: 8px; overflow: hidden; background: #000; }
  .th img { width: 100%; height: 100%; object-fit: contain; display: block; }
  .n { display: flex; gap: 8px; font-size: 12px; color: var(--mu); padding: 0 4px 4px; }
  .lb { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .n em { font-style: normal; color: var(--live); font-weight: 700; }
  .foot { margin-top: auto; display: flex; align-items: center; gap: 12px; }
  .foot button { height: 46px; padding: 0 24px; display: inline-flex; align-items: center; gap: 6px; }
  .grow { flex: 1; }
  .empty { flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 12px; color: var(--dim); }
</style>
