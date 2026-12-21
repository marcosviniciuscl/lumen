<script lang="ts">
  // Plugins: liga e desliga as partes do Lumen (desligar só esconde do menu).
  import { MODULES, modules } from "../../modules.svelte";
  import Icon from "../Icon.svelte";
  import Card from "./Card.svelte";
  import PageHead from "./PageHead.svelte";
  import Row from "./Row.svelte";

  let { onplugins }: { onplugins: () => void } = $props();
</script>

<PageHead title="Plugins" sub="Ligue só o que sua igreja usa. Desligar esconde do menu; nada é apagado.">
  {#snippet actions()}<button onclick={onplugins}><Icon name="puzzle" size={16} /> Abrir Plugins</button>{/snippet}
</PageHead>

<div class="grid">
  <Card title="Módulos ligados" count={MODULES.filter((m) => modules.on(m.id)).length}>
    {#each MODULES as m}
      <Row label={m.name} hint={m.desc} changed={!modules.on(m.id)}>
        <input type="checkbox" class="switch" checked={modules.on(m.id)} onchange={(e) => modules.set(m.id, e.currentTarget.checked)} />
      </Row>
    {/each}
  </Card>
</div>

<style>
  .grid { display: grid; grid-template-columns: minmax(0, 760px); gap: 22px; }
</style>
