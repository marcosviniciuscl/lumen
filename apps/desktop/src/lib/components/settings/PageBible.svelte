<script lang="ts">
  // Bíblia: versões instaladas e como a referência aparece.
  import { live } from "../../live.svelte";
  import StepBible from "../setup/StepBible.svelte";
  import Card from "./Card.svelte";
  import PageHead from "./PageHead.svelte";
  import Row from "./Row.svelte";

  const t = $derived(live.general!.text);
</script>

<PageHead title="Bíblia" sub="Versões instaladas e como os versículos aparecem no telão." />

<div class="grid">
  <Card title="Versões da Bíblia">
    <div id="cfg-versoes-da-biblia" class="body"><StepBible /></div>
  </Card>
  <Card title="No telão">
    <Row label="Mostrar referência do versículo" hint="Ex.: SALMOS 23:1 · NVI, embaixo do texto." changed={!t.show_reference}>
      <input type="checkbox" class="switch" checked={t.show_reference} onchange={(e) => (live.general!.text = { ...t, show_reference: e.currentTarget.checked })} />
    </Row>
    <p class="muted small">Fonte, tamanho e posição ficam em <b>Texto e slides</b> e valem para letras e versículos.</p>
  </Card>
</div>

<style>
  .grid { display: grid; grid-template-columns: minmax(0, 1.4fr) minmax(320px, 1fr); gap: 22px; align-items: start; }
  .body { padding-top: 6px; }
  .small { font-size: 12px; line-height: 1.5; margin: 8px 0 4px; }
  @media (max-width: 1250px) { .grid { grid-template-columns: minmax(0, 1fr); } }
</style>
