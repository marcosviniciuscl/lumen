<script lang="ts">
  // Bíblia no ar (prancha 16a): o capítulo em lista, como na tela Bíblia, com
  // "No ar" e "Próximo", as versões e os capítulos vizinhos. Clicar projeta;
  // Ctrl + clique só deixa na prévia. Os capítulos vizinhos só abrem a lista
  // (nada vai ao ar até clicar num versículo).
  import { onMount, untrack } from "svelte";
  import { live } from "../../live.svelte";
  import { openMenu, type MenuEntry } from "../../context.svelte";
  import { api, onBibles, type BibleLookup, type BibleVersion, type ServiceItem } from "../../api";
  import { BIBLE_BOOKS } from "../../bibleBooks";
  import Select from "../Select.svelte";

  let { item }: { item: ServiceItem } = $props();

  const s = $derived(live.state!);

  let versions = $state<BibleVersion[]>([]);
  const loadVersions = () => api.bibleVersions().then((v) => (versions = v)).catch(() => {});
  onMount(() => {
    loadVersions();
    onBibles(loadVersions);
  });

  // "João 3|ARC" (ou "João 3:16-18|ARC", trecho do culto) → livro, capítulo e versão.
  const at = $derived.by(() => {
    const src = item.source ?? "";
    const cut = src.lastIndexOf("|");
    const m = src.slice(0, cut < 0 ? undefined : cut).match(/^(.*\S)\s+(\d+)(?::.*)?$/);
    return { book: m?.[1] ?? item.title, chapter: Number(m?.[2] ?? 0), version: cut < 0 ? "" : src.slice(cut + 1) };
  });
  const sameVersion = (v: BibleVersion) => v.abbrev.toUpperCase() === at.version.toUpperCase();
  // A sigla como está instalada (o source guarda em maiúsculas).
  const abbrev = $derived(versions.find(sameVersion)?.abbrev ?? at.version);

  const liveSlide = $derived(s.live?.item === item.id ? s.live.slide : -1);
  const nextSlide = $derived(s.preview?.item === item.id ? s.preview.slide : -1);

  // Outro capítulo aberto só para olhar (null = o capítulo no ar).
  let viewing = $state<{ book: string; chapter: number } | null>(null);
  let other = $state<BibleLookup | null>(null);
  let otherError = $state("");
  $effect(() => {
    void item.id;
    untrack(() => (viewing = null));
  });
  $effect(() => {
    const v = viewing;
    const version = abbrev;
    other = null;
    otherError = "";
    if (!v) return;
    api.bibleLookup(`${v.book} ${v.chapter}`, version)
      .then((r) => {
        other = r;
        if (!r.verses.length) otherError = "Capítulo não encontrado nesta versão.";
      })
      .catch((e) => (otherError = String(e).replace(/^Error: /, "")));
  });

  type Row = { part?: string; n: number; text: string; slide: number };
  const rows = $derived.by<Row[]>(() => {
    if (viewing) return (other?.verses ?? []).map((v) => ({ n: v.verse, text: v.text, slide: -1 }));
    // Versículo dividido (máximo de linhas): cada parte é uma linha, "16 · 1/3".
    return item.slides.map((sl, i) => {
      const parts = item.slides.filter((x) => x.label === sl.label).length;
      const part = parts > 1 ? `${i - item.slides.findIndex((x) => x.label === sl.label) + 1}/${parts}` : undefined;
      return { n: Number(sl.label.split(":")[1]) || i + 1, part, text: sl.text, slide: i };
    });
  });

  // Capítulos vizinhos, passando de livro (a lista de livros é a de bibleBooks.ts).
  const shown = $derived(viewing ?? { book: at.book, chapter: at.chapter });
  function neighbor(step: 1 | -1) {
    const i = BIBLE_BOOKS.findIndex((b) => b.name === shown.book);
    if (i < 0 || !shown.chapter) return null;
    const count = viewing && other?.book_name === shown.book && other.chapters ? other.chapters : BIBLE_BOOKS[i].chapters;
    const c = shown.chapter + step;
    if (c >= 1 && c <= count) return { book: shown.book, chapter: c };
    const b = BIBLE_BOOKS[i + step];
    return b ? { book: b.name, chapter: step > 0 ? 1 : b.chapters } : null;
  }
  const prev = $derived(neighbor(-1));
  const next = $derived(neighbor(1));
  function open(to: { book: string; chapter: number }) {
    viewing = to.book === at.book && to.chapter === at.chapter ? null : to;
  }

  function click(e: MouseEvent, r: Row) {
    (e.currentTarget as HTMLElement).blur();
    const preview = e.ctrlKey || e.metaKey;
    if (r.slide >= 0) live.send({ type: preview ? "preview" : "go_live", item: item.id, slide: r.slide });
    else if (viewing) live.send({ type: "show_bible", reference: `${viewing.book} ${viewing.chapter}:${r.n}`, version: abbrev, preview });
  }

  function options(r: Row): MenuEntry[] {
    const reference = `${shown.book} ${shown.chapter}:${r.n}`;
    const project = (preview: boolean) => () =>
      live.send(r.slide >= 0 ? { type: preview ? "preview" : "go_live", item: item.id, slide: r.slide } : { type: "show_bible", reference, version: abbrev, preview });
    return [
      { label: "Projetar", icon: "play", run: project(false) },
      { label: "Deixar na prévia", icon: "eye", run: project(true) },
      { label: "Adicionar ao culto", icon: "plus", run: () => live.send({ type: "add_bible", reference, version: abbrev }) },
    ];
  }

  // Outra versão: o mesmo versículo vai ao ar nela.
  function useVersion(abbrev: string) {
    if (abbrev.toUpperCase() === at.version.toUpperCase()) return;
    const verse = rows.find((r) => r.slide === liveSlide)?.n ?? 1;
    live.send({ type: "show_bible", reference: `${at.book} ${at.chapter}:${verse}`, version: abbrev });
  }

  // O versículo no ar fica no meio da lista (o Próximo aparece logo embaixo).
  let listEl: HTMLElement | undefined = $state();
  $effect(() => {
    void liveSlide;
    void viewing;
    requestAnimationFrame(() => listEl?.querySelector(".lb-v.on")?.scrollIntoView({ block: "center", behavior: "smooth" }));
  });
</script>

<div class="lb">
  <div class="lb-bar">
    {#if versions.length && versions.length <= 6}
      <div class="lb-vers">
        {#each versions as v (v.abbrev)}
          <button class={["lb-ver", { on: sameVersion(v) }]} title={v.name} onclick={() => useVersion(v.abbrev)}>{v.abbrev.toUpperCase()}</button>
        {/each}
      </div>
    {:else if versions.length > 6}
      <Select value={versions.find(sameVersion)?.abbrev ?? ""} title="Versão da Bíblia" class="lb-sel" onchange={useVersion}
        options={versions.map((v) => ({ value: v.abbrev, label: `${v.abbrev.toUpperCase()} — ${v.name}` }))} />
    {/if}
    {#if viewing}
      <span class="lb-hint">Vendo {viewing.book} {viewing.chapter}: nada muda no telão até clicar num versículo.</span>
      <button class="lb-nav" onclick={() => (viewing = null)}>Voltar a {at.book} {at.chapter}</button>
    {:else}
      <span class="lb-hint">Clique no versículo para projetar · → passa para o seguinte, mesmo no fim do capítulo</span>
    {/if}
    {#if prev}<button class="lb-nav" onclick={() => open(prev!)}>‹ {prev.book} {prev.chapter}</button>{/if}
    {#if next}<button class="lb-nav" onclick={() => open(next!)}>{next.book} {next.chapter} ›</button>{/if}
  </div>

  <div class="lb-list scroll" bind:this={listEl}>
    {#if otherError}<p class="lb-err">{otherError}</p>{/if}
    {#each rows as r (`${r.n}-${r.slide}`)}
      <button class={["lb-v", { on: r.slide >= 0 && r.slide === liveSlide, nx: r.slide >= 0 && r.slide === nextSlide }]} onclick={(e) => click(e, r)}
        oncontextmenu={(e) => openMenu(e, options(r))}>
        <span class="lb-n">{r.n}</span>
        {#if r.part}<span class="lb-part">{r.part}</span>{/if}
        <span class="lb-t">{r.text}</span>
        {#if r.slide >= 0 && r.slide === liveSlide}<span class="lb-tag">No ar</span>{:else if r.slide >= 0 && r.slide === nextSlide}<span class="lb-tag nx">Próximo</span>{/if}
      </button>
    {/each}
  </div>
</div>

<style>
  .lb { flex: 1; min-height: 0; display: flex; flex-direction: column; background: var(--s1); border-radius: 12px; padding: 14px 10px 10px; }
  .lb-bar { display: flex; align-items: center; gap: 8px; padding: 0 8px 14px; flex-shrink: 0; }
  .lb-vers { display: flex; gap: 8px; flex-shrink: 0; }
  .lb-ver { height: 30px; min-width: 56px; padding: 0 10px; border-radius: 8px; font-size: 13px; color: var(--mu); }
  .lb-ver.on { color: var(--tx); background: color-mix(in srgb, var(--pr) 16%, transparent); box-shadow: inset 0 0 0 1px var(--pr); }
  .lb-bar :global(.lb-sel) { width: 240px; height: 30px; flex-shrink: 0; }
  .lb-hint { flex: 1; min-width: 0; margin-left: 12px; color: var(--dim); font-size: 12px; font-weight: 500; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .lb-nav { height: 30px; min-width: 112px; padding: 0 12px; border-radius: 8px; font-size: 13px; flex-shrink: 0; }
  .lb-list { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 6px; padding: 0 2px; }
  .lb-v {
    flex-shrink: 0; display: flex; align-items: center; justify-content: flex-start; gap: 0; min-height: 44px; height: auto; padding: 10px 14px 10px 12px;
    background: transparent; border: 1px solid transparent; border-radius: 10px; text-align: left; white-space: normal; font-weight: 400; color: var(--tx);
  }
  .lb-v:hover { background: var(--s2); }
  .lb-v.on { background: color-mix(in srgb, var(--live) 12%, transparent); border-color: var(--live); color: var(--tx); }
  .lb-v.nx { background: color-mix(in srgb, var(--pr) 12%, transparent); border-color: var(--pr); }
  .lb-n { width: 26px; flex-shrink: 0; font-size: 12px; font-weight: 700; color: var(--dim); }
  .lb-v.on .lb-n { color: var(--live); }
  .lb-v.nx .lb-n { color: var(--pr-l); }
  .lb-part { width: 30px; flex-shrink: 0; font-size: 11px; font-weight: 600; color: var(--dim); }
  .lb-t { flex: 1; min-width: 0; font-size: 14px; line-height: 1.5; }
  .lb-tag { flex-shrink: 0; margin-left: 14px; height: 20px; padding: 0 10px; border-radius: 10px; display: inline-grid; place-items: center;
    font-size: 10px; font-weight: 700; letter-spacing: .02em; text-transform: uppercase; color: #fff; background: var(--live); }
  .lb-tag.nx { background: var(--pr); }
  .lb-err { margin: 8px 12px; color: var(--live); font-size: 13px; }
</style>
