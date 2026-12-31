<script lang="ts">
  // Configurações (pranchas 13a, 13b e 13c): barra lateral com busca e as
  // páginas. Não tem botão Salvar: cada mudança vale na hora e é gravada
  // sozinha logo depois.
  import { api } from "../../api";
  import { live } from "../../live.svelte";
  import { fold, PAGES, pageLabel, SEARCH } from "../../settings";
  import Icon from "../Icon.svelte";
  import { sui } from "./ui.svelte";
  import PageText from "./PageText.svelte";
  import PageGeneral from "./PageGeneral.svelte";
  import PageAppearance from "./PageAppearance.svelte";
  import PageBible from "./PageBible.svelte";
  import PageSongs from "./PageSongs.svelte";
  import PageMedia from "./PageMedia.svelte";
  import PageScreens from "./PageScreens.svelte";
  import PageRemote from "./PageRemote.svelte";
  import PageControls from "./PageControls.svelte";
  import PagePlugins from "./PagePlugins.svelte";
  import PageBackup from "./PageBackup.svelte";
  import PagePerf from "./PagePerf.svelte";

  let { onwizard, onscreens, onplugins }: { onwizard: () => void; onscreens: () => void; onplugins: () => void } =
    $props();

  let query = $state("");
  const results = $derived.by(() => {
    const q = fold(query.trim());
    if (!q) return [];
    const words = q.split(/\s+/);
    // Começo de palavra vale mais que meio ("porta" acha Porta antes de importar);
    // o nome da configuração vale mais que as palavras extras.
    const score = (s: (typeof SEARCH)[number]) => {
      const label = fold(s.label);
      const hay = fold(`${s.label} ${s.words ?? ""} ${pageLabel(s.page)}`);
      let total = 0;
      for (const w of words) {
        const esc = w.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
        const start = new RegExp(`(^|[^a-z0-9])${esc}`);
        if (new RegExp(`(^|[^a-z0-9])${esc}($|[^a-z0-9])`).test(label)) total += 6;
        else if (start.test(label)) total += 4;
        else if (label.includes(w)) total += 2;
        else if (start.test(hay)) total += 2;
        else if (hay.includes(w)) total += 1;
        else return 0;
      }
      return total;
    };
    return SEARCH.map((s, i) => ({ s, i, n: score(s) }))
      .filter((x) => x.n > 0)
      .sort((a, b) => b.n - a.n || a.i - b.i)
      .slice(0, 30)
      .map((x) => x.s);
  });

  // Gravação automática: o que mudou vai para o programa um instante depois
  // (digitar o nome da igreja não grava a cada letra).
  let savedGeneral = JSON.stringify(live.general);
  let savedPerf = JSON.stringify(live.perf);
  $effect(() => {
    const g = JSON.stringify(live.general);
    const p = JSON.stringify(live.perf);
    if (g === savedGeneral && p === savedPerf) return;
    const t = setTimeout(async () => {
      try {
        if (p !== savedPerf) {
          savedPerf = p;
          await api.setPerf(JSON.parse(p));
        }
        if (g !== savedGeneral && live.general) {
          const before = JSON.parse(savedGeneral);
          const next = JSON.parse(g);
          savedGeneral = g;
          await api.setGeneral(next);
          // Linhas por slide mudaram: as músicas do culto são divididas de novo.
          if (before?.text?.max_lines !== next.text.max_lines || before?.song_blank_end !== next.song_blank_end) {
            const ids = new Set((live.state?.service.items ?? []).filter((i) => i.kind === "song" && i.source).map((i) => Number(i.source)));
            for (const id of ids) await live.send({ type: "refresh_song", song_id: id });
          }
          // Versículos do culto divididos de novo (as partes dependem também do tamanho da letra).
          if (before?.text?.bible_max_lines !== next.text.bible_max_lines || (next.text.bible_max_lines && before?.text?.size !== next.text.size)) {
            await live.send({ type: "refresh_bible" });
          }
        }
      } catch (e) {
        live.showError(String(e));
      }
    }, 400);
    return () => clearTimeout(t);
  });
</script>

<div class="settings">
  <aside class="side">
    <h2>Configurações</h2>
    <label class="search">
      <Icon name="search" size={15} />
      <input bind:value={query} placeholder="Buscar configuração…" />
      {#if query}<button class="x" onclick={() => (query = "")} aria-label="Limpar busca"><Icon name="x" size={14} /></button>{/if}
    </label>

    <nav class="scroll">
      {#if query.trim()}
        {#each results as r}
          <button class="item result" onclick={() => sui.reveal(r.page, r.label)}>
            <span>{r.label}</span><small>{pageLabel(r.page)}</small>
          </button>
        {:else}
          <p class="none">Nada com “{query}”.</p>
        {/each}
      {:else}
        {#each PAGES as g}
          <span class="group">{g.group}</span>
          {#each g.items as it}
            <button class={["item", { on: sui.page === it.id }]} onclick={() => (sui.page = it.id)}>
              <Icon name={it.icon} size={17} /> {it.label}
            </button>
          {/each}
        {/each}
      {/if}
    </nav>

    <label class="adv">
      <span class="t"><strong>Mostrar opções avançadas</strong>
        <input type="checkbox" class="switch" checked={sui.advanced} onchange={(e) => sui.setAdvanced(e.currentTarget.checked)} /></span>
      <small>{sui.advanced ? "Todas as opções visíveis. Itens avançados marcados em roxo." : "Só o essencial. Tudo já vem configurado para funcionar."}</small>
    </label>
  </aside>

  <main class="page scroll">
    {#if live.general}
      {#key sui.page}
        {#if sui.page === "text"}<PageText />
        {:else if sui.page === "general"}<PageGeneral {onwizard} />
        {:else if sui.page === "appearance"}<PageAppearance />
        {:else if sui.page === "bible"}<PageBible />
        {:else if sui.page === "songs"}<PageSongs />
        {:else if sui.page === "media"}<PageMedia />
        {:else if sui.page === "screens"}<PageScreens {onscreens} />
        {:else if sui.page === "remote"}<PageRemote />
        {:else if sui.page === "controls"}<PageControls />
        {:else if sui.page === "plugins"}<PagePlugins {onplugins} />
        {:else if sui.page === "backup"}<PageBackup />
        {:else if sui.page === "perf"}<PagePerf />{/if}
      {/key}
    {/if}
  </main>
</div>

<style>
  .settings { height: 100%; display: grid; grid-template-columns: 300px minmax(0, 1fr); }
  .side { background: var(--s1); border-right: 1px solid var(--bd); display: flex; flex-direction: column; min-height: 0; padding: 30px 12px 16px; }
  h2 { margin: 0 12px 18px; font-size: 22px; font-weight: 800; }
  .search { display: flex; align-items: center; gap: 8px; margin: 0 4px 18px; padding: 0 12px; height: 40px; border-radius: 10px;
    background: var(--bg); color: var(--dim); }
  .search input { flex: 1; min-width: 0; border: 0; background: transparent; height: 38px; padding: 0; font-size: 13px; }
  .x { height: 24px; width: 24px; padding: 0; background: transparent; color: var(--mu); }
  nav { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 2px; }
  .group { margin: 14px 12px 6px; font-size: 10.5px; font-weight: 700; letter-spacing: 0.12em; text-transform: uppercase; color: var(--dim); }
  .group:first-child { margin-top: 0; }
  .item { justify-content: flex-start; gap: 12px; height: 36px; padding: 0 12px; background: transparent; color: var(--tx);
    font-weight: 500; font-size: 13.5px; flex: none; }
  .item :global(svg) { color: var(--mu); }
  .item:hover { background: var(--s2); }
  .item.on { background: color-mix(in srgb, var(--pr) 16%, transparent); font-weight: 700; }
  .item.on :global(svg) { color: var(--pr-l); }
  .result { height: auto; padding: 8px 12px; flex-direction: column; align-items: flex-start; gap: 2px; white-space: normal; text-align: left; }
  .result small { color: var(--dim); font-size: 11px; font-weight: 400; }
  .none { color: var(--mu); font-size: 13px; margin: 4px 12px; }
  .adv { margin: 12px 4px 0; padding: 16px 14px; border-radius: 12px; background: var(--bg); display: flex; flex-direction: column; gap: 10px; cursor: pointer; }
  .adv .t { display: flex; align-items: center; justify-content: space-between; gap: 10px; font-size: 13.5px; }
  .adv small { color: var(--mu); font-size: 11.5px; line-height: 1.45; }
  .page { min-width: 0; min-height: 0; background: var(--bg); padding: 30px 40px 40px; }
</style>
