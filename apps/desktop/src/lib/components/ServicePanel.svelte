<script lang="ts">
  // Ordem do culto: clique seleciona, arraste reordena.
  import { live } from "../live.svelte";
  import type { ItemKind } from "../api";
  import Icon from "./Icon.svelte";

  let { selectedId = $bindable() }: { selectedId: string | null } = $props();

  const colors: Record<ItemKind, string> = {
    song: "var(--pr-l)",
    bible: "var(--warn)",
    text: "var(--mu)",
    image: "var(--ok)",
    video: "var(--live)",
    audio: "#4fc3f7",
    presentation: "#ff8a65",
  };
  const kindLabel: Record<ItemKind, string> = {
    song: "Música",
    bible: "Bíblia",
    text: "Texto",
    image: "Imagem",
    video: "Vídeo",
    audio: "Áudio",
    presentation: "Apresentação",
  };

  const items = $derived(live.state?.service.items ?? []);
  let dragId = $state<string | null>(null);
  let overIndex = $state<number | null>(null);

  // Mantém uma seleção válida.
  $effect(() => {
    if (items.length && !items.some((i) => i.id === selectedId)) selectedId = items[0].id;
    if (!items.length) selectedId = null;
  });

  function drop(index: number) {
    if (dragId) live.send({ type: "move_item", item: dragId, to: index });
    dragId = null;
    overIndex = null;
  }

  function remove(id: string, e: Event) {
    e.stopPropagation();
    live.send({ type: "remove_item", item: id });
  }

  function clearAll() {
    if (confirm("Remover todos os itens da ordem do culto?")) live.send({ type: "clear_service" });
  }
</script>

<aside class="service">
  <div class="head">
    <span class="label">Ordem do culto</span>
    <span class="count">{items.length}</span>
  </div>

  <div class="list scroll">
    {#each items as item, i (item.id)}
      <div
        class={["item", { selected: item.id === selectedId, over: overIndex === i && dragId !== item.id }]}
        role="button"
        tabindex="0"
        draggable="true"
        ondragstart={() => (dragId = item.id)}
        ondragover={(e) => { e.preventDefault(); overIndex = i; }}
        ondragleave={() => (overIndex = null)}
        ondrop={() => drop(i)}
        ondragend={() => { dragId = null; overIndex = null; }}
        onclick={() => (selectedId = item.id)}
        onkeydown={(e) => e.key === "Enter" && (selectedId = item.id)}>
        <span class="bar" style:background={colors[item.kind]}></span>
        <div class="txt">
          <div class="title">{item.title}</div>
          <div class="sub">{item.subtitle || kindLabel[item.kind]}</div>
        </div>
        {#if live.state?.live?.item === item.id}
          <span class="badge">AO VIVO</span>
        {/if}
        <button class="ghost remove" title="Remover" onclick={(e) => remove(item.id, e)}>
          <Icon name="x" size={14} />
        </button>
      </div>
    {:else}
      <div class="empty">
        <p>O culto está vazio.</p>
        <p class="muted">Adicione músicas pela biblioteca ou versículos pela Bíblia.</p>
      </div>
    {/each}
  </div>

  {#if items.length}
    <div class="foot">
      <span class="muted">{items.length} itens</span>
      <button class="ghost" onclick={clearAll}><Icon name="trash" size={14} /> Limpar</button>
    </div>
  {/if}
</aside>

<style>
  .service {
    grid-area: service;
    background: var(--s1);
    border-right: 1px solid var(--bd);
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .head { display: flex; align-items: center; justify-content: space-between; padding: 20px 20px 12px; }
  .count { color: var(--dim); font-weight: 700; font-size: 12px; }
  .list { flex: 1; padding: 0 10px 10px; display: flex; flex-direction: column; gap: 4px; }
  .item {
    position: relative;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 10px 10px 12px;
    border-radius: 10px;
    border: 1px solid transparent;
    cursor: pointer;
    user-select: none;
  }
  .item:hover { background: var(--s2); }
  .item.selected { background: var(--s3); border-color: var(--pr); }
  .item.over { box-shadow: inset 0 2px 0 var(--pr); }
  .bar { width: 4px; align-self: stretch; border-radius: 2px; flex: none; }
  .txt { flex: 1; min-width: 0; }
  .title { font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .sub { color: var(--mu); font-size: 12px; margin-top: 3px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .badge { background: var(--live); color: #fff; font-size: 9px; font-weight: 800; padding: 3px 7px; border-radius: 999px; }
  .remove { width: 28px; height: 28px; padding: 0; opacity: 0; }
  .item:hover .remove { opacity: 1; }
  .empty { padding: 24px 12px; text-align: center; }
  .empty p { margin: 4px 0; }
  .foot { display: flex; align-items: center; justify-content: space-between; padding: 12px 16px; border-top: 1px solid var(--bd); }
</style>
