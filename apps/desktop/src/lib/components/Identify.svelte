<script lang="ts">
  // Número grande mostrado em cada monitor ao clicar em "Identificar telas".
  let { n, name }: { n: string; name: string } = $props();
</script>

<main>
  <div class="n">{n}</div>
  <div class="name">{name}</div>
</main>

<style>
  main { width: 100vw; height: 100vh; display: grid; place-content: center; text-align: center;
    background: linear-gradient(135deg, #6c5ce7, #3b1f52); color: #fff; font-family: system-ui, sans-serif; }
  .n { font-size: 150px; font-weight: 800; line-height: 1; }
  .name { font-size: 20px; opacity: 0.85; margin-top: 8px; }
</style>
