<script lang="ts">
  // Bíblia: digite como fala ("sl 23 1") e projete. O capítulo inteiro vai junto, então
  // Próximo (→, botão, celular) segue para o versículo seguinte, e depois para o próximo capítulo.
  import { onMount, untrack } from "svelte";
  import { live } from "../live.svelte";
  import { api, inNet, inTauri, onBibles, type BibleLookup, type BibleVersion } from "../api";
  import { actionForKey, comboOf } from "../controls.svelte";
  import { describeImport, pickAndImportBible } from "../bibleImport";
  import Icon from "./Icon.svelte";

  let versions = $state<BibleVersion[]>([]);
  // Lembra a última versão usada.
  let version = $state(localStorage.getItem("lumen-bible-version") ?? "");
  let current = $derived(versions.find((v) => v.abbrev === version));
  $effect(() => {
    if (version) localStorage.setItem("lumen-bible-version", version);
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
    loadVersions().catch((e) => live.showError(String(e)));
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
        result = r;
        lookupError = r.verses.length ? null : "Capítulo não encontrado nesta versão.";
        aim = r.verse_start ? { start: r.verse_start, end: r.verse_end ?? r.verse_start } : null;
        if (aim) requestAnimationFrame(() => versesEl?.querySelector(".verse.aim")?.scrollIntoView({ block: "center" }));
      } catch (e) {
        result = null;
        lookupError = demo ? String(e).replace(/^Error: /, "") : "Referência não reconhecida. Ex.: sl 23 1, jo 3:16, 1co 13";
      }
    }, 150);
    return () => clearTimeout(t);
  });

  const demo = !inTauri && !inNet;

  /** Projeta um versículo (ou só põe na prévia). O núcleo põe o capítulo no culto. */
  async function show(verse: number, preview = false) {
    if (!result) return;
    await live.send({ type: "show_bible", reference: `${result.book_name} ${result.chapter}:${verse}`, version, preview });
    aim = null;
  }

  /** Para preparar o culto: entra só o que foi digitado ("jo 3 16-18"), sem projetar. */
  async function addToService() {
    if (result) await live.send({ type: "add_bible", reference: result.display, version });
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
    const key = a ? `${a.book} ${a.chapter}|${a.version}` : null;
    untrack(() => {
      const showing = result ? `${result.book_name} ${result.chapter}|${version.toUpperCase()}` : null;
      if (a && key !== lastChapter && lastChapter !== null && showing === lastChapter && !aim) input = `${a.book} ${a.chapter}`;
      lastChapter = key;
    });
    requestAnimationFrame(() => versesEl?.querySelector(".verse.live")?.scrollIntoView({ block: "nearest", behavior: "smooth" }));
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
        <select bind:value={version} title="Versão da Bíblia">
          {#if versions.some((v) => v.builtin)}
            <optgroup label="Vêm com o Lumen">
              {#each versions.filter((v) => v.builtin) as v}<option value={v.abbrev}>{v.abbrev} — {v.name}</option>{/each}
            </optgroup>
          {/if}
          {#if versions.some((v) => !v.builtin)}
            <optgroup label="Importadas">
              {#each versions.filter((v) => !v.builtin) as v}<option value={v.abbrev}>{v.abbrev} — {v.name}</option>{/each}
            </optgroup>
          {/if}
        </select>
      </label>
    {/if}
  </div>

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
  {:else if lookupError}
    <p class="err">{lookupError}</p>
  {:else if result}
    <div class="chapter">
      <div class="chead">
        <strong>{result.book_name} {result.chapter}</strong>
        <span class="vname">{current?.name ?? version} <b>{version}</b></span>
        <span class="muted">Clique no versículo para projetar · Ctrl + clique só deixa na prévia</span>
      </div>
      <div class="verses scroll" bind:this={versesEl}>
        {#each result.verses as v (v.verse)}
          <button
            class={["verse", { aim: inAim(v.verse), live: here(liveAt, v.verse), prev: here(prevAt, v.verse) }]}
            onclick={(e) => clickVerse(e, v.verse)}
          >
            <span class="num">{v.verse}</span>
            <span class="vt">{v.text}</span>
            {#if here(liveAt, v.verse)}<span class="tag on">No ar</span>{:else if here(prevAt, v.verse)}<span class="tag">Próximo</span>{/if}
          </button>
        {/each}
      </div>
      <div class="actions">
        <button title="Para preparar o culto: entra o trecho digitado, sem projetar (Shift + Enter)" onclick={addToService}>
          <Icon name="plus" size={16} /> Adicionar ao culto
        </button>
        <button class="primary" onclick={() => show(aim?.start ?? 1)}><Icon name="play" size={14} /> Projetar (Enter)</button>
      </div>
    </div>
  {:else}
    <p class="muted hint">Digite uma referência para começar.</p>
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
  .version { display: flex; align-items: center; gap: 8px; color: var(--pr-l); }
  .version select { height: 44px; min-width: 260px; max-width: 360px; font-weight: 600; color: var(--tx); background: var(--s1); }
  .vname { color: var(--mu); }
  .vname b { margin-left: 4px; padding: 1px 6px; border-radius: 6px; font-size: 11px; color: var(--pr-l);
    background: color-mix(in srgb, var(--pr) 16%, transparent); }
  .copyright { margin: 0; font-size: 11px; color: var(--dim); line-height: 1.4; }
  .small { font-size: 12px; margin: 6px 0; }
  .chapter { flex: 1; min-height: 0; display: flex; flex-direction: column; background: var(--s1); border-radius: 14px; }
  .chead { display: flex; align-items: baseline; gap: 12px; padding: 16px 18px 8px; }
  .chead strong { font-size: 16px; }
  .verses { flex: 1; padding: 4px 10px; display: flex; flex-direction: column; gap: 4px; }
  .verse {
    display: flex; gap: 14px; align-items: flex-start; justify-content: flex-start; height: auto; padding: 10px 12px; text-align: left;
    background: transparent; font-weight: 400; white-space: normal; border: 1px solid transparent;
  }
  .verse:hover { background: var(--s2); }
  .verse.aim { background: color-mix(in srgb, var(--pr) 12%, transparent); border-color: var(--pr); }
  .verse.prev { border-left: 3px solid var(--pr); }
  .verse.live { background: color-mix(in srgb, var(--live) 10%, transparent); border-color: var(--live); }
  .num { color: var(--dim); font-weight: 700; font-size: 12px; min-width: 22px; padding-top: 2px; text-align: right; }
  .verse.aim .num { color: var(--pr-l); }
  .verse.live .num { color: var(--live); }
  .tag { flex-shrink: 0; align-self: center; font-size: 11px; font-weight: 800; letter-spacing: .04em; text-transform: uppercase;
    padding: 3px 8px; border-radius: 6px; color: var(--pr-l); background: color-mix(in srgb, var(--pr) 16%, transparent); }
  .tag.on { color: #fff; background: var(--live); }
  .vt { flex: 1; min-width: 0; line-height: 1.5; font-size: 15px; }
  .actions { display: flex; gap: 10px; justify-content: flex-end; padding: 12px 16px; border-top: 1px solid var(--bd); }
  .err { color: var(--live); }
  .hint { margin-top: 30px; text-align: center; }
  .import { background: var(--s1); border-radius: 14px; padding: 24px; max-width: 760px; }
  .import h2 { margin: 0 0 8px; font-size: 18px; }
  .import-row { display: flex; gap: 10px; margin-top: 14px; }
  .import-row input:first-child { width: 140px; }
  .import-row input:nth-child(2) { flex: 1; }
  code { background: var(--s3); padding: 1px 6px; border-radius: 5px; font-size: 12px; }
  .more summary { cursor: pointer; }
</style>
