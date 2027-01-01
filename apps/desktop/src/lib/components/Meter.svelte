<script lang="ts">
  // Medidor de som: verde, amarelo perto do máximo e vermelho no máximo.
  let { level, label }: { level: number; label?: string } = $props();
  const shown = $derived(Math.round(Math.min(1, Math.max(0, level)) * 100));
</script>

<div class="mt" role="img" aria-label={label ?? "Medidor de som"}><i style:clip-path={`inset(0 ${100 - shown}% 0 0)`}></i></div>

<style>
  .mt { width: 100%; height: 6px; border-radius: 999px; background: var(--s3); overflow: hidden; }
  .mt i { display: block; height: 100%; background: linear-gradient(to right, var(--ok) 78%, var(--warn) 78% 95%, var(--live) 95%); }
</style>
