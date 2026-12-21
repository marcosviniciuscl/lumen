<script lang="ts">
  // Cartão de uma seção (prancha 13a): título, "Restaurar" e as linhas.
  import type { Snippet } from "svelte";
  import Icon from "../Icon.svelte";

  let {
    title,
    sub = "",
    icon = "",
    count = null,
    onrestore,
    wide = false,
    actions,
    children,
  }: {
    title: string;
    sub?: string;
    icon?: string;
    count?: number | null;
    /** Volta a seção ao padrão. */
    onrestore?: () => void;
    /** Ocupa as duas colunas. */
    wide?: boolean;
    actions?: Snippet;
    children: Snippet;
  } = $props();
</script>

<section class={["card", { wide }]}>
  <header>
    {#if icon}<span class="ic"><Icon name={icon} size={18} /></span>{/if}
    <h3>{title}{#if count !== null}<span class="count">{count}</span>{/if}</h3>
    <span class="grow"></span>
    {#if actions}{@render actions()}{/if}
    {#if onrestore}<button class="restore" onclick={onrestore}>Restaurar</button>{/if}
  </header>
  {#if sub}<p class="sub">{sub}</p>{/if}
  <div class="rows">{@render children()}</div>
</section>

<style>
  .card { background: var(--s1); border-radius: 16px; padding: 22px 24px 18px; min-width: 0; }
  .card.wide { grid-column: 1 / -1; }
  header { display: flex; align-items: center; gap: 10px; min-height: 26px; }
  h3 { margin: 0; font-size: 17px; font-weight: 700; display: flex; align-items: center; gap: 16px; }
  .ic { color: var(--warn); display: grid; }
  .count { font-size: 14px; color: var(--mu); font-weight: 600; }
  .grow { flex: 1; }
  .restore { height: 26px; padding: 0 4px; background: transparent; color: var(--pr-l); font-size: 12px; font-weight: 700; }
  .restore:hover { background: transparent; text-decoration: underline; }
  .sub { margin: 4px 0 0; color: var(--mu); font-size: 12px; }
  .rows { display: flex; flex-direction: column; margin-top: 10px; }
</style>
