<script lang="ts">
  // Nada no ar (prancha 16d): busca grande (abre a busca geral com o que foi
  // digitado), atalhos e o que foi projetado por último.
  import { live } from "../../live.svelte";
  import { INTERACTIVE_COLOR, KIND_COLOR } from "../../kinds";
  import Icon from "../Icon.svelte";
  import { recentItems } from "./recents";

  type Go = "bible" | "songs" | "media" | "interactive";
  let { onsearch, ongo }: { onsearch: (text: string) => void; ongo: (view: Go) => void } = $props();

  const items = $derived(live.state ? recentItems(live.state, null, 6) : []);
  const SHORT: { go: Go; label: string; color: string }[] = [
    { go: "bible", label: "Bíblia", color: KIND_COLOR.bible },
    { go: "songs", label: "Músicas", color: KIND_COLOR.song },
    { go: "media", label: "Mídia", color: KIND_COLOR.video },
    { go: "interactive", label: "Contagem", color: INTERACTIVE_COLOR },
  ];

  let query = $state("");
  function typed() {
    if (!query) return;
    onsearch(query);
    query = "";
  }
</script>

<div class="lid scroll">
  <div class="lid-in">
    <label class="lid-search">
      <Icon name="search" size={20} />
      <input bind:value={query} oninput={typed} placeholder="Digite: jo 3 16, um trecho da música, um vídeo…" />
    </label>

    <span class="lid-k">Atalhos</span>
    <div class="lid-short">
      {#each SHORT as sc (sc.go)}
        <button onclick={() => ongo(sc.go)}><i style:background={sc.color}></i>{sc.label}</button>
      {/each}
    </div>

    {#if items.length}
      <span class="lid-k">Continuar projeção</span>
      <div class="lid-list">
        {#each items as r (r.key)}
          <button class="lid-row" style:--c={r.color} onclick={() => r.resume()}>
            <b>{r.title}</b>
            <span>{r.label}{r.stopped ? ` · ${r.stopped}` : ""}</span>
            <em><Icon name="play" size={12} /> Continuar</em>
          </button>
        {/each}
      </div>
    {/if}
  </div>
</div>

<style>
  .lid { flex: 1; min-height: 0; background: var(--s1); border-radius: 12px; }
  .lid-in { max-width: 720px; margin: 0 auto; padding: 48px 24px 24px; display: flex; flex-direction: column; }
  .lid-search { display: flex; align-items: center; gap: 12px; height: 56px; padding: 0 18px; border-radius: 10px;
    background: var(--s2); border: 2px solid var(--pr); color: var(--pr-l); }
  .lid-search input { flex: 1; min-width: 0; height: 100%; border: 0; background: transparent; font-size: 15px; padding: 0; box-shadow: none; outline: none; }
  .lid-k { margin: 28px 0 10px; font-size: 11px; font-weight: 600; letter-spacing: .04em; text-transform: uppercase; color: var(--mu); }
  .lid-short { display: grid; grid-template-columns: repeat(4, 1fr); gap: 12px; }
  .lid-short button { height: 40px; justify-content: flex-start; gap: 10px; padding: 0 14px; border-radius: 10px; font-size: 13px; font-weight: 600; }
  .lid-short i { width: 7px; height: 7px; border-radius: 50%; }
  .lid-list { display: flex; flex-direction: column; gap: 6px; }
  .lid-row {
    position: relative; display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1.2fr) auto; align-items: center; gap: 12px;
    height: 34px; padding: 0 14px 0 16px; border-radius: 0 6px 6px 0; background: var(--s2); font-weight: 400; text-align: left;
  }
  .lid-row::before { content: ""; position: absolute; left: 0; top: 0; bottom: 0; width: 3px; background: var(--c); }
  .lid-row:hover { background: var(--s3); }
  .lid-row b { font-size: 13px; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .lid-row span { font-size: 12px; color: var(--mu); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .lid-row em { display: flex; align-items: center; gap: 4px; font-style: normal; font-size: 12px; font-weight: 600; color: var(--pr-l); }
</style>
