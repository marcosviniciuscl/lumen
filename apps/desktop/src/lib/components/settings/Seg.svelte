<script lang="ts" generics="T extends string | number">
  // Botões lado a lado para escolher uma opção (Automático · P · M · G).
  let {
    options,
    value,
    onchange,
  }: { options: { value: T; label: string }[]; value: T; onchange: (v: T) => void } = $props();
</script>

<div class="seg" role="radiogroup">
  {#each options as o (o.value)}
    <button role="radio" aria-checked={o.value === value} class={{ on: o.value === value }} onclick={() => onchange(o.value)}>{o.label}</button>
  {/each}
</div>

<style>
  .seg { display: inline-flex; gap: 2px; padding: 4px; border-radius: 10px; background: var(--bg); flex: none; }
  button { height: 30px; padding: 0 14px; background: transparent; color: var(--mu); font-weight: 500; font-size: 13px; border-radius: 7px; }
  button:hover { background: var(--s2); color: var(--tx); }
  button.on { background: var(--s3); color: var(--tx); font-weight: 700; }
</style>
