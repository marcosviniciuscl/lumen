<script lang="ts">
  // Centro da tela: slides do item selecionado + biblioteca de músicas.
  import { live } from "../live.svelte";
  import { api, type ChordRow, type ServiceItem, type Song, type SongSummary } from "../api";
  import { keyRoot, keysLike, stepKey } from "../chords";
  import { recent } from "../recent.svelte";
  import Icon from "./Icon.svelte";
  import { openMenu, type MenuEntry } from "../context.svelte";
  import SlideView from "./SlideView.svelte";
  import SongEditor from "./SongEditor.svelte";
  import Select from "./Select.svelte";
  import { isMediaItem } from "../media";

  let { selectedId = $bindable(), searchFocus = 0, editNow = $bindable(false) }: {
    selectedId: string | null;
    searchFocus?: number;
    /** Abre já editando a letra do item escolhido. */
    editNow?: boolean;
  } = $props();

  // Foto, vídeo e áudio (Mídia) não são letra: não aparecem aqui (no culto, abrem na Mídia).
  const item = $derived.by(() => {
    const it = live.item(selectedId);
    return it && isMediaItem(it.kind) ? null : it;
  });
  const liveCursor = $derived(live.state?.live);
  const previewCursor = $derived(live.state?.preview);
  const isLive = (i: number) => !!item && liveCursor?.item === item.id && liveCursor.slide === i;
  const isPrev = (i: number) => !!item && previewCursor?.item === item.id && previewCursor.slide === i;

  // ----- Abas da música (prancha 01): Slides, Letra, Acordes, Configurar -----
  type Tab = "slides" | "lyrics" | "chords" | "setup";
  const TABS: { id: Tab; label: string }[] = [
    { id: "slides", label: "Slides" },
    { id: "lyrics", label: "Letra" },
    { id: "chords", label: "Acordes" },
    { id: "setup", label: "Configurar" },
  ];
  let tab = $state<Tab>((localStorage.getItem("lumen-song-tab") as Tab) ?? "slides");
  $effect(() => localStorage.setItem("lumen-song-tab", tab));
  const isSong = $derived(item?.kind === "song");
  const shown = $derived<Tab>(isSong ? tab : "slides");
  const meta = $derived(item?.song);
  const curKey = $derived(meta ? meta.play_key || meta.key : "");
  const hasChords = $derived(!!item?.slides.some((s) => s.chords?.length));
  const metaLine = $derived.by(() => {
    if (!item) return "";
    if (!meta) return item.subtitle;
    const parts = item.subtitle.split(" · ");
    const extra = [curKey && `Tom ${curKey}${meta.play_key ? ` (original ${meta.key})` : ""}`].filter(Boolean) as string[];
    parts.splice(Math.max(parts.length - 1, 0), 0, ...extra);
    if (meta.bpm) parts.push(`${meta.bpm} bpm`);
    if (meta.ccli) parts.push(`CCLI ${meta.ccli}`);
    return parts.filter(Boolean).join(" · ");
  });

  function setKey(k: string) {
    if (!item || !meta) return;
    // Mesmo tom do original (mesmo que escrito diferente) = voltar ao original.
    const key = keyRoot(k) === keyRoot(meta.key) ? "" : k;
    live.send({ type: "set_song_key", item: item.id, key });
  }

  // Linhas de uma parte sem cifra (Letra, e Acordes de slide sem acordes).
  const plainRows = (text: string): ChordRow[] => text.split("\n").map((t) => ({ chords: "", text: t }));

  // O bloco no ar aparece na tela (Letra e Acordes rolam junto).
  let readEl: HTMLElement | undefined = $state();
  $effect(() => {
    void liveCursor?.slide;
    if (shown === "slides") return;
    requestAnimationFrame(() => readEl?.querySelector(".blk.live")?.scrollIntoView({ block: "nearest", behavior: "smooth" }));
  });

  // ----- Configurar: dados da música (ficam na biblioteca) -----
  let songData = $state<Song | null>(null);
  $effect(() => {
    const src = shown === "setup" && item?.source ? Number(item.source) : null;
    songData = null;
    if (src !== null) api.getSong(src).then((x) => (songData = x)).catch((e) => live.showError(String(e)));
  });
  async function saveData(patch: Partial<Song>) {
    if (!songData) return;
    const next = { ...$state.snapshot(songData), ...patch };
    try {
      await api.saveSong(next);
      songData = next;
      search();
    } catch (e) {
      live.showError(String(e));
    }
  }

  // ----- Biblioteca -----
  let query = $state("");
  let results = $state<SongSummary[]>([]);
  let picked = $state<number | null>(null);
  let searchEl: HTMLInputElement | undefined = $state();
  let editing = $state<Song | null>(null);

  async function search() {
    try {
      results = await api.searchSongs(query);
      if (!results.some((r) => r.id === picked)) picked = results[0]?.id ?? null;
    } catch (e) {
      live.showError(String(e));
    }
  }

  $effect(() => {
    void query;
    const t = setTimeout(search, 120);
    return () => clearTimeout(t);
  });

  $effect(() => {
    if (searchFocus > 0) {
      searchEl?.focus();
      searchEl?.select();
    }
  });

  // "+" da biblioteca: Adicionar ao culto (fica; a que já entrou na hora passa a ficar).
  async function add(id: number) {
    await live.send({ type: "add_song", song_id: id });
    const items = await api.getState().then((s) => s.service.items).catch(() => live.state?.service.items ?? []);
    const mine = items.filter((i) => i.kind === "song" && i.source === String(id));
    const it = mine.find((i) => !i.adhoc) ?? mine[mine.length - 1];
    if (it) selectedId = it.id;
  }

  // Um clique na biblioteca abre a música em cima (prancha 01). Se não está no culto, entra na
  // hora (sai num dia novo). A aberta só para olhar, que nem foi ao ar, sai quando abre outra.
  let browsed: string | null = null;
  const songItem = (id: number, items = live.state?.service.items ?? []) => items.find((i) => i.kind === "song" && i.source === String(id));
  async function open(id: number, project = false) {
    picked = id;
    let it = songItem(id);
    if (!it) {
      const old = browsed && live.item(browsed);
      const s = live.state;
      const untouched = old && old.adhoc && s?.live?.item !== old.id && s?.preview?.item !== old.id && !recent.get(old.id);
      if (old && untouched) await live.send({ type: "remove_item", item: old.id });
      await live.send({ type: "add_song", song_id: id, adhoc: true });
      it = songItem(id, await api.getState().then((x) => x.service.items).catch(() => undefined));
      browsed = it?.id ?? null;
    }
    if (!it) return;
    selectedId = it.id;
    if (project) await live.send({ type: "go_live", item: it.id, slide: 0 });
  }
  // A música aberta fica marcada na biblioteca.
  $effect(() => {
    const src = item?.kind === "song" ? Number(item.source) : NaN;
    if (Number.isFinite(src)) picked = src;
  });

  async function edit(id: number | null) {
    try {
      editing = id === null
        ? { id: 0, title: "", artist: "", key: "", ccli: "", bpm: 0, lyrics: "[Verso 1]\n\n[Coro]\n" }
        : await api.getSong(id);
    } catch (e) {
      live.showError(String(e));
    }
  }

  $effect(() => {
    if (!editNow) return;
    editNow = false;
    if (item?.kind === "song" && item.source) void edit(Number(item.source));
  });

  function onSearchKey(e: KeyboardEvent) {
    const i = results.findIndex((r) => r.id === picked);
    if (e.key === "ArrowDown") {
      e.preventDefault();
      picked = results[Math.min(i + 1, results.length - 1)]?.id ?? picked;
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      picked = results[Math.max(i - 1, 0)]?.id ?? picked;
    } else if (e.key === "Enter" && picked !== null) {
      e.preventDefault();
      void open(picked);
    } else if (e.key === "Escape") {
      searchEl?.blur();
    }
  }

  function clickSlide(e: MouseEvent, index: number) {
    if (!item) return;
    // Clique: ao vivo. Ctrl/Cmd + clique: só prévia.
    const type = e.ctrlKey || e.metaKey ? "preview" : "go_live";
    live.send({ type, item: item.id, slide: index });
  }
  const slideOptions = (it: ServiceItem, i: number): MenuEntry[] => [
    { label: "Projetar", icon: "play", run: () => live.send({ type: "go_live", item: it.id, slide: i }) },
    { label: "Deixar na prévia", icon: "eye", run: () => live.send({ type: "preview", item: it.id, slide: i }) },
    it.kind === "song" && !!it.source && { label: "Editar letra", icon: "edit", run: () => edit(Number(it.source)) },
  ];
</script>

<div class="view">
  <div class="slides-area scroll">
    {#if item}
      <div class="head">
        <div class="titles">
          <h1>{item.title}</h1>
          <div class="muted">{metaLine}</div>
        </div>
        {#if item.kind === "song" && item.source}
          <button onclick={() => edit(Number(item.source))}><Icon name="edit" size={16} /> Editar letra</button>
        {/if}
        <button class="primary" onclick={() => live.send({ type: "go_live", item: item.id, slide: 0 })}>
          <Icon name="play" size={14} /> Projetar
        </button>
      </div>

      {#if isSong}
        <div class="tabs" role="tablist">
          {#each TABS as t}
            <button role="tab" aria-selected={shown === t.id} class={["tab", { on: shown === t.id }]} onclick={() => (tab = t.id)}>{t.label}</button>
          {/each}
        </div>
      {/if}

      {#if shown === "slides"}
      <div class="grid">
        {#each item.slides as slide, i}
          <button class={["card", { live: isLive(i), prev: isPrev(i) }]} onclick={(e) => clickSlide(e, i)} oncontextmenu={(e) => openMenu(e, slideOptions(item, i))}>
            <div class="thumb">
              {#if live.perf.live_thumbnails}
                <SlideView {slide} wallpaper={live.state!.wallpaper} effects={live.perf.text_effects} media={item.media ?? null} />
              {:else if item.media}
                <div class="simple">{item.media.kind === "video" ? "▶ " : item.media.kind === "audio" ? "♪ " : ""}{item.title}</div>
              {:else}
                <div class="simple">{slide.text}</div>
              {/if}
              {#if isLive(i)}<span class="badge live-b">AO VIVO</span>{:else if isPrev(i)}<span class="badge prev-b">PRÓXIMO</span>{/if}
            </div>
            <div class="meta"><span>{slide.label}</span><span class="n">{i + 1}</span></div>
          </button>
        {/each}
      </div>
      <p class="hint">Clique para projetar · Ctrl + clique para só deixar na prévia · ← → passam os slides</p>
      {:else if shown === "lyrics"}
        <div class="read" bind:this={readEl}>
          {#each item.slides as slide, i}
            {#if i === 0 || item.slides[i - 1].label !== slide.label}<div class="sec">{slide.label}</div>{/if}
            <button class={["blk", "lyr", { live: isLive(i), prev: isPrev(i) }]} onclick={(e) => clickSlide(e, i)} oncontextmenu={(e) => openMenu(e, slideOptions(item, i))}>
              {slide.text || "(slide vazio)"}
            </button>
          {/each}
        </div>
      {:else if shown === "chords"}
        <div class="keybar">
          {@render keyControl()}
          {#if meta?.bpm}<span class="muted">{meta.bpm} bpm</span>{/if}
        </div>
        {#if !hasChords}
          <div class="nochords">
            <strong>Esta música ainda não tem cifra.</strong>
            <p class="muted">Em <b>Editar letra</b>, escreva os acordes na linha de cima da letra (ou cole de um site de cifras). No telão só
              aparece a letra.</p>
            {#if item.source}<button onclick={() => edit(Number(item.source))}><Icon name="edit" size={16} /> Editar letra</button>{/if}
          </div>
        {:else}
          <div class="read sheet" bind:this={readEl}>
            {#each item.slides as slide, i}
              {#if i === 0 || item.slides[i - 1].label !== slide.label}<div class="sec">{slide.label}</div>{/if}
              <button class={["blk", { live: isLive(i), prev: isPrev(i) }]} onclick={(e) => clickSlide(e, i)} oncontextmenu={(e) => openMenu(e, slideOptions(item, i))}>
                {#each slide.chords?.length ? slide.chords : plainRows(slide.text) as r}
                  {#if r.chords}<span class="ch">{r.chords}</span>{/if}
                  {#if r.text}<span class="tx">{r.text}</span>{/if}
                {/each}
              </button>
            {/each}
          </div>
        {/if}
      {:else}
        <div class="setup">
          <section class="sbox">
            <h3>Neste culto</h3>
            <div class="sfield">
              <div class="slbl"><strong>Tom</strong><small>Muda a cifra para os músicos. O telão não muda.</small></div>
              {@render keyControl()}
            </div>
          </section>
          <section class="sbox">
            <h3>Dados da música</h3>
            {#if songData}
              <label class="sfield"><div class="slbl"><strong>Artista / ministério</strong></div>
                <input value={songData.artist} onchange={(e) => saveData({ artist: e.currentTarget.value })} /></label>
              <label class="sfield"><div class="slbl"><strong>Tom da cifra</strong><small>O tom em que os acordes estão escritos.</small></div>
                <Select value={songData.key} onchange={(v) => saveData({ key: v })}
                  options={[{ value: "", label: "Não informado" }, ...keysLike(songData.key || meta?.key || "C").map((k) => ({ value: k, label: k })),
                    ...(songData.key && !keysLike(songData.key).includes(songData.key) ? [{ value: songData.key, label: songData.key }] : [])]} /></label>
              <label class="sfield"><div class="slbl"><strong>Andamento</strong><small>Batidas por minuto.</small></div>
                <input class="num" type="number" min="0" max="300" value={songData.bpm || ""} placeholder="—"
                  onchange={(e) => saveData({ bpm: Math.max(0, Math.round(Number(e.currentTarget.value) || 0)) })} /></label>
              <label class="sfield"><div class="slbl"><strong>CCLI</strong><small>Número da música na licença CCLI, se a igreja tiver.</small></div>
                <input value={songData.ccli} onchange={(e) => saveData({ ccli: e.currentTarget.value })} /></label>
              <p class="muted small">Fica salvo na biblioteca e vale para os próximos cultos. Linhas por slide e slide vazio no fim
                ficam em Configurações › Músicas.</p>
            {:else}
              <p class="muted small">Carregando…</p>
            {/if}
          </section>
        </div>
      {/if}
    {:else}
      <div class="empty">
        <h2>Nada selecionado</h2>
        <p class="muted">Clique numa música abaixo para abrir; duplo clique projeta.</p>
      </div>
    {/if}
  </div>

  <div class="library">
    <div class="lib-head">
      <strong>Biblioteca de músicas</strong>
      <span class="muted">{results.length} {results.length === 1 ? "música" : "músicas"}</span>
      <div class="search">
        <Icon name="search" size={16} />
        <input
          bind:this={searchEl}
          bind:value={query}
          onkeydown={onSearchKey}
          placeholder="Título, artista ou trecho da letra…" />
      </div>
      <button onclick={() => edit(null)}><Icon name="plus" size={16} /> Nova</button>
    </div>
    <div class="table scroll">
      {#each results as r (r.id)}
        <div
          class={["row", { picked: r.id === picked }]}
          role="button"
          tabindex="-1"
          title="Clique abre; duplo clique projeta"
          onclick={() => open(r.id)}
          ondblclick={() => open(r.id, true)}
          oncontextmenu={(e) => openMenu(e, [
            { label: "Abrir", icon: "chevronRight", run: () => open(r.id) },
            { label: "Projetar", icon: "play", run: () => open(r.id, true) },
            { label: "Adicionar ao culto", icon: "plus", run: () => add(r.id) },
            { label: "Editar letra", icon: "edit", run: () => edit(r.id) },
          ])}
          onkeydown={(e) => e.key === "Enter" && open(r.id)}>
          <span class="t">{r.title}</span>
          <span class="a muted">{r.artist}</span>
          <span class="k">{r.key}</span>
          <span class="actions">
            <button class="ghost" title="Editar" onclick={(e) => { e.stopPropagation(); edit(r.id); }}><Icon name="edit" size={14} /></button>
            <button class="ghost" title="Adicionar ao culto" onclick={(e) => { e.stopPropagation(); add(r.id); }}><Icon name="plus" size={16} /></button>
          </span>
        </div>
      {:else}
        <div class="muted none">Nenhuma música encontrada.</div>
      {/each}
    </div>
  </div>
</div>

{#snippet keyControl()}
  {#if meta && keyRoot(meta.key) !== null}
    <div class="keyctl">
      <button class="sm" title="Meio tom abaixo" onclick={() => setKey(stepKey(curKey, -1))}>−½</button>
      <Select value={stepKey(curKey, 0)} onchange={(v) => setKey(v)} label="Tom no culto"
        options={keysLike(meta.key).map((k) => ({ value: k, label: k + (keyRoot(k) === keyRoot(meta.key) ? " (original)" : "") }))} />
      <button class="sm" title="Meio tom acima" onclick={() => setKey(stepKey(curKey, 1))}>+½</button>
      {#if meta.play_key}<button class="ghost sm" onclick={() => setKey("")}>Voltar ao original</button>{/if}
    </div>
  {:else}
    <span class="muted small">Sem tom definido: informe o tom da cifra em Configurar.</span>
  {/if}
{/snippet}

{#if editing}
  <SongEditor song={editing} onclose={(changed) => { editing = null; if (changed) search(); }} />
{/if}

<style>
  .view { height: 100%; display: grid; grid-template-rows: minmax(0, 1fr) minmax(220px, 38%); }
  .slides-area { padding: 20px 24px 8px; }
  .head { display: flex; align-items: center; gap: 10px; margin-bottom: 18px; }
  .titles { flex: 1; min-width: 0; }
  h1 { margin: 0 0 4px; font-size: 24px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); gap: 14px; }
  .card {
    display: block; height: auto; padding: 4px; text-align: left;
    background: var(--s2); border: 2px solid transparent; border-radius: 12px;
  }
  .card:hover { border-color: var(--s3); }
  .card.live { border-color: var(--live); }
  .card.prev { border-color: var(--pr); }
  .thumb { position: relative; border-radius: 8px; overflow: hidden; }
  .simple {
    aspect-ratio: 16 / 9; background: #15161c; color: var(--tx); padding: 10px 12px;
    font-size: 11px; line-height: 1.35; white-space: pre-line; overflow: hidden;
    display: grid; place-items: center; text-align: center;
  }
  .badge { position: absolute; top: 6px; left: 6px; font-size: 9px; font-weight: 800; color: #fff; padding: 3px 8px; border-radius: 999px; }
  .live-b { background: var(--live); }
  .prev-b { background: var(--pr); }
  .meta { display: flex; justify-content: space-between; padding: 7px 6px 3px; font-size: 12px; font-weight: 600; color: var(--mu); }
  .card.live .meta { color: var(--live); }
  .n { color: var(--dim); }
  .hint { color: var(--dim); font-size: 12px; margin: 14px 0 0; }
  .empty { height: 100%; display: grid; place-content: center; text-align: center; }

  .tabs { display: flex; gap: 6px; margin: -4px 0 18px; }
  .tab { height: 36px; padding: 0 20px; background: transparent; color: var(--mu); font-weight: 600; border-radius: 10px; }
  .tab:hover { color: var(--tx); }
  .tab.on { background: var(--s2); color: var(--tx); }
  .read { display: flex; flex-direction: column; gap: 6px; max-width: 900px; padding-bottom: 12px; }
  .sec { font-size: 11px; font-weight: 800; letter-spacing: .08em; text-transform: uppercase; color: var(--pr-l); margin: 14px 0 2px; }
  .sec:first-child { margin-top: 0; }
  .blk {
    display: flex; flex-direction: column; align-items: flex-start; height: auto; text-align: left; gap: 0;
    padding: 10px 14px 10px 16px; border-radius: 10px; background: transparent; border-left: 3px solid transparent;
    white-space: pre-line; font-weight: 400; color: var(--tx);
  }
  .blk:hover { background: var(--s2); }
  .blk.live { border-left-color: var(--live); background: color-mix(in srgb, var(--live) 9%, transparent); }
  .blk.prev { border-left-color: var(--pr); }
  .lyr { font-size: 18px; line-height: 1.5; }
  .sheet .blk { white-space: pre; font: 15px/1.45 ui-monospace, "JetBrains Mono", "DejaVu Sans Mono", monospace; overflow-x: auto; max-width: 100%; }
  .ch { color: var(--warn); font-weight: 700; }
  .tx { color: var(--tx); }
  .keybar { display: flex; align-items: center; gap: 14px; margin: -4px 0 14px; }
  .keyctl { display: flex; align-items: center; gap: 6px; }
  .keyctl :global(.ui-select) { width: 130px; height: 34px; }
  .sm { height: 34px; padding: 0 12px; font-size: 13px; }
  .small { font-size: 12px; }
  .nochords { max-width: 560px; padding: 22px 24px; border-radius: 14px; background: var(--s1); display: flex; flex-direction: column; gap: 8px; align-items: flex-start; }
  .nochords p { margin: 0 0 6px; line-height: 1.5; }
  .setup { display: grid; grid-template-columns: repeat(auto-fit, minmax(360px, 1fr)); gap: 18px; align-items: start; max-width: 1000px; }
  .sbox { background: var(--s1); border-radius: 14px; padding: 18px 20px; display: flex; flex-direction: column; gap: 14px; }
  .sbox h3 { margin: 0; font-size: 15px; }
  .sfield { display: flex; flex-direction: row; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 10px 16px; font-size: 14px; color: var(--tx); }
  .slbl { flex: 1 1 180px; display: flex; flex-direction: column; gap: 2px; }
  .slbl small { color: var(--mu); font-size: 12px; font-weight: 400; }
  .sfield input, .sfield :global(.ui-select) { width: 200px; height: 38px; }
  .sfield .num { width: 100px; }

  .library {
    margin: 0 24px 20px; background: var(--s1); border-radius: 14px;
    display: flex; flex-direction: column; min-height: 0;
  }
  .lib-head { display: flex; align-items: center; gap: 14px; padding: 14px 16px; }
  .lib-head strong { font-size: 15px; }
  .search {
    flex: 1; display: flex; align-items: center; gap: 8px; margin-left: auto; max-width: 420px;
    background: var(--bg); border: 1px solid var(--bd); border-radius: 10px; padding-left: 12px; color: var(--dim);
  }
  .search:focus-within { border-color: var(--pr); }
  .search input { flex: 1; border: 0; background: transparent; padding-left: 0; }
  .table { flex: 1; padding: 0 8px 8px; }
  .row {
    display: grid; grid-template-columns: 2fr 1.4fr 48px 80px; align-items: center; gap: 12px;
    padding: 0 10px; height: 38px; border-radius: 8px; cursor: default;
  }
  .row:hover { background: var(--s2); }
  .row.picked { background: color-mix(in srgb, var(--pr) 14%, transparent); }
  .t { font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .a { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .k { font-weight: 700; }
  .actions { display: flex; justify-content: flex-end; gap: 2px; opacity: 0; }
  .row:hover .actions, .row.picked .actions { opacity: 1; }
  .actions button { width: 30px; height: 30px; padding: 0; }
  .none { padding: 16px; }
</style>
