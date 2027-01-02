<script lang="ts">
  // Biblioteca de vídeos, imagens, áudios e apresentações. A grade só mostra miniaturas
  // (leve até em computador fraco); vídeo toca de verdade só no telão.
  import { confirmed } from "../confirm";
  import { onMount } from "svelte";
  import { live } from "../live.svelte";
  import { api, inTauri, onMedia, type Background, type Conversion, type MediaFilter, type MediaItem } from "../api";
  import { fmtSize, fmtTime, importBrowserFiles, importPaths, mediaUrl, pickAndImport } from "../media";
  import Icon from "./Icon.svelte";
  import { openMenu, openMenuAt, type MenuEntry } from "../context.svelte";
  import CameraFeed from "./CameraFeed.svelte";
  import PresentationsView from "./PresentationsView.svelte";
  import { modules } from "../modules.svelte";
  import { isPresentation, presInbox } from "../presentations.svelte";
  import { conversions } from "../conversions.svelte";
  import MediaPreview from "./MediaPreview.svelte";

  type Mode = "videos" | "images" | "audios" | "presentations";
  // `onmode`: mostra as abas Vídeos / Imagens / Áudios (tela "Mídia").
  let {
    mode,
    selectedId = $bindable(),
    onmode,
  }: { mode: Mode; selectedId?: string | null; onmode?: (m: Mode) => void } = $props();
  const allTabs: { id: Mode; label: string; icon: string }[] = [
    { id: "videos", label: "Vídeos", icon: "video" },
    { id: "images", label: "Imagens", icon: "image" },
    { id: "audios", label: "Áudios", icon: "volume" },
    { id: "presentations", label: "Apresentações", icon: "file" },
  ];
  // Apresentações some se o módulo "Importar apresentações" estiver desligado (Plugins).
  const tabs = $derived(allTabs.filter((tb) => tb.id !== "presentations" || modules.on("import")));
  const isPres = $derived(mode === "presentations");
  let pres: PresentationsView | undefined = $state();

  const TEXT = {
    videos: { title: "Vídeos", empty: "Nenhum vídeo ainda", kind: "video", one: "vídeo", many: "vídeos" },
    images: { title: "Imagens", empty: "Nenhuma imagem ainda", kind: "image", one: "imagem", many: "imagens" },
    audios: { title: "Áudios", empty: "Nenhum áudio ainda", kind: "audio", one: "áudio", many: "áudios" },
    presentations: { title: "Apresentações", empty: "Nenhuma apresentação ainda", kind: "any", one: "apresentação", many: "apresentações" },
  } as const;
  const t = $derived(TEXT[mode]);
  const filter = $derived<MediaFilter>(mode === "presentations" ? "all" : mode);

  let items = $state<MediaItem[]>([]);
  let query = $state("");
  let picked = $state<number | null>(null);
  let busy = $state(false);
  let dragOver = $state(false);
  /** Aberto no Visualizar (só nesta janela). */
  let viewing = $state<MediaItem | null>(null);
  let renaming = $state<{ id: number; name: string } | null>(null);

  async function load() {
    if (isPres) return; // a lista de apresentações é da PresentationsView
    try {
      items = await api.listMedia(filter, query);
      if (!items.some((m) => m.id === picked)) picked = items[0]?.id ?? null;
    } catch (e) {
      live.showError(String(e));
    }
  }

  $effect(() => {
    void query;
    void filter;
    const tm = setTimeout(load, 120);
    return () => clearTimeout(tm);
  });

  onMount(() => {
    conversions.init();
    onMedia(load);
    const onErr = (e: Event) => {
      const m = (e as CustomEvent<MediaItem>).detail;
      live.showError(
        m.kind === "video"
          ? `A prévia de “${m.name}” não abre neste computador. Use “Converter para H.264” no menu ⋮ do vídeo.`
          : m.kind === "audio"
            ? `O áudio “${m.name}” não abriu. Use MP3, M4A, OGG ou WAV.`
            : `A imagem “${m.name}” não abriu. Use JPG, PNG ou WebP.`,
      );
    };
    window.addEventListener("lumen-media-error", onErr);

    // Arrastar arquivos do computador para a janela.
    let unlisten: (() => void) | undefined;
    if (inTauri && !isPres) {
      import("@tauri-apps/api/webview").then(async ({ getCurrentWebview }) => {
        unlisten = await getCurrentWebview().onDragDropEvent((ev) => {
          if (ev.payload.type === "over" || ev.payload.type === "enter") dragOver = true;
          else if (ev.payload.type === "leave") dragOver = false;
          else if (ev.payload.type === "drop") {
            dragOver = false;
            const paths = ev.payload.type === "drop" ? ev.payload.paths : [];
            // PowerPoint e PDF vão para a aba Apresentações (que converte).
            const pres = paths.find(isPresentation);
            if (pres && onmode && modules.on("import")) {
              presInbox.path = pres;
              onmode("presentations");
              return;
            }
            run(() => importPaths(paths, false));
          }
        });
      });
    }
    return () => {
      window.removeEventListener("lumen-media-error", onErr);
      unlisten?.();
    };
  });

  async function run(fn: () => Promise<{ added: MediaItem[]; skipped: [string, string][] } | null>) {
    busy = true;
    try {
      const res = await fn();
      if (!res) return;
      if (res.added.length) picked = res.added[0].id;
      if (res.skipped.length) {
        const names = res.skipped.map(([p]) => p.split(/[\\/]/).pop()).join(", ");
        live.showError(`Não importado (formato não suportado): ${names}`);
      }
    } catch (e) {
      live.showError(String(e));
    } finally {
      busy = false;
    }
  }

  function onBrowserDrop(e: DragEvent) {
    if (inTauri) return; // o Tauri entrega os caminhos pelo evento acima
    e.preventDefault();
    dragOver = false;
    const files = [...(e.dataTransfer?.files ?? [])];
    if (files.length) run(async () => importBrowserFiles(files, false));
  }

  // ----- Ações -----
  // Projetar = na hora (sai do culto num dia novo; reaproveita o que já está lá);
  // "+" = Adicionar ao culto (fica).
  async function addToService(m: MediaItem, goLive: boolean) {
    await live.send({ type: "add_media", media_id: m.id, adhoc: goLive });
    const s = await api.getState();
    const mine = s.service.items.filter((i) => i.kind === m.kind && i.source === String(m.id));
    const it = goLive ? mine.find((i) => i.adhoc) ?? mine[0] : mine[mine.length - 1];
    if (!it) return;
    selectedId = it.id;
    if (goLive) await live.send({ type: "go_live", item: it.id, slide: 0 });
  }

  function asBackground(m: MediaItem): Background {
    return m.kind === "video" ? { type: "video", file: m.file, thumb: m.thumb } : { type: "image", file: m.file };
  }
  // O que está no ar no nível 1 (foto/vídeo) ou tocando (áudio).
  const onAir = (m: MediaItem) => live.state?.live_media?.file === m.file || live.state?.live_audio?.file === m.file;

  function primary(m: MediaItem) {
    addToService(m, true);
  }

  // Configurações › Bíblia: imagem atrás dos versículos (vídeo não, distrai quem lê).
  function setBibleBackground(file: string) {
    live.patchGeneral({ text: { ...live.general!.text, bible_background: file } });
    live.showInfo("Fundo da Bíblia trocado. Para tirar: Configurações › Bíblia.");
  }
  // Configurações › Texto e slides: imagem atrás das músicas e textos.
  function setTextBackground(file: string) {
    live.patchGeneral({ text: { ...live.general!.text, text_background_on: true, text_background: file } });
    live.showInfo("Fundo das letras trocado. Para tirar: Configurações › Texto e slides.");
  }

  async function toggleLoop(m: MediaItem) {
    try {
      await api.setMediaFlags(m.id, m.background, !m.looped);
      await load();
    } catch (e) {
      live.showError(String(e));
    }
  }

  async function saveName() {
    if (!renaming) return;
    try {
      await api.renameMedia(renaming.id, renaming.name);
      renaming = null;
      await load();
    } catch (e) {
      live.showError(String(e));
    }
  }

  // ----- Converter (AV1 e outros formatos pesados → H.264) -----
  const attempt = async (fn: () => Promise<void>) => {
    try {
      await fn();
    } catch (e) {
      live.showError(String(e));
    }
  };
  const convert = (m: MediaItem) => attempt(() => api.convertMedia(m.id));
  const canConvert = (m: MediaItem) => m.kind === "video" && !!m.codec && m.codec !== "h264" && !conversions.of(m.id);
  const convLabel = { waiting: "Na fila", running: "Convertendo", ready: "Pronto: entra ao sair do telão" };
  async function deleteOriginal(m: MediaItem) {
    if (!(await confirmed(`Apagar o original de “${m.name}”? Fica só o convertido, e não dá para desfazer.`))) return;
    void attempt(() => api.deleteOriginal(m.id));
  }

  async function remove(m: MediaItem) {
    const scenes = (live.state?.scene_set.scenes ?? []).filter((sc) => sc.layers.some((l) => l.type === "photo" && l.file === m.file));
    const used = scenes.length ? ` Ela sai também das cenas: ${scenes.map((sc) => sc.name).join(", ")}.` : "";
    if (!(await confirmed(`Apagar “${m.name}” da biblioteca? O arquivo copiado para o Lumen também é apagado.${used}`))) return;
    try {
      await api.deleteMedia(m.id);
      await load();
    } catch (e) {
      live.showError(String(e));
    }
  }

  // As opções do ⋮; o botão direito mostra também as dos botões do cartão.
  const extras = (m: MediaItem): MenuEntry[] => [
    { label: "Renomear", icon: "edit", run: () => (renaming = { id: m.id, name: m.name }) },
    m.kind !== "audio" && { label: "Usar como papel de parede", icon: "monitor", run: () => live.send({ type: "set_wallpaper", wallpaper: asBackground(m) }) },
    m.kind === "image" && { label: "Usar como fundo da Bíblia", icon: "book", run: () => setBibleBackground(m.file) },
    m.kind === "image" && { label: "Usar como fundo das letras", icon: "music", run: () => setTextBackground(m.file) },
    m.kind !== "image" && { label: m.looped ? "Não repetir" : "Repetir ao terminar", icon: "repeat", run: () => toggleLoop(m) },
    canConvert(m) && { label: "Converter para H.264", icon: "zap", run: () => convert(m) },
    ...(m.original && !conversions.of(m.id)
      ? [
          { label: "Voltar ao original", icon: "restart", run: () => attempt(() => api.restoreOriginal(m.id)) },
          { label: "Apagar o original", icon: "trash", run: () => deleteOriginal(m) },
        ]
      : []),
    { label: "Apagar", icon: "trash", danger: true, run: () => remove(m) },
  ];
  const options = (m: MediaItem): MenuEntry[] => [
    { label: m.kind === "audio" ? "Tocar" : "Projetar", icon: "play", run: () => addToService(m, true) },
    { label: "Visualizar", icon: "eye", run: () => (viewing = m) },
    { label: "Adicionar ao culto", icon: "plus", run: () => addToService(m, false) },
    "-",
    ...extras(m),
  ];

  function meta(m: MediaItem) {
    const parts: string[] = [];
    if (m.kind === "video") parts.push(m.duration_ms ? fmtTime(m.duration_ms) : "vídeo");
    if (m.width) parts.push(m.height >= 2160 ? "4K" : m.height >= 1080 ? "Full HD" : `${m.width}×${m.height}`);
    if (m.size_bytes) parts.push(fmtSize(m.size_bytes));
    return parts.join(" · ");
  }

  function onKey(e: KeyboardEvent, m: MediaItem) {
    if (e.key === "Enter") {
      e.preventDefault();
      e.stopPropagation();
      primary(m);
    }
  }
</script>


{#snippet converting(m: MediaItem, c: Conversion)}
  <div class="conv" role="status" aria-label={`${convLabel[c.step]}: ${c.percent}%`}>
    <span class={["conv-ring", { "conv-wait": c.step === "waiting" }]} style:--p={`${c.percent}%`}>
      <b>{c.step === "waiting" ? "…" : `${c.percent}%`}</b>
    </span>
    <span class="conv-txt">{convLabel[c.step]}</span>
    <button class="conv-x" onclick={(e) => { e.stopPropagation(); void attempt(() => api.cancelConversion(m.id)); }} ondblclick={(e) => e.stopPropagation()}>
      Cancelar
    </button>
  </div>
{/snippet}

<div
  class={["view", { drag: dragOver }]}
  role="region"
  aria-label={t.title}
  ondragover={(e) => { if (!inTauri) { e.preventDefault(); dragOver = true; } }}
  ondragleave={() => (dragOver = false)}
  ondrop={onBrowserDrop}>
  <div class="head">
    <div>
      {#if onmode}
        <div class="tabs-row">
          <h1>Mídia</h1>
          <div class="tabs" role="tablist">
            {#each tabs as tb}
              <button role="tab" aria-selected={mode === tb.id} class={{ on: mode === tb.id }} onclick={() => onmode(tb.id)}>
                <Icon name={tb.icon} size={15} /> {tb.label}
              </button>
            {/each}
          </div>
        </div>
      {:else}
        <h1>{t.title}</h1>
      {/if}
      <div class="muted">
        {#if mode === "audios"}
          Música só toca: o telão continua mostrando o que já está. Duplo clique ou Enter toca.
        {:else if isPres}
          PowerPoint e PDF viram slides. Projetar põe no telão; → ou Próximo passa os slides. Arraste o arquivo para cá.
        {:else}
          Duplo clique ou Enter projeta. Arraste arquivos do computador para cá.
        {/if}
      </div>
    </div>
    <div class="tools">
      <div class="search">
        <Icon name="search" size={16} />
        <input bind:value={query} placeholder={`Buscar ${t.many}…`} />
      </div>
      <button class="primary" disabled={busy} onclick={() => (isPres ? pres?.importFile() : run(() => pickAndImport(t.kind, false)))}>
        <Icon name="upload" size={16} /> {busy ? "Importando…" : "Importar"}
      </button>
    </div>
  </div>

  {#if onmode && live.state?.cameras.length}
    <section class="cams" aria-label="Câmeras de celular">
      {#each live.state.cameras as c (c.id)}
        <div class={["camcard", { cur: live.state.live_camera === c.id }]}>
          <div class="camview"><CameraFeed id={c.id} live={live.perf.live_thumbnails} cover /></div>
          <div class="caminfo">
            <span class="camname"><Icon name="camera" size={14} /> {c.name}</span>
            {#if live.state.live_camera === c.id}
              <button class="sm" onclick={() => live.send({ type: "hide_camera" })}><Icon name="x" size={14} /> Tirar</button>
            {:else}
              <button class="primary sm" onclick={() => live.send({ type: "show_camera", id: c.id })}>Projetar</button>
            {/if}
          </div>
        </div>
      {/each}
    </section>
  {/if}

  {#if isPres}
    <PresentationsView bind:this={pres} {query} />
  {:else}
  {#if !items.length}
    <div class="empty">
      <div class="big"><Icon name={mode === "videos" ? "video" : mode === "images" ? "image" : mode === "audios" ? "music" : "layers"} size={34} /></div>
      <h2>{query ? "Nada encontrado" : t.empty}</h2>
      {#if !query}
        <p class="muted">
          {#if mode === "videos"}Importe vídeos MP4 ou WebM: abertura, testemunhos, avisos em vídeo.
          {:else if mode === "images"}Importe fotos e artes (JPG, PNG, WebP) para projetar no culto.
          {:else if mode === "audios"}Importe músicas (MP3, M4A, OGG, WAV): playback, fundo musical para oração e ofertório.
          {:else}Importe imagens ou vídeos curtos em loop para usar atrás das letras.{/if}
          Os arquivos são copiados para o Lumen: pode tirar o pendrive depois.
        </p>
        <button class="primary" onclick={() => run(() => pickAndImport(t.kind, false))}><Icon name="upload" size={16} /> Importar {t.many}</button>
      {/if}
    </div>
  {:else}
    <div class="grid scroll">
      {#each items as m (m.id)}
        <!-- Grupo, não botão: dentro de um botão, "Projetar", "+" e "⋮" somem para a acessibilidade. -->
        <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
        <div
          class={["card", { sel: picked === m.id }]}
          role="group"
          aria-label={m.name}
          tabindex="0"
          onclick={() => (picked = m.id)}
          ondblclick={() => primary(m)}
          oncontextmenu={(e) => { picked = m.id; openMenu(e, options(m)); }}
          onkeydown={(e) => onKey(e, m)}>
          <div class="thumb">
            {#if m.kind === "audio"}
              <div class="nothumb audio"><Icon name="music" size={30} /></div>
            {:else if m.thumb || m.kind === "image"}
              <img src={mediaUrl(m.thumb ?? m.file)} alt="" loading="lazy" decoding="async" />
            {:else}
              <div class="nothumb"><Icon name="video" size={28} /></div>
            {/if}
            {#if m.kind !== "image"}<span class="dur"><Icon name="play" size={10} /> {m.duration_ms ? fmtTime(m.duration_ms) : ""}</span>{/if}
            {#if onAir(m)}<span class="badge on-air">{m.kind === "audio" ? "TOCANDO" : "NO TELÃO"}</span>{/if}
            <div class="tags">
              {#if m.kind !== "image" && m.looped}<span class="tag" title="Repete ao terminar"><Icon name="repeat" size={10} /></span>{/if}
            </div>
            {#if conversions.of(m.id)}
              {@render converting(m, conversions.of(m.id)!)}
            {:else if m.heavy}
              <button class="conv-btn" title={`Formato ${(m.codec ?? "").toUpperCase()}: pesa para tocar. Converter para H.264 (o original fica guardado).`}
                onclick={(e) => { e.stopPropagation(); convert(m); }} ondblclick={(e) => e.stopPropagation()}>
                <Icon name="zap" size={13} /> Converter
              </button>
            {/if}
          </div>
          <div class="info">
            {#if renaming?.id === m.id}
              <!-- svelte-ignore a11y_autofocus -->
              <input class="rename" bind:value={renaming.name} autofocus
                onclick={(e) => e.stopPropagation()}
                onkeydown={(e) => { e.stopPropagation(); if (e.key === "Enter") saveName(); if (e.key === "Escape") renaming = null; }}
                onblur={saveName} />
            {:else}
              <strong title={m.name}>{m.name}</strong>
            {/if}
            <span class="muted">{meta(m)}</span>
          </div>
          <div class="actions">
            <button class="primary sm" title={m.kind === "audio" ? "Tocar agora" : "Projetar agora"} onclick={(e) => { e.stopPropagation(); addToService(m, true); }}>
                <Icon name="play" size={12} /> {m.kind === "audio" ? "Tocar" : "Projetar"}
              </button>
              <button class="sm" title="Visualizar só nesta tela: não vai para o telão" aria-label={`Visualizar ${m.name}`}
                onclick={(e) => { e.stopPropagation(); picked = m.id; viewing = m; }} ondblclick={(e) => e.stopPropagation()}>
                <Icon name="eye" size={14} />
              </button>
              <button class="sm" title="Adicionar ao culto" onclick={(e) => { e.stopPropagation(); addToService(m, false); }}>
                <Icon name="plus" size={14} />
              </button>
            <span class="spacer"></span>
            <button class="ghost sm icon" title="Mais opções" aria-label="Mais opções" aria-haspopup="menu" onclick={(e) => openMenuAt(e, extras(m))}>
              <Icon name="more" size={16} />
            </button>
          </div>
        </div>
      {/each}
    </div>
  {/if}
  {/if}

  {#if viewing}
    {#key viewing.id}
      <MediaPreview media={viewing} onproject={() => viewing && addToService(viewing, true)} onclose={() => (viewing = null)} />
    {/key}
  {/if}

  {#if dragOver}
    <div class="drop"><Icon name="upload" size={32} /><strong>Solte para importar</strong></div>
  {/if}
</div>

<style>
  .view { position: relative; height: 100%; min-width: 0; box-sizing: border-box; display: flex; flex-direction: column; gap: 16px; padding: 20px 24px; min-height: 0; }
  /* Quando a janela é estreita, a busca e o Importar descem para a linha de baixo. */
  .head { display: flex; align-items: center; flex-wrap: wrap; gap: 12px 16px; }
  .head > div:first-child { flex: 1 1 320px; min-width: 0; }
  .tools { display: flex; align-items: center; gap: 12px; flex: 0 1 auto; min-width: 0; margin-left: auto; }
  .tools .primary { flex: none; }
  h1 { margin: 0 0 4px; font-size: 24px; }
  .tabs-row { display: flex; align-items: center; flex-wrap: wrap; gap: 8px 16px; margin-bottom: 6px; }
  .tabs-row h1 { margin: 0; }
  .tabs { display: flex; gap: 4px; padding: 3px; background: var(--s1); border: 1px solid var(--bd); border-radius: 10px; }
  .tabs button { height: 30px; padding: 0 12px; border: 0; background: transparent; color: var(--mu); display: flex; align-items: center; gap: 6px; }
  .tabs button.on { background: var(--s3); color: var(--tx); }
  .spacer { flex: 1; }
  .search { display: flex; align-items: center; gap: 8px; padding-left: 12px; width: 280px; min-width: 160px; flex: 0 1 280px;
    background: var(--s1); border: 1px solid var(--bd); border-radius: var(--radius); color: var(--mu); }
  .search input { flex: 1; min-width: 0; border: 0; background: transparent; padding-left: 0; }
  .cams { display: flex; gap: 14px; overflow-x: auto; padding: 2px; flex: none; }
  .camcard { width: 260px; flex: none; border-radius: 12px; background: var(--s1); box-shadow: inset 0 0 0 1px var(--bd); overflow: hidden; }
  .camcard.cur { box-shadow: 0 0 0 2px var(--live); }
  .camview { aspect-ratio: 16 / 9; }
  .caminfo { display: flex; align-items: center; gap: 8px; padding: 8px 10px; }
  .camname { flex: 1; min-width: 0; display: flex; align-items: center; gap: 6px; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

  .grid { flex: 1; min-height: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 14px; align-content: start; padding: 2px; }
  .card { display: flex; flex-direction: column; border-radius: 12px; background: var(--s1); cursor: pointer;
    box-shadow: inset 0 0 0 1px var(--bd); outline: none; }
  .card:hover { box-shadow: inset 0 0 0 1px var(--dim); }
  .card.sel, .card:focus-visible { box-shadow: 0 0 0 2px var(--pr); }
  .thumb { position: relative; aspect-ratio: 16 / 9; border-radius: 12px 12px 0 0; overflow: hidden; background: #000; }
  .thumb img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .nothumb { height: 100%; display: grid; place-items: center; color: #666; }
  .nothumb.audio { color: #4fc3f7; background: linear-gradient(135deg, #10202c, #142a3a); }
  .dur { position: absolute; right: 8px; bottom: 8px; display: inline-flex; align-items: center; gap: 4px;
    padding: 2px 7px; border-radius: 6px; background: rgba(0, 0, 0, 0.72); color: #fff; font-size: 11px; font-weight: 700;
    font-variant-numeric: tabular-nums; }
  .badge { position: absolute; left: 8px; top: 8px; padding: 2px 8px; border-radius: 6px; font-size: 10px; font-weight: 800; letter-spacing: .06em; }
  .on-air { background: var(--live); color: #fff; }
  .conv-btn { position: absolute; right: 8px; top: 8px; height: 28px; padding: 0 10px; display: inline-flex; align-items: center; gap: 5px;
    border: 0; border-radius: 8px; background: var(--warn); color: #1a1204; font-size: 12px; font-weight: 800; }
  .conv-btn:hover { filter: brightness(1.1); }
  .conv { position: absolute; inset: 0; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 6px;
    background: rgba(5, 6, 10, 0.78); color: #fff; text-align: center; }
  .conv-ring { width: 52px; height: 52px; border-radius: 50%; display: grid; place-items: center;
    background: radial-gradient(closest-side, #0b0d13 79%, transparent 80%), conic-gradient(var(--pr-l) var(--p), rgba(255, 255, 255, 0.16) 0); }
  .conv-ring b { font-size: 13px; font-variant-numeric: tabular-nums; }
  .conv-wait { opacity: 0.7; }
  .conv-txt { font-size: 11px; font-weight: 600; padding: 0 8px; }
  .conv-x { height: 24px; padding: 0 10px; border: 0; border-radius: 7px; background: rgba(255, 255, 255, 0.14); color: #fff; font-size: 11px; }
  .tags { position: absolute; left: 8px; bottom: 8px; display: flex; gap: 4px; }
  .tag { display: inline-flex; align-items: center; padding: 2px 7px; border-radius: 6px; background: rgba(0, 0, 0, 0.72);
    color: #fff; font-size: 10px; font-weight: 700; }
  .info { display: flex; flex-direction: column; gap: 2px; padding: 10px 12px 4px; min-width: 0; }
  .info strong { font-size: 14px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .info .muted { font-size: 12px; }
  .rename { height: 30px; font-size: 14px; }
  .actions { display: flex; align-items: center; gap: 6px; padding: 6px 8px 10px 12px; }
  .sm { height: 30px; padding: 0 10px; font-size: 12px; }
  .icon { width: 30px; padding: 0; }

  .empty { flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 10px; text-align: center; }
  .empty h2 { margin: 6px 0 0; font-size: 18px; }
  .empty p { max-width: 460px; line-height: 1.6; margin: 0 0 8px; }
  .big { width: 72px; height: 72px; border-radius: 20px; display: grid; place-items: center; color: var(--pr-l);
    background: color-mix(in srgb, var(--pr) 14%, transparent); }
  .drop { position: absolute; inset: 8px; z-index: 10; display: flex; flex-direction: column; align-items: center; justify-content: center;
    gap: 10px; border-radius: 16px; border: 2px dashed var(--pr); color: var(--pr-l);
    background: color-mix(in srgb, var(--bg) 85%, transparent); pointer-events: none; }
</style>
