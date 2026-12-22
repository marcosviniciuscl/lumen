<script lang="ts">
  // Importar apresentação (prancha 09), dentro de Mídia › Apresentações. PowerPoint, ODP,
  // Keynote exportado ou PDF viram slides, em imagem (fiel ao original) ou em texto, e ficam
  // guardados na mídia. Quem trata arrastar arquivos é a lista (PresentationsView).
  import { onDestroy, untrack } from "svelte";
  import { live } from "../live.svelte";
  import { api, inTauri, type Converted } from "../api";
  import { mediaUrl } from "../media";
  import { pickPresentation } from "../presentations.svelte";
  import Icon from "./Icon.svelte";
  import SlideView from "./SlideView.svelte";

  // `request`: arquivo para converter (escolhido ou solto na janela); objeto novo a cada pedido.
  let { request = null, onclose }: { request?: { path: string } | null; onclose: () => void } = $props();

  let mode = $state<"image" | "text">((localStorage.getItem("lumen-import-mode") as "image" | "text") ?? "image");
  $effect(() => localStorage.setItem("lumen-import-mode", mode));
  let file = $state<string | null>(null);
  let busy = $state(false);
  let error = $state<string | null>(null);
  let result = $state<Converted | null>(null);
  let skipped = $state<Set<number>>(new Set());

  const name = (p: string) => p.split(/[\\/]/).pop() ?? p;

  $effect(() => {
    const r = request;
    if (r) untrack(() => convert(r.path));
  });

  // Conversão que não foi guardada: apaga as imagens geradas.
  function discard() {
    if (result) api.discardPresentation(result.slides).catch(() => {});
    result = null;
  }
  onDestroy(discard);

  async function convert(path: string) {
    discard();
    file = path;
    busy = true;
    error = null;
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
    const p = await pickPresentation();
    if (p) convert(p);
  }

  function toggle(i: number) {
    const n = new Set(skipped);
    if (n.has(i)) n.delete(i);
    else n.add(i);
    skipped = n;
  }

  async function save(project: boolean) {
    if (!result) return;
    const keep = result.slides.filter((_, i) => !skipped.has(i));
    try {
      const p = await api.savePresentation(result.title, result.slides, keep, result.size);
      result = null;
      file = null;
      if (project) await live.send({ type: "show_presentation", id: p.id });
      live.showInfo(`“${p.title}” está na Mídia com ${keep.length} slides.`);
      onclose();
    } catch (e) {
      live.showError(String(e));
    }
  }
</script>

<div class="iview scroll">
  <div class="ihead">
    <button class="ghost sm" onclick={() => { discard(); onclose(); }}><Icon name="chevronLeft" size={16} /> Apresentações</button>
    <div>
      <h2>Importar apresentação</h2>
      <p class="muted">PowerPoint (.pptx, .ppt, .odp), PDF e Keynote exportado. Arraste o arquivo para cá ou clique para escolher.</p>
    </div>
  </div>

  <div class="grid">
    <div class="col">
      <button class="drop" onclick={choose} disabled={!inTauri || busy}>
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
          <button onclick={() => { discard(); file = null; }}>Cancelar</button>
          <button disabled={skipped.size === result.slides.length} onclick={() => save(false)}><Icon name="plus" size={16} /> Salvar na mídia</button>
          <button class="primary" disabled={skipped.size === result.slides.length} onclick={() => save(true)}><Icon name="play" size={14} /> Salvar e projetar</button>
        </div>
      {:else}
        <div class="empty"><Icon name="file" size={40} /><span>Os slides aparecem aqui depois da conversão.</span></div>
      {/if}
    </div>
  </div>
</div>

<style>
  .iview { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 20px; }
  .iview > * { flex-shrink: 0; }
  .ihead { display: flex; flex-direction: column; align-items: flex-start; gap: 10px; }
  h2 { margin: 0 0 4px; font-size: 22px; font-weight: 800; }
  .ihead p { margin: 0; font-size: 14px; }
  .grid { display: grid; grid-template-columns: minmax(300px, 420px) minmax(0, 1fr); gap: 32px; align-items: start; }
  .col { display: flex; flex-direction: column; gap: 14px; }
  .label { font-size: 11px; font-weight: 800; letter-spacing: 0.12em; color: var(--dim); text-transform: uppercase; margin-top: 10px; }
  .small { font-size: 12px; }
  .drop { height: 260px; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 10px; border-radius: 16px;
    border: 2px dashed var(--pr); background: transparent; }
  .up { width: 64px; height: 64px; border-radius: 16px; display: grid; place-items: center; background: color-mix(in srgb, var(--pr) 22%, transparent);
    color: var(--pr-l); margin-bottom: 14px; }
  .drop b { font-size: 18px; }
  .tags { display: flex; gap: 8px; margin-top: 18px; }
  .tags i { font-style: normal; font-size: 11px; font-weight: 700; padding: 5px 10px; border-radius: 999px; background: var(--s2); color: var(--mu); }
  .opt { height: auto; display: flex; gap: 14px; align-items: flex-start; justify-content: flex-start; text-align: left; padding: 22px 20px; border-radius: 14px;
    background: var(--s1); border: 2px solid transparent; }
  .opt.on { border-color: var(--pr); }
  .opt b { display: block; font-size: 15px; margin-bottom: 6px; }
  .opt small { color: var(--mu); font-size: 13px; line-height: 1.45; }
  .radio { width: 18px; height: 18px; border-radius: 50%; background: var(--s3); flex: none; margin-top: 1px; box-sizing: border-box; }
  .opt.on .radio { background: #fff; border: 5px solid var(--pr); }
  .sm { align-self: flex-start; height: 32px; font-size: 12px; }
  .panel { min-height: 480px; display: flex; flex-direction: column; gap: 16px; padding: 24px; border-radius: 16px; background: var(--s1); }
  .fhead { display: flex; align-items: center; gap: 14px; color: var(--live); }
  .fhead div { display: flex; flex-direction: column; gap: 3px; color: var(--tx); flex: 1; }
  .fhead b { font-size: 17px; }
  .ok { padding: 4px 12px; border-radius: 999px; font-size: 12px; font-weight: 700; color: var(--ok); background: color-mix(in srgb, var(--ok) 15%, transparent); }
  .err { color: var(--live); font-size: 13px; }
  .bar { height: 5px; border-radius: 3px; background: var(--s3); overflow: hidden; }
  .bar i { display: block; height: 100%; width: 100%; background: var(--ok); }
  .bar i.run { width: 40%; background: var(--pr); animation: run 1.2s ease-in-out infinite; }
  @keyframes run { from { transform: translateX(-100%); } to { transform: translateX(250%); } }
  .slides { display: grid; grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); gap: 14px; overflow-y: auto; max-height: 560px; padding: 2px; }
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
  .foot button { height: 44px; padding: 0 18px; display: inline-flex; align-items: center; gap: 6px; }
  .grow { flex: 1; }
  .empty { flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 12px; color: var(--dim); }
</style>
