<script lang="ts">
  // Bíblia no celular: busca, capítulo e toque no versículo para projetar. Acompanha o Próximo.
  import { tick } from "svelte";
  import { api, type BibleLookup, type BibleVersion, type LiveState } from "../../api";
  import { BIBLE_BOOKS } from "../../bibleBooks";
  import { live } from "../../live.svelte";
  import { stopVerse } from "../../stop";
  import StopStrip from "./StopStrip.svelte";

  let { s }: { s: LiveState } = $props();
  const KEY = "lumen-remote-bible";

  let versions = $state<BibleVersion[]>([]);
  let text = $state("");
  let page = $state<BibleLookup | null>(null);
  let loaded = $state(false);
  let missing = $state(false);
  let asked = 0;
  const version = $derived(versions.find((v) => v.abbrev === s.bible_version)?.abbrev ?? versions[0]?.abbrev ?? "");

  // "João 3|ARC" + "3:16": o capítulo e o versículo no telão.
  const air = $derived.by(() => {
    const it = s.service.items.find((i) => i.id === s.live?.item);
    if (!it || it.kind !== "bible") return null;
    const label = it.slides[s.live!.slide]?.label ?? "";
    return { chapter: (it.source ?? "").split("|")[0], verse: Number(label.split(":")[1]) || 0 };
  });
  const verseOn = $derived(air && page && air.chapter === `${page.book_name} ${page.chapter}` ? air.verse : 0);

  async function open(ref: string) {
    if (!ref.trim() || !version) return;
    const n = ++asked;
    try {
      const r = await api.bibleLookup(ref, version);
      if (n !== asked) return;
      page = r;
      missing = false;
      localStorage.setItem(KEY, `${r.book_name} ${r.chapter}`);
      const v = r.verse_start ?? (air?.chapter === `${r.book_name} ${r.chapter}` ? air.verse : 1);
      await tick();
      document.getElementById(`rv-${v}`)?.scrollIntoView({ block: "center" });
    } catch {
      if (n === asked) missing = true;
    }
  }

  api.bibleVersions().then((v) => ([versions, loaded] = [v, true])).catch((e) => live.toast(String(e.message ?? e), true));
  // Abre onde está o telão (e segue o Próximo); sem Bíblia no ar, onde a pessoa parou.
  let followed = "";
  $effect(() => {
    const key = `${air?.chapter ?? ""}:${air?.verse ?? ""}|${version}`;
    if (!version || key === followed) return;
    const changed = followed.split("|")[1] !== version;
    followed = key;
    if (air) void open(`${air.chapter}:${air.verse || 1}`);
    else if (changed) void open(page ? `${page.book_name} ${page.chapter}` : (localStorage.getItem(KEY) ?? "João 3"));
  });

  let timer: ReturnType<typeof setTimeout> | undefined;
  function typing() {
    clearTimeout(timer);
    missing = false;
    timer = setTimeout(() => open(text), 250);
  }
  const project = (v: number) =>
    page && live.send({ type: "show_bible", reference: `${page.book_name} ${page.chapter}:${v}`, version });
  function submit(e: SubmitEvent) {
    e.preventDefault();
    clearTimeout(timer);
    (document.activeElement as HTMLElement | null)?.blur();
    void open(text);
  }

  const near = (d: 1 | -1) => {
    if (!page) return null;
    const c = page.chapter + d;
    if (c >= 1 && c <= page.chapters) return { ref: `${page.book_name} ${c}`, label: `cap. ${c}` };
    const b = BIBLE_BOOKS[page.book - 1 + d];
    return b ? { ref: `${b.name} ${d > 0 ? 1 : b.chapters}`, label: `${b.name} ${d > 0 ? 1 : b.chapters}` } : null;
  };
  const before = $derived(near(-1));
  const after = $derived(near(1));
  function jump(ref: string) {
    text = "";
    void open(ref);
  }
</script>

<StopStrip stop={stopVerse(s)} />
<form onsubmit={submit}>
  <input type="search" bind:value={text} oninput={typing} placeholder="Ex.: jo 3 16" autocomplete="off" autocorrect="off" spellcheck="false" enterkeyhint="search" />
</form>
<div class="chips">
  {#each versions as v (v.abbrev)}
    <button class={{ on: v.abbrev === version }} onclick={() => live.send({ type: "set_bible_version", version: v.abbrev })}>{v.abbrev}</button>
  {/each}
  {#if before}<button onclick={() => jump(before.ref)}>‹ {before.label}</button>{/if}
  {#if after}<button onclick={() => jump(after.ref)}>{after.label} ›</button>{/if}
</div>
{#if loaded && !versions.length}<p class="sub">Nenhuma Bíblia instalada no computador.</p>{/if}
{#if missing}<p class="sub">Não achei. Tente assim: jo 3 16</p>{/if}
{#if page}
  <h2>{page.book_name} {page.chapter}</h2>
  <div class="vs">
    {#each page.verses as v (v.verse)}
      <button id={`rv-${v.verse}`} class={{ air: v.verse === verseOn, want: v.verse === page.verse_start }} onclick={() => project(v.verse)}><b>{v.verse}</b> {v.text}</button>
    {/each}
  </div>
{/if}
<div class="bar">
  <div class="rr">
    <button class="rb" onclick={() => live.send({ type: "prev" })}>‹ Anterior</button>
    <button class="rb pri" onclick={() => live.send({ type: "next" })}>Próximo ›</button>
  </div>
</div>

<style>
  input { width: 100%; height: 48px; border-radius: 12px; border: 1px solid var(--bd); background: var(--s1); padding: 0 14px; font-size: 17px; color: var(--tx); }
  input:focus { outline: none; border-color: var(--pr); }
  h2 { margin: 0; font-size: 17px; }
  .vs { display: grid; gap: 4px; }
  .vs button { display: block; height: auto; text-align: left; white-space: normal; background: none; font-weight: 400; font-size: 17px; line-height: 1.4; padding: 10px 12px;
    border-radius: 12px; border: 2px solid transparent; }
  .vs b { color: var(--pr-l); margin-right: 4px; }
  .vs .want { border-color: var(--pr); }
  .vs .air { border-color: var(--live); background: color-mix(in srgb, var(--pr) 25%, transparent); }
</style>
