<script lang="ts">
  // Faixa "Continuar projeção" embaixo da tela Ao vivo (pranchas 16a a 16c):
  // cartões com o que já foi ao ar e onde parou, mais a busca (Ctrl K).
  import { live } from "../../live.svelte";
  import { ticker } from "../../time.svelte";
  import Icon from "../Icon.svelte";
  import { recentItems } from "./recents";

  let { exclude, onsearch }: { exclude: string | null; onsearch: () => void } = $props();

  // "faltam 04:12" da contagem anda sozinho.
  const clock = ticker(1000);
  const items = $derived(live.state ? recentItems(live.state, exclude, 8, clock.now) : []);
</script>

<section class="lr">
  <div class="lr-head">
    <strong>Continuar projeção</strong>
    <span class="lr-sub">volta de onde parou</span>
    <button class="lr-search" onclick={onsearch}>
      <Icon name="search" size={16} />
      <span>Buscar versículo, música, vídeo…</span>
      <kbd>Ctrl K</kbd>
    </button>
  </div>
  {#if items.length}
    <div class="lr-row">
      {#each items as r (r.key)}
        <button class="lr-card" style:--c={r.color} title="Continuar de onde parou" onclick={() => r.resume()}>
          <span class="lr-top"><b>{r.title}</b><small>{r.time}</small></span>
          <span class="lr-bot"><em>{r.label}</em>{#if r.stopped}<span>{r.stopped}</span>{/if}</span>
        </button>
      {/each}
    </div>
  {:else}
    <p class="lr-empty">O que for ao ar aparece aqui, para voltar com um clique.</p>
  {/if}
</section>

<style>
  .lr { flex-shrink: 0; background: var(--s1); border-radius: 12px; padding: 10px 18px 16px; display: flex; flex-direction: column; gap: 12px; }
  .lr-head { display: flex; align-items: center; gap: 24px; min-height: 34px; }
  .lr-head strong { font-size: 16px; white-space: nowrap; }
  .lr-sub { flex: 1; color: var(--dim); font-size: 12px; font-weight: 500; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .lr-search {
    width: 380px; max-width: 45%; height: 34px; justify-content: flex-start; gap: 8px; padding: 0 8px 0 12px; flex-shrink: 1;
    background: var(--s2); border: 1px solid var(--bd); border-radius: 8px; color: var(--mu); font-weight: 400; font-size: 13px;
  }
  .lr-search span { flex: 1; text-align: left; color: var(--dim); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .lr-search kbd { background: var(--s3); color: var(--mu); border-radius: 5px; padding: 2px 7px; font: 600 10px inherit; }
  /* Só uma linha: os que não cabem ficam escondidos. */
  .lr-row { display: grid; grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); grid-template-rows: 76px; grid-auto-rows: 0; row-gap: 0; column-gap: 12px; overflow: hidden; }
  .lr-card {
    position: relative; height: 76px; padding: 0 12px 0 14px; display: flex; flex-direction: column; align-items: stretch; justify-content: center; gap: 6px;
    background: var(--s2); border-radius: 10px; overflow: hidden; font-weight: 400; text-align: left;
  }
  .lr-card::before { content: ""; position: absolute; left: 0; top: 0; bottom: 0; width: 3px; background: var(--c); }
  .lr-card:hover { background: var(--s3); }
  .lr-top { display: flex; align-items: baseline; gap: 8px; min-width: 0; }
  .lr-top b { flex: 1; min-width: 0; font-size: 14px; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .lr-top small { color: var(--dim); font-size: 11px; font-weight: 500; }
  .lr-bot { display: flex; gap: 16px; font-size: 12px; font-weight: 500; color: var(--mu); white-space: nowrap; overflow: hidden; }
  .lr-bot em { font-style: normal; font-weight: 600; color: var(--c); }
  .lr-bot span { overflow: hidden; text-overflow: ellipsis; }
  .lr-empty { margin: 0 0 4px; color: var(--dim); font-size: 13px; }
</style>
