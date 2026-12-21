<script lang="ts">
  // Centro da tela: slides do item selecionado + biblioteca de músicas.
  import { live } from "../live.svelte";
  import { api, type Song, type SongSummary } from "../api";
  import Icon from "./Icon.svelte";
  import SlideView from "./SlideView.svelte";
  import SongEditor from "./SongEditor.svelte";

  let { selectedId = $bindable(), searchFocus = 0 }: { selectedId: string | null; searchFocus?: number } = $props();

  const item = $derived(live.item(selectedId));
  const liveCursor = $derived(live.state?.live);
  const previewCursor = $derived(live.state?.preview);
  const isLive = (i: number) => !!item && liveCursor?.item === item.id && liveCursor.slide === i;
  const isPrev = (i: number) => !!item && previewCursor?.item === item.id && previewCursor.slide === i;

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

  async function add(id: number) {
    await live.send({ type: "add_song", song_id: id });
    const items = live.state?.service.items ?? [];
    if (items.length) selectedId = items[items.length - 1].id;
  }

  async function edit(id: number | null) {
    try {
      editing = id === null
        ? { id: 0, title: "", artist: "", key: "", ccli: "", lyrics: "[Verso 1]\n\n[Coro]\n" }
        : await api.getSong(id);
    } catch (e) {
      live.showError(String(e));
    }
  }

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
      add(picked);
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
</script>

<div class="view">
  <div class="slides-area scroll">
    {#if item}
      <div class="head">
        <div class="titles">
          <h1>{item.title}</h1>
          <div class="muted">{item.subtitle}</div>
        </div>
        {#if item.kind === "song" && item.source}
          <button onclick={() => edit(Number(item.source))}><Icon name="edit" size={16} /> Editar letra</button>
        {/if}
        <button class="primary" onclick={() => live.send({ type: "go_live", item: item.id, slide: 0 })}>
          <Icon name="play" size={14} /> Projetar
        </button>
      </div>

      <div class="grid">
        {#each item.slides as slide, i}
          <button class={["card", { live: isLive(i), prev: isPrev(i) }]} onclick={(e) => clickSlide(e, i)}>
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
    {:else}
      <div class="empty">
        <h2>Nada selecionado</h2>
        <p class="muted">Escolha uma música abaixo (Enter ou duplo clique) para adicionar ao culto.</p>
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
          onclick={() => (picked = r.id)}
          ondblclick={() => add(r.id)}
          onkeydown={(e) => e.key === "Enter" && add(r.id)}>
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
