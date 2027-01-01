<script lang="ts">
  // Bíblia: digite como fala ("sl 23 1") e projete. O capítulo inteiro vai junto, então
  // Próximo (→, botão, celular) segue para o versículo seguinte, e depois para o próximo capítulo.
  import { onMount, untrack } from "svelte";
  import { live } from "../live.svelte";
  import { api, inNet, inTauri, onBibles, type BibleLookup, type BibleVersion } from "../api";
  import { actionForKey, comboOf } from "../controls.svelte";
  import { describeImport, pickAndImportBible } from "../bibleImport";
  import { BIBLE_BOOKS, NEW_TESTAMENT, OLD_TESTAMENT } from "../bibleBooks";
  import Icon from "./Icon.svelte";
  import { openMenu } from "../context.svelte";
  import Select from "./Select.svelte";
  import { bibleHistory, placeRef, type Place } from "../bibleHistory.svelte";

  let versions = $state<BibleVersion[]>([]);
  // Versão: a última escolhida em qualquer lugar (aqui, Ctrl+K, Ao vivo, celular), guardada no
  // núcleo (LiveState.bible_version). Escolher aqui vale para todos.
  let version = $state(live.state?.bible_version ?? "");
  let current = $derived(versions.find((v) => v.abbrev === version));
  const chosen = $derived(live.state?.bible_version ?? "");
  // Escolheram em outro lugar: a lista acompanha.
  $effect(() => {
    const v = versions.find((x) => x.abbrev.toUpperCase() === chosen.toUpperCase());
    if (v) untrack(() => version !== v.abbrev && (version = v.abbrev));
  });
  // Mudou aqui (lista, importação, versão no ar): avisa o núcleo.
  $effect(() => {
    const v = version;
    if (v && v.toUpperCase() !== untrack(() => chosen).toUpperCase()) void live.send({ type: "set_bible_version", version: v });
  });
  let input = $state("");
  let result = $state<BibleLookup | null>(null);
  let lookupError = $state<string | null>(null);
  // Versículos que a pessoa digitou ("jo 3 16-18"): Enter projeta o primeiro. Some ao projetar.
  let aim = $state<{ start: number; end: number } | null>(null);
  let inputEl: HTMLInputElement | undefined = $state();
  let versesEl: HTMLElement | undefined = $state();

  // Importação
  let importAbbrev = $state("");
  let importName = $state("");
  let importing = $state(false);

  async function loadVersions() {
    versions = await api.bibleVersions();
    if (!versions.some((v) => v.abbrev === version)) version = versions[0]?.abbrev ?? "";
  }

  onMount(() => {
    loadVersions()
      .then(() => {
        if (input) return;
        // Capítulo novo no ar desde a última vez (pelo celular, pelo Próximo): mostra ele. Senão,
        // continua de onde a pessoa parou.
        const a = liveAt;
        if (!a || bibleHistory.followed === airKey(a)) {
          const last = bibleHistory.last;
          if (last) {
            restoreScroll = bibleHistory.scroll;
            input = placeRef(last);
          } else if (a) input = `${a.book} ${a.chapter}`;
          return;
        }
        bibleHistory.follow(airKey(a));
        const v = versions.find((x) => x.abbrev.toUpperCase() === a.version.toUpperCase());
        if (v) version = v.abbrev;
        input = `${a.book} ${a.chapter}`;
      })
      .catch((e) => live.showError(String(e)));
    onBibles(() => loadVersions().catch(() => {}));
    inputEl?.focus();
  });

  $effect(() => {
    const q = input.trim();
    const v = version;
    if (!q || !v) {
      result = null;
      lookupError = null;
      return;
    }
    const t = setTimeout(async () => {
      try {
        const r = await api.bibleLookup(q, v);
        const other = result?.book !== r.book || result?.chapter !== r.chapter;
        result = r;
        pickedBook = r.book;
        lookupError = r.verses.length ? null : "Capítulo não encontrado nesta versão.";
        aim = r.verse_start ? { start: r.verse_start, end: r.verse_end ?? r.verse_start } : null;
        if (r.verses.length) bibleHistory.at({ book: r.book_name, chapter: r.chapter, verse: aim?.start ?? null });
        const back = restoreScroll;
        restoreScroll = null;
        if (back) requestAnimationFrame(() => versesEl?.scrollTo({ top: back }));
        else if (aim) requestAnimationFrame(() => versesEl?.querySelector(".verse.aim")?.scrollIntoView({ block: "center" }));
        // Capítulo novo começa do alto, não na altura em que estava o anterior.
        else if (other) versesEl?.scrollTo({ top: 0 });
      } catch (e) {
        result = null;
        lookupError = demo ? String(e).replace(/^Error: /, "") : "Referência não reconhecida. Ex.: sl 23 1, jo 3:16, 1co 13";
      }
    }, 150);
    return () => clearTimeout(t);
  });

  const demo = !inTauri && !inNet;

  // ----- Onde parou e o que abriu antes -----
  const airKey = (a: { book: string; chapter: number; version: string }) => `${a.book} ${a.chapter}|${a.version}`;
  /** Voltando à tela: a rolagem de antes, uma vez só. */
  let restoreScroll: number | null = null;
  // Entra no histórico o capítulo que ficou aberto 3 s (passar pelos livros procurando não conta).
  $effect(() => {
    const r = result;
    if (!r?.verses.length) return;
    const p: Place = { book: r.book_name, chapter: r.chapter, verse: untrack(() => aim?.start ?? null) };
    const t = setTimeout(() => bibleHistory.note(p), 3000);
    return () => clearTimeout(t);
  });
  const opened = $derived(bibleHistory.list.filter((p) => !(result && p.book === result.book_name && p.chapter === result.chapter)));
  let scrollTimer: ReturnType<typeof setTimeout> | undefined;
  function onScroll() {
    clearTimeout(scrollTimer);
    const top = versesEl?.scrollTop ?? 0;
    scrollTimer = setTimeout(() => bibleHistory.scrolled(top), 200);
  }

  /** Projeta um versículo (ou só põe na prévia). O núcleo põe o capítulo no culto. */
  async function show(verse: number, preview = false) {
    if (!result) return;
    await live.send({ type: "show_bible", reference: `${result.book_name} ${result.chapter}:${verse}`, version, preview });
    const p = { book: result.book_name, chapter: result.chapter, verse };
    bibleHistory.at(p);
    bibleHistory.note(p);
    aim = null;
  }

  /** Para preparar o culto: entra só o que foi digitado ("jo 3 16-18") ou o versículo, sem projetar. */
  async function addToService(verse?: number) {
    if (result) await live.send({ type: "add_bible", reference: verse ? `${result.book_name} ${result.chapter}:${verse}` : result.display, version });
  }

  function onKey(e: KeyboardEvent) {
    if (e.key !== "Enter" || !result) return;
    e.preventDefault();
    if (e.shiftKey) return addToService();
    show(aim?.start ?? 1);
    // Solta o teclado: → / ↓ / Page Down passam para o próximo versículo.
    inputEl?.blur();
  }

  function clickVerse(e: MouseEvent, verse: number) {
    (e.currentTarget as HTMLElement).blur();
    show(verse, e.ctrlKey || e.metaKey);
  }

  // Começar a digitar em qualquer lugar da tela volta para a busca (sem precisar clicar nela).
  function onWindowKey(e: KeyboardEvent) {
    const t = e.target as HTMLElement | null;
    if (!inputEl || e.ctrlKey || e.metaKey || e.altKey || e.key.length !== 1 || !/[\p{L}\p{N}]/u.test(e.key)) return;
    if (t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT" || t.isContentEditable)) return;
    if (document.querySelector("dialog[open]")) return;
    const combo = comboOf(e);
    if (combo && actionForKey(combo, live.general?.controls)) return;
    inputEl.focus();
    inputEl.select();
  }

  // ----- O que está no ar e na prévia, para marcar no capítulo -----
  type At = { book: string; chapter: number; verse: number; version: string };
  function bibleAt(c: { item: string; slide: number } | null | undefined): At | null {
    const it = c && live.state?.service.items.find((i) => i.id === c.item);
    if (!it || it.kind !== "bible" || !it.source) return null;
    const cut = it.source.lastIndexOf("|");
    const book = it.source.slice(0, cut).match(/^(.*\S)\s+\d+(?::.*)?$/)?.[1];
    const [chapter, verse] = (it.slides[c!.slide]?.label ?? "").split(":").map(Number);
    return book && chapter && verse ? { book, chapter, verse, version: it.source.slice(cut + 1) } : null;
  }
  const liveAt = $derived(bibleAt(live.state?.live));
  const prevAt = $derived(bibleAt(live.state?.preview));
  const here = (a: At | null, v: number) =>
    !!a && !!result && a.book === result.book_name && a.chapter === result.chapter && a.version === version.toUpperCase() && a.verse === v;
  const inAim = (v: number) => !!aim && v >= aim.start && v <= aim.end;

  // A tela acompanha a leitura: o versículo no ar fica à vista e, se o Próximo passou de
  // capítulo, mostra o capítulo novo (só se a pessoa estava olhando o anterior).
  let lastChapter: string | null = null;
  $effect(() => {
    const a = liveAt;
    const key = a ? airKey(a) : null;
    untrack(() => {
      const showing = result ? `${result.book_name} ${result.chapter}|${version.toUpperCase()}` : null;
      if (a && key !== lastChapter && lastChapter !== null && showing === lastChapter && !aim) input = `${a.book} ${a.chapter}`;
      lastChapter = key;
      // A tela está aberta: a pessoa já viu o que foi ao ar.
      if (key && versions.length) bibleHistory.follow(key);
    });
    requestAnimationFrame(() => versesEl?.querySelector(".verse.live")?.scrollIntoView({ block: "nearest", behavior: "smooth" }));
  });

  // ----- Livros e capítulos (prancha 02): clicar abre o capítulo, como se tivesse digitado -----
  // O livro fica marcado mesmo se o capítulo não existir (modo demonstração, versão incompleta).
  let pickedBook = $state<number | null>(null);
  let booksEl: HTMLElement | undefined = $state();
  const TESTAMENTS = [
    { label: "Antigo Testamento", list: OLD_TESTAMENT },
    { label: "Novo Testamento", list: NEW_TESTAMENT },
  ];
  const bookName = (n: number) => BIBLE_BOOKS[n - 1]?.name ?? "";
  const chapterCount = $derived.by(() => {
    if (!pickedBook) return 0;
    if (result && result.book === pickedBook && result.chapters) return result.chapters;
    return BIBLE_BOOKS[pickedBook - 1]?.chapters ?? 0;
  });
  const shownChapter = $derived(result && result.book === pickedBook ? result.chapter : null);
  // Capítulo que está no ar, para a bolinha vermelha na grade.
  const liveChapter = $derived(
    liveAt && pickedBook && liveAt.book === bookName(pickedBook) && liveAt.version === version.toUpperCase() ? liveAt.chapter : null,
  );

  function openChapter(e: MouseEvent, book: number, chapter: number) {
    (e.currentTarget as HTMLElement).blur();
    pickedBook = book;
    input = `${bookName(book)} ${chapter}`;
  }

  // O livro escolhido (digitado ou clicado) fica à vista na lista.
  $effect(() => {
    if (!pickedBook) return;
    requestAnimationFrame(() => booksEl?.querySelector(".bk.on")?.scrollIntoView({ block: "nearest" }));
  });

  async function chooseFile() {
    importing = true;
    try {
      const list = await pickAndImportBible(importAbbrev, importName);
      if (!list) return;
      await loadVersions();
      if (list.length) version = list[0].abbrev;
      importAbbrev = "";
      importName = "";
      live.showError(describeImport(list));
    } catch (e) {
      live.showError(String(e));
    } finally {
      importing = false;
    }
  }

</script>

<svelte:window onkeydown={onWindowKey} />

<div class="view">
  <div class="head">
    <div>
      <h1>Bíblia</h1>
      <div class="muted">Digite como fala: “sl 23 1”, “jo 3 16”, “1co 13” e aperte Enter. Depois, → ou Próximo passa para o versículo seguinte.</div>
    </div>
  </div>

  <div class="bar">
    <div class={["ref", { bad: !!lookupError }]}>
      <Icon name="search" size={18} />
      <input bind:this={inputEl} bind:value={input} onkeydown={onKey} onfocus={() => inputEl?.select()} placeholder="sl 23 1" disabled={!versions.length} />
      {#if result}<span class="resolved">→ {result.display}</span>{/if}
    </div>
    {#if versions.length}
      <label class="version">
        <Icon name="book" size={16} />
        <Select bind:value={version} title="Versão da Bíblia"
          options={[
            ...versions.filter((v) => v.builtin).map((v) => ({ value: v.abbrev, label: `${v.abbrev} — ${v.name}`, group: "Vêm com o Lumen" })),
            ...versions.filter((v) => !v.builtin).map((v) => ({ value: v.abbrev, label: `${v.abbrev} — ${v.name}`, group: "Importadas" })),
          ]} />
      </label>
    {/if}
  </div>

  {#if versions.length && opened.length}
    <div class="before" aria-label="Abertos antes">
      <span class="muted before-t"><Icon name="clock" size={14} /> Abertos antes</span>
      {#each opened as p (placeRef(p))}
        <button class="before-b" title={`Voltar para ${placeRef(p)}`} onclick={(e) => { e.currentTarget.blur(); input = placeRef(p); }}>{placeRef(p)}</button>
      {/each}
      <button class="ghost before-x" title="Limpar a lista" aria-label="Limpar a lista" onclick={() => bibleHistory.clear()}><Icon name="x" size={14} /></button>
    </div>
  {/if}

  {#if !versions.length}
    <div class="import">
      <h2>Nenhuma Bíblia instalada</h2>
      <p class="muted">
        Importe um arquivo <b>.sql</b> (modelo <code>versoes</code>/<code>livros</code>/<code>versiculos</code>, traz
        todas as versões do arquivo) ou <b>.json</b> com os 66 livros (uma versão; informe sigla e nome).
      </p>
      <div class="import-row">
        <input bind:value={importAbbrev} placeholder="Sigla (ex.: ARA)" maxlength="8" />
        <input bind:value={importName} placeholder="Nome (ex.: Almeida Revista e Atualizada)" />
        <button class="primary" onclick={chooseFile} disabled={importing}>
          <Icon name="upload" size={16} /> {importing ? "Importando…" : "Escolher arquivo"}
        </button>
      </div>
    </div>
  {:else}
    <div class="panes">
      <nav class="pane books scroll" bind:this={booksEl} aria-label="Livros">
        {#each TESTAMENTS as t (t.label)}
          <div class="plabel">{t.label}</div>
          {#each t.list as b (b.n)}
            <button class={["bk", { on: pickedBook === b.n }]} onclick={(e) => openChapter(e, b.n, 1)}>{b.name}</button>
          {/each}
        {/each}
      </nav>

      <div class="pane chapters scroll" aria-label="Capítulos">
        <div class="plabel">Capítulo</div>
        {#if pickedBook}
          <div class="grid">
            {#each Array.from({ length: chapterCount }, (_, i) => i + 1) as c (c)}
              <button
                class={["ch", { on: shownChapter === c, air: liveChapter === c }]}
                title={liveChapter === c ? "No ar" : undefined}
                onclick={(e) => openChapter(e, pickedBook!, c)}>{c}</button>
            {/each}
          </div>
        {:else}
          <p class="muted pnote">Escolha um livro ou digite a referência.</p>
        {/if}
      </div>

      <div class="chapter">
        {#if lookupError}
          <p class="err pnote">{lookupError}</p>
        {:else if result}
          <div class="chead">
            <strong>{result.book_name} {result.chapter}</strong>
            <span class="vname"><b>{version}</b></span>
            <span class="muted">Clique no versículo para projetar · Ctrl + clique só deixa na prévia</span>
          </div>
          <div class="verses scroll" bind:this={versesEl} onscroll={onScroll}>
            {#each result.verses as v (v.verse)}
              <button
                class={["verse", { aim: inAim(v.verse), live: here(liveAt, v.verse), prev: here(prevAt, v.verse) }]}
                onclick={(e) => clickVerse(e, v.verse)}
                oncontextmenu={(e) => openMenu(e, [
                  { label: "Projetar", icon: "play", run: () => show(v.verse) },
                  { label: "Deixar na prévia", icon: "eye", run: () => show(v.verse, true) },
                  { label: "Adicionar ao culto", icon: "plus", run: () => addToService(v.verse) },
                ])}
              >
                <span class="num">{v.verse}</span>
                <span class="vt">{v.text}</span>
                {#if here(liveAt, v.verse)}<span class="tag on">No ar</span>{:else if here(prevAt, v.verse)}<span class="tag">Próximo</span>{/if}
              </button>
            {/each}
          </div>
          <div class="actions">
            <button title="Para preparar o culto: entra o trecho digitado, sem projetar (Shift + Enter)" onclick={() => addToService()}>
              <Icon name="plus" size={16} /> Adicionar ao culto
            </button>
            <button class="primary" onclick={() => show(aim?.start ?? 1)}><Icon name="play" size={14} /> Projetar (Enter)</button>
          </div>
        {:else}
          <p class="muted pnote">Digite uma referência ou escolha o livro e o capítulo.</p>
        {/if}
      </div>
    </div>
  {/if}
  {#if demo}<p class="muted small">Modo demonstração: só Salmos 23 e 24 e João 3 (BPM). O programa instalado traz as Bíblias inteiras.</p>{/if}

  {#if current?.copyright}<p class="copyright">{current.copyright}</p>{/if}

  {#if versions.length}
    <details class="more">
      <summary class="muted">Importar outra versão (.sql ou .json)</summary>
      <p class="muted small">Arquivo .sql traz todas as versões de uma vez. Para .json, informe sigla e nome.</p>
      <div class="import-row">
        <input bind:value={importAbbrev} placeholder="Sigla" maxlength="8" />
        <input bind:value={importName} placeholder="Nome" />
        <button onclick={chooseFile} disabled={importing}><Icon name="upload" size={16} /> Escolher arquivo</button>
      </div>
    </details>
  {/if}
</div>

<style>
  .view { height: 100%; display: flex; flex-direction: column; gap: 16px; padding: 20px 24px; min-height: 0; }
  h1 { margin: 0 0 4px; font-size: 24px; }
  .bar { display: flex; gap: 12px; align-items: center; }
  .ref {
    flex: 1; max-width: 560px; display: flex; align-items: center; gap: 10px; padding-left: 14px;
    background: var(--s1); border: 1.5px solid var(--pr); border-radius: 12px; color: var(--pr-l);
  }
  .ref.bad { border-color: var(--live); }
  .ref input { flex: 1; border: 0; background: transparent; height: 46px; font-size: 17px; font-weight: 600; color: var(--tx); }
  .resolved { padding-right: 14px; font-size: 13px; white-space: nowrap; }
  .before { display: flex; align-items: center; gap: 8px; overflow-x: auto; flex: none; scrollbar-width: none; }
  .before-t { display: inline-flex; align-items: center; gap: 6px; font-size: 12px; white-space: nowrap; }
  .before-b { flex: none; height: 28px; padding: 0 11px; border-radius: 14px; font-size: 13px; font-weight: 500; }
  .before-x { flex: none; width: 28px; height: 28px; padding: 0; }
  .version { display: flex; align-items: center; gap: 8px; color: var(--pr-l); }
  .version :global(.ui-select) { height: 44px; min-width: 260px; max-width: 360px; font-weight: 600; color: var(--tx); background: var(--s1); }
  .vname { color: var(--mu); }
  .vname b { margin-left: 4px; padding: 1px 6px; border-radius: 6px; font-size: 11px; color: var(--pr-l);
    background: color-mix(in srgb, var(--pr) 16%, transparent); }
  .copyright { margin: 0; font-size: 11px; color: var(--dim); line-height: 1.4; }
  .small { font-size: 12px; margin: 6px 0; }
  /* Livros, capítulos e versículos lado a lado (prancha 02). */
  .view { container-type: inline-size; }
  .panes { flex: 1; min-height: 0; display: flex; gap: 12px; }
  .pane { flex-shrink: 0; background: var(--s1); border-radius: 12px; padding: 12px 8px; }
  .books { width: 200px; display: flex; flex-direction: column; }
  .chapters { width: 190px; }
  .plabel { padding: 6px 10px 8px; font-size: 11px; font-weight: 600; letter-spacing: .06em; white-space: nowrap; text-transform: uppercase; color: var(--dim); }
  .bk + .plabel { margin-top: 14px; }
  .bk {
    flex-shrink: 0; justify-content: flex-start; height: 30px; padding: 0 10px; border-radius: 7px;
    background: transparent; font-size: 14px; font-weight: 400; color: var(--mu); text-align: left;
  }
  .bk:hover { background: var(--s2); color: var(--tx); }
  .bk.on { background: color-mix(in srgb, var(--pr) 22%, transparent); color: var(--tx); font-weight: 600; }
  .grid { display: grid; grid-template-columns: repeat(5, 28px); gap: 6px; padding: 0 10px 8px; }
  .ch {
    position: relative; width: 28px; height: 28px; padding: 0; border-radius: 6px;
    background: var(--s2); font-size: 12px; font-weight: 500; color: var(--mu);
  }
  .ch:hover { background: var(--s3); color: var(--tx); }
  .ch.on { background: var(--pr); color: #fff; font-weight: 700; }
  .ch.air::after { content: ""; position: absolute; top: 3px; right: 3px; width: 5px; height: 5px; border-radius: 50%; background: var(--live); }
  .pnote { margin: 8px 10px; font-size: 13px; }
  .chapter { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; background: var(--s1); border-radius: 12px; }
  .chapter > .pnote { margin: 18px; }
  @container (max-width: 1100px) {
    .books { width: 160px; }
    .chapters { width: 166px; }
    .grid { grid-template-columns: repeat(4, 28px); }
  }
  @container (max-width: 760px) { .books { display: none; } }
  @container (max-width: 560px) { .chapters { display: none; } }
  .chead { display: flex; align-items: baseline; gap: 12px; padding: 16px 18px 8px; }
  .chead strong { font-size: 16px; white-space: nowrap; }
  .chead .muted { font-size: 12px; }
  .verses { flex: 1; padding: 4px 10px; display: flex; flex-direction: column; gap: 4px; }
  .verse {
    display: flex; gap: 14px; align-items: flex-start; justify-content: flex-start; height: auto; padding: 10px 12px; text-align: left;
    background: transparent; font-weight: 400; white-space: normal; border: 1px solid transparent;
  }
  .verse:hover { background: var(--s2); }
  .verse.aim { background: color-mix(in srgb, var(--pr) 12%, transparent); border-color: var(--pr); }
  .verse.prev { border-left: 3px solid var(--pr); }
  /* color: o botão global .live pinta o texto de branco, que some no tema claro. */
  .verse.live { background: color-mix(in srgb, var(--live) 10%, transparent); border-color: var(--live); color: var(--tx); }
  .num { color: var(--dim); font-weight: 700; font-size: 12px; min-width: 22px; padding-top: 2px; text-align: right; }
  .verse.aim .num { color: var(--pr-l); }
  .verse.live .num { color: var(--live); }
  .tag { flex-shrink: 0; align-self: center; font-size: 11px; font-weight: 800; letter-spacing: .04em; text-transform: uppercase;
    padding: 3px 8px; border-radius: 6px; color: var(--pr-l); background: color-mix(in srgb, var(--pr) 16%, transparent); }
  .tag.on { color: #fff; background: var(--live); }
  .vt { flex: 1; min-width: 0; line-height: 1.5; font-size: 15px; }
  .actions { display: flex; gap: 10px; justify-content: flex-end; padding: 12px 16px; border-top: 1px solid var(--bd); }
  .err { color: var(--live); }
  .import { background: var(--s1); border-radius: 14px; padding: 24px; max-width: 760px; }
  .import h2 { margin: 0 0 8px; font-size: 18px; }
  .import-row { display: flex; gap: 10px; margin-top: 14px; }
  .import-row input:first-child { width: 140px; }
  .import-row input:nth-child(2) { flex: 1; }
  code { background: var(--s3); padding: 1px 6px; border-radius: 5px; font-size: 12px; }
  .more summary { cursor: pointer; }
</style>
