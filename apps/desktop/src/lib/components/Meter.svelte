<script lang="ts">
  // Medidor de som: verde, amarelo perto do máximo e vermelho no máximo. Em pé (`tall`), vira as
  // luzes da mesa de som.
  let { level, label, tall = false, dim = false }: { level: number; label?: string; tall?: boolean; /** Cinza: o som chega, mas não sai para o público. */ dim?: boolean } = $props();
  const shown = $derived(Math.round(Math.min(1, Math.max(0, level)) * 100));
</script>

<div class={["mt", { tall, dim }]} role="img" aria-label={label ?? "Medidor de som"}>
  <i style:clip-path={tall ? `inset(${100 - shown}% 0 0 0)` : `inset(0 ${100 - shown}% 0 0)`}></i>
</div>

<style>
  .mt { width: 100%; height: 6px; border-radius: 999px; background: var(--s3); overflow: hidden; }
  .mt i { display: block; height: 100%; background: linear-gradient(to right, var(--ok) 78%, var(--warn) 78% 95%, var(--live) 95%); }
  .mt.tall { width: 10px; height: 100%; border-radius: 2px;
    -webkit-mask-image: repeating-linear-gradient(to top, #000 0 5px, transparent 5px 8px);
    mask-image: repeating-linear-gradient(to top, #000 0 5px, transparent 5px 8px); }
  .mt.tall i { background: linear-gradient(to top, var(--ok) 78%, var(--warn) 78% 95%, var(--live) 95%); transition: clip-path 0.09s linear; }
  .mt.dim i { filter: grayscale(1); opacity: 0.75; }
</style>
