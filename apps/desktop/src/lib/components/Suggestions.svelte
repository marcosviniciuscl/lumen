<script lang="ts">
  // O que o Lumen percebeu e o que fazer. Só sugere: o botão leva à tela que resolve.
  import { onMount } from "svelte";
  import { dismissSuggestion, listSuggestions, onSuggestions, type Suggestion } from "../api";
  import Icon from "./Icon.svelte";

  let { onaction }: { onaction: (action: Suggestion["action"]) => void } = $props();
  let list = $state<Suggestion[]>([]);
  const first = $derived(list[0]);

  onMount(() => {
    let off = () => {};
    let gone = false;
    void onSuggestions((l) => (list = l)).then((f) => (gone ? f() : (off = f)));
    void listSuggestions().then((l) => (list = l)).catch(() => {});
    return () => {
      gone = true;
      off();
    };
  });

  function dismiss(id: string) {
    list = list.filter((s) => s.id !== id);
    void dismissSuggestion(id).catch(() => {});
  }
</script>

{#if first}
  <div class="sg" role="status">
    <span class="sg-dot"></span>
    <div class="sg-text">
      <strong>{first.title}</strong>
      <span>{first.body}</span>
    </div>
    {#if list.length > 1}<span class="sg-more" title="Há outras sugestões depois desta">+{list.length - 1}</span>{/if}
    <button class="sg-act" onclick={() => onaction(first.action)}>{first.label}</button>
    <button class="sg-x" title="Agora não" onclick={() => dismiss(first.id)}><Icon name="x" size={14} /></button>
  </div>
{/if}

<style>
  .sg {
    grid-area: sg;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 14px 8px 18px;
    background: var(--s1);
    border-bottom: 2px solid var(--warn);
  }
  .sg-dot { width: 10px; height: 10px; border-radius: 50%; background: var(--warn); flex: none; }
  .sg-text { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .sg-text span { font-size: 13px; color: var(--mu); }
  .sg-more { font-size: 12px; color: var(--mu); }
  .sg-act { flex: none; }
  .sg-x { flex: none; padding: 6px; display: grid; place-items: center; }
</style>
