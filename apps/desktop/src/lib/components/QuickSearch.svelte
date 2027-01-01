<script lang="ts">
  // Ctrl+K: busca em tudo. Versículo ("jo 3 16"), música, vídeo/imagem/áudio,
  // apresentação, cena, ação (Limpar, Preto…), configuração e telas.
  // Teclado: ↑/↓ escolhem, Enter executa (projeta), Ctrl+Enter só põe na
  // prévia, Esc fecha.
  import { onMount, tick, untrack } from "svelte";
  import { api, type BibleLookup, type MediaItem, type ServiceItem } from "../api";
  import { ACTIONS, keyLabel, keysFor, runAction } from "../controls.svelte";
  import { live } from "../live.svelte";
  import { fold, pageLabel, SEARCH, type PageId } from "../settings";
  import { screens } from "../screens.svelte";
  import { dlog } from "../debug";
  import Icon from "./Icon.svelte";

  export type GoTo = "live" | "songs" | "bible" | "media" | "scenes" | "interactive" | "sound" | "screens" | "plugins" | "settings";
  type MediaTab = "videos" | "images" | "audios" | "presentations";

  let {
    open = $bindable(false),
    start = "",
    onview,
    onverse,
    onsettings,
    onsong,
  }: {
    open?: boolean;
    /** Texto já digitado ao abrir (a busca grande da tela Ao vivo). */
    start?: string;
    /** Abre uma tela (e a aba da Mídia). */
    onview: (view: GoTo, tab?: MediaTab) => void;
    /** Versículo projetado. Sem isto, abre a tela da Bíblia. */
    onverse?: () => void;
    /** Abre Configurações nesta página e destaca a opção. */
    onsettings: (page: PageId, label: string) => void;
    /** Mostra a música (item do culto) na tela Músicas. */
    onsong: (itemId: string) => void;
  } = $props();

  type Result = {
    group: string;
    icon: string;
    label: string;
    hint?: string;
    /** Texto à direita (tecla, "Projetar"). */
    side?: string;
    /** Ctrl+Enter faz algo diferente (prévia). */
    previewable?: boolean;
    run: (preview: boolean) => unknown;
  };

  let q = $state("");
  let sel = $state(0);
  let inputEl: HTMLInputElement | undefined = $state();
  let listEl: HTMLDivElement | undefined = $state();
  let found = $state<Result[]>([]);

  onMount(() => screens.init());

  // Versão da Bíblia: a última escolhida em qualquer lugar (LiveState.bible_version), ou a primeira instalada.
  let version = "";
  async function bibleVersion() {
    const saved = live.state?.bible_version ?? "";
    const list = await api.bibleVersions().catch(() => []);
    version = list.find((v) => v.abbrev.toUpperCase() === saved.toUpperCase())?.abbrev ?? list[0]?.abbrev ?? "";
    return version;
  }

  $effect(() => {
    if (!open) return;
    q = untrack(() => start);
    sel = 0;
    void tick().then(() => {
      inputEl?.focus();
      inputEl?.setSelectionRange(q.length, q.length);
    });
  });

  const close = () => (open = false);
  const words = (s: string) => fold(s).split(/\s+/).filter(Boolean);
  const matches = (text: string, query: string) => {
    const t = fold(text);
    return words(query).every((w) => t.includes(w));
  };

  // ----- o que vai ao ar -----

  async function showSong(id: number, preview: boolean) {
    const find = (items: ServiceItem[]) => items.find((i) => i.kind === "song" && i.source === String(id));
    let it = find(live.state?.service.items ?? []);
    if (!it) {
      // Na hora: sai do culto num dia novo.
      await live.send({ type: "add_song", song_id: id, adhoc: true });
      const s = await api.getState();
      it = find(s.service.items) ?? s.service.items[s.service.items.length - 1];
    }
    if (!it) return;
    await live.send({ type: preview ? "preview" : "go_live", item: it.id, slide: 0 });
    onsong(it.id);
  }

  async function showMedia(m: MediaItem, preview: boolean) {
    await live.send({ type: "add_media", media_id: m.id, adhoc: true });
    const s = await api.getState();
    const it = s.service.items.find((i) => i.kind === m.kind && i.source === String(m.id) && i.adhoc) ??
      s.service.items.find((i) => i.kind === m.kind && i.source === String(m.id));
    if (it) await live.send({ type: preview ? "preview" : "go_live", item: it.id, slide: 0 });
  }

  const sceneOutput = $derived(!live.state?.scene_set.on ? null : screens.list.find((o) => o.role === "presentation" && o.scenes) ?? null);

  // ----- resultados -----

  const VIEWS: { label: string; icon: string; view: GoTo; tab?: MediaTab; words?: string }[] = [
    { label: "Ao vivo", icon: "play", view: "live", words: "agora telão no ar controle próximo início" },
    { label: "Músicas", icon: "music", view: "songs", words: "letra cifra louvor" },
    { label: "Bíblia", icon: "book", view: "bible", words: "versiculo capitulo" },
    { label: "Mídia › Vídeos", icon: "video", view: "media", tab: "videos" },
    { label: "Mídia › Imagens", icon: "image", view: "media", tab: "images", words: "foto" },
    { label: "Mídia › Áudios", icon: "music", view: "media", tab: "audios", words: "musica playback" },
    { label: "Mídia › Apresentações", icon: "file", view: "media", tab: "presentations", words: "powerpoint pdf slides" },
    { label: "Cenas", icon: "camera", view: "scenes", words: "camera câmera pastor" },
    { label: "Som", icon: "volume", view: "sound", words: "computador programas chrome mixer volume saída caixa mesa fone técnico medidor áudio mudo" },
    { label: "Interativos", icon: "clock", view: "interactive", words: "quiz sorteio contagem" },
    { label: "Telas e saídas", icon: "monitor", view: "screens", words: "telao projetor monitor" },
    { label: "Plugins", icon: "puzzle", view: "plugins", words: "modulos" },
    { label: "Configurações", icon: "settings", view: "settings", words: "ajustes" },
  ];

  function staticResults(query: string): Result[] {
    const out: Result[] = [];
    const empty = !query.trim();
    const actions = ACTIONS.filter((a) => a.id !== "search" && (empty || matches(a.label, query)));
    for (const a of actions.slice(0, empty ? 8 : 5)) {
      const keys = keysFor(a.id, live.general?.controls);
      out.push({ group: "Ações", icon: "zap", label: a.label, side: keys.length ? keyLabel(keys[0]) : undefined, run: () => runAction(a.id) });
    }
    const scenes = sceneOutput ? (live.state?.scene_set.scenes ?? []).filter((s) => !empty && matches(s.name, query)) : [];
    for (const s of scenes.slice(0, 5)) {
      out.push({
        group: "Cenas", icon: "camera", label: s.name, hint: "Enter: no ar · Ctrl+Enter: prévia", previewable: true,
        run: (p) => live.send({ type: p ? "scene_preview" : "scene_program", output: sceneOutput!.id, scene: s.id }),
      });
    }
    if (!empty) {
      const settings = SEARCH.filter((s) => matches(`${s.label} ${s.words ?? ""} ${pageLabel(s.page)}`, query));
      for (const s of settings.slice(0, 5)) {
        out.push({ group: "Configurações", icon: "settings", label: s.label, hint: pageLabel(s.page), run: () => onsettings(s.page, s.label) });
      }
    }
    const views = VIEWS.filter((v) => (v.view !== "scenes" || live.state?.scene_set.on) && (empty || matches(`${v.label} ${v.words ?? ""}`, query)));
    for (const v of views.slice(0, empty ? 12 : 5)) {
      out.push({ group: "Ir para", icon: v.icon, label: v.label, run: () => onview(v.view, v.tab) });
    }
    return out;
  }

  // Bíblia, músicas, mídia e apresentações vêm do núcleo (com uma pausa curta
  // enquanto digita). Resposta velha que chega depois é ignorada.
  let ask = 0;
  $effect(() => {
    if (!open) return;
    const query = q.trim();
    const mine = ++ask;
    const base = staticResults(query);
    found = base;
    sel = 0;
    if (!query) return;
    const t = setTimeout(async () => {
      const like = /\d/.test(query) && /\p{L}/u.test(query);
      const [bible, songs, media, pres] = await Promise.all([
        like ? bibleVersion().then((v) => (v ? api.bibleLookup(query, v) : null)).catch(() => null) : null,
        api.searchSongs(query).catch(() => []),
        api.listMedia("all", query).catch(() => []),
        api.listPresentations(query).catch(() => []),
      ]);
      if (mine !== ask) return;
      const r: Result[] = [];
      if (bible && bible.verses.length) r.push(...bibleResults(bible));
      for (const s of songs.slice(0, 5)) {
        r.push({
          group: "Músicas", icon: "music", label: s.title, hint: [s.artist, s.key && `Tom ${s.key}`].filter(Boolean).join(" · "),
          side: "Projetar", previewable: true, run: (p) => showSong(s.id, p),
        });
      }
      for (const m of media.slice(0, 5)) {
        const audio = m.kind === "audio";
        r.push({
          group: "Mídia", icon: audio ? "music" : m.kind === "image" ? "image" : "video", label: m.name,
          hint: audio ? "Áudio" : m.kind === "image" ? "Imagem" : "Vídeo", side: audio ? "Tocar" : "Projetar",
          previewable: !audio, run: (p) => showMedia(m, p),
        });
      }
      for (const p of pres.slice(0, 4)) {
        r.push({
          group: "Apresentações", icon: "file", label: p.title, hint: `${p.slides.length} slides`, side: "Projetar", previewable: true,
          run: (pv) => live.send({ type: "show_presentation", id: p.id, preview: pv }),
        });
      }
      found = [...r, ...base];
      sel = 0;
    }, 120);
    return () => clearTimeout(t);
  });

  function bibleResults(b: BibleLookup): Result[] {
    const ref = (v: number) => `${b.book_name} ${b.chapter}:${v}`;
    const go = (v: number) => (p: boolean) => {
      live.send({ type: "show_bible", reference: ref(v), version, preview: p });
      if (onverse) onverse();
      else onview("bible");
    };
    if (b.verse_start) {
      const v = b.verses.find((x) => x.verse === b.verse_start);
      return [{ group: "Bíblia", icon: "book", label: ref(b.verse_start), hint: v?.text, side: "Projetar", previewable: true, run: go(b.verse_start) }];
    }
    return [{
      group: "Bíblia", icon: "book", label: `${b.book_name} ${b.chapter}`, hint: `Começa no versículo 1 · ${b.verses.length} versículos`,
      side: "Projetar", previewable: true, run: go(b.verses[0].verse),
    }];
  }

  async function choose(i: number, preview: boolean) {
    const r = found[i];
    if (!r) return;
    dlog(() => `busca “${q}” → ${r.group}: ${r.label}${preview ? " (prévia)" : ""}`);
    close();
    try {
      await r.run(preview && !!r.previewable);
    } catch (e) {
      live.showError(String(e));
    }
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      close();
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      e.stopPropagation();
      if (!found.length) return;
      sel = (sel + (e.key === "ArrowDown" ? 1 : found.length - 1)) % found.length;
      void tick().then(() => listEl?.querySelector(".qs-row.on")?.scrollIntoView({ block: "nearest" }));
    } else if (e.key === "Enter") {
      e.preventDefault();
      e.stopPropagation();
      void choose(sel, e.ctrlKey || e.metaKey);
    }
  }

  const groupStart = (i: number) => i === 0 || found[i - 1].group !== found[i].group;
</script>

{#if open}
  <div class="qs-back" role="presentation" onclick={close}>
    <div class="qs" role="dialog" aria-label="Buscar" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={() => {}}>
      <div class="qs-input">
        <Icon name="search" size={18} />
        <input bind:this={inputEl} bind:value={q} onkeydown={onKey} spellcheck="false"
          placeholder="Versículo (jo 3 16), música, vídeo, apresentação, cena, ação ou configuração…" />
        <kbd>Esc</kbd>
      </div>
      <div class="qs-list scroll" bind:this={listEl}>
        {#each found as r, i (i)}
          {#if groupStart(i)}<div class="qs-group">{r.group}</div>{/if}
          <button class={["qs-row", { on: i === sel }]} onmouseenter={() => (sel = i)} onclick={(e) => choose(i, e.ctrlKey || e.metaKey)}>
            <span class="qs-ic"><Icon name={r.icon} size={16} /></span>
            <span class="qs-txt">
              <span class="qs-label">{r.label}</span>
              {#if r.hint}<span class="qs-hint">{r.hint}</span>{/if}
            </span>
            {#if r.side}<span class="qs-side">{r.side}</span>{/if}
          </button>
        {:else}
          <p class="qs-empty">Nada encontrado. Tente uma referência como <b>sl 23</b> ou parte do nome.</p>
        {/each}
      </div>
      <div class="qs-foot">
        <span><kbd>↑</kbd><kbd>↓</kbd> escolher</span>
        <span><kbd>Enter</kbd> projetar / abrir</span>
        <span><kbd>Ctrl</kbd>+<kbd>Enter</kbd> só prévia</span>
      </div>
    </div>
  </div>
{/if}

<style>
  .qs-back { position: fixed; inset: 0; z-index: 60; background: rgba(5, 6, 10, 0.55); display: flex; justify-content: center;
    align-items: flex-start; padding-top: 12vh; }
  .qs { width: min(680px, calc(100vw - 40px)); max-height: 70vh; display: flex; flex-direction: column; border-radius: 14px;
    background: var(--s1); box-shadow: 0 24px 64px rgba(0, 0, 0, 0.5), inset 0 0 0 1px var(--bd); overflow: hidden; }
  .qs-input { display: flex; align-items: center; gap: 10px; padding: 0 16px; height: 56px; border-bottom: 1px solid var(--bd); color: var(--mu); flex: none; }
  .qs-input input { flex: 1; min-width: 0; height: 100%; border: 0; background: transparent; font-size: 16px; color: var(--tx); padding: 0; }
  .qs-input input:focus { outline: none; }
  .qs-list { overflow-y: auto; padding: 6px; flex: 1; min-height: 0; }
  .qs-group { padding: 10px 10px 4px; font-size: 11px; font-weight: 700; letter-spacing: 0.06em; text-transform: uppercase; color: var(--mu); }
  .qs-row { display: flex; align-items: center; justify-content: flex-start; gap: 12px; width: 100%; height: auto; min-height: 44px; padding: 6px 10px; border: 0;
    border-radius: 9px; background: transparent; color: var(--tx); text-align: left; }
  .qs-row.on { background: color-mix(in srgb, var(--pr) 18%, transparent); box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--pr) 55%, transparent); }
  .qs-ic { width: 30px; height: 30px; border-radius: 8px; display: grid; place-items: center; background: var(--s2); color: var(--pr-l); flex: none; }
  .qs-txt { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 1px; }
  .qs-label { font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .qs-hint { font-size: 12px; color: var(--mu); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .qs-side { font-size: 12px; color: var(--mu); flex: none; }
  .qs-row.on .qs-side { color: var(--pr-l); }
  .qs-empty { padding: 18px 12px; color: var(--mu); margin: 0; }
  .qs-foot { display: flex; gap: 18px; padding: 10px 16px; border-top: 1px solid var(--bd); font-size: 12px; color: var(--mu); flex: none; }
  kbd { display: inline-block; min-width: 18px; padding: 1px 5px; margin: 0 1px; border-radius: 5px; background: var(--s2);
    box-shadow: inset 0 -1px 0 var(--bd); font: 600 11px/1.5 inherit; text-align: center; color: var(--tx); }
</style>
