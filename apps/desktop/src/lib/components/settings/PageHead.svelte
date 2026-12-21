<script lang="ts">
  import type { Snippet } from "svelte";
  let { title, sub, actions }: { title: string; sub: string; actions?: Snippet } = $props();
</script>

<header class="head">
  <div class="t">
    <h1>{title}</h1>
    <p>{sub}</p>
  </div>
  {#if actions}<div class="act">{@render actions()}</div>{/if}
</header>

<style>
  .head { display: flex; align-items: flex-start; gap: 20px; margin-bottom: 26px; }
  .t { flex: 1; min-width: 0; }
  h1 { margin: 0 0 8px; font-size: 28px; font-weight: 800; letter-spacing: -0.01em; }
  p { margin: 0; color: var(--mu); font-size: 14px; line-height: 1.5; }
  .act { display: flex; gap: 10px; flex: none; }
  .act :global(button) { height: 40px; padding: 0 22px; }
</style>
