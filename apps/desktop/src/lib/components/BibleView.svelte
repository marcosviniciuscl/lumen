<script lang="ts">
  // Bíblia: digite como fala ("sl 23 1"), escolha versículos e projete.
  import { onMount } from "svelte";
  import { live } from "../live.svelte";
  import { api, onBibles, type BibleLookup, type BibleVersion } from "../api";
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
  let from = $state<number | null>(null);
  let to = $state<number | null>(null);
  let inputEl: HTMLInputElement | undefined = $state();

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
        from = r.verse_start;
        to = r.verse_end ?? r.verse_start;
      } catch {
        result = null;
        lookupError = "Referência não reconhecida. Ex.: sl 23 1, jo 3:16, 1co 13";
      }
    }, 150);
    return () => clearTimeout(t);
  });

  const selectionRef = $derived.by(() => {
    if (!result || from === null) return null;
    const a = Math.min(from, to ?? from);
    const b = Math.max(from, to ?? from);
    return `${result.book_name} ${result.chapter}:${a}${b > a ? `-${b}` : ""}`;
  });

  function pick(verse: number, e: MouseEvent) {
    if (e.shiftKey && from !== null) to = verse;
    else {
      from = verse;
      to = verse;
    }
  }

  async function addToService(goLive: boolean) {
    const ref = selectionRef ?? (result ? `${result.book_name} ${result.chapter}` : null);
    if (!ref) return;
    await live.send({ type: "add_bible", reference: ref, version });
    if (goLive) {
      const items = live.state?.service.items ?? [];
      const last = items[items.length - 1];
      if (last) await live.send({ type: "go_live", item: last.id, slide: 0 });
    }
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      addToService(!e.shiftKey);
    }
  }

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

  function inRange(v: number) {
    if (from === null) return false;
    const a = Math.min(from, to ?? from);
    const b = Math.max(from, to ?? from);
    return v >= a && v <= b;
  }
</script>

<div class="view">
  <div class="head">
    <div>
      <h1>Bíblia</h1>
      <div class="muted">Digite como fala: “sl 23 1”, “jo 3 16-18”, “1co 13”. Enter projeta, Shift+Enter só adiciona.</div>
    </div>
  </div>

  <div class="bar">
    <div class={["ref", { bad: !!lookupError }]}>
      <Icon name="search" size={18} />
      <input bind:this={inputEl} bind:value={input} onkeydown={onKey} placeholder="sl 23 1" disabled={!versions.length} />
      {#if result}<span class="resolved">→ {selectionRef ?? result.display}</span>{/if}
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
        <span class="muted">clique escolhe, Shift + clique escolhe intervalo</span>
      </div>
      <div class="verses scroll">
        {#each result.verses as v (v.verse)}
          <button class={["verse", { sel: inRange(v.verse) }]} onclick={(e) => pick(v.verse, e)}>
            <span class="num">{v.verse}</span>
            <span class="vt">{v.text}</span>
          </button>
        {/each}
      </div>
      <div class="actions">
        <button onclick={() => addToService(false)}><Icon name="plus" size={16} /> Adicionar ao culto</button>
        <button class="primary" onclick={() => addToService(true)}><Icon name="play" size={14} /> Projetar (Enter)</button>
      </div>
    </div>
  {:else}
    <p class="muted hint">Digite uma referência para começar.</p>
  {/if}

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
  .verse.sel { background: color-mix(in srgb, var(--pr) 12%, transparent); border-color: var(--pr); }
  .num { color: var(--dim); font-weight: 700; font-size: 12px; min-width: 22px; padding-top: 2px; text-align: right; }
  .verse.sel .num { color: var(--pr-l); }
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
