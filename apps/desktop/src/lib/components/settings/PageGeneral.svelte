<script lang="ts">
  // Geral: nome da igreja e deste computador, o que acontece ao abrir.
  import { live } from "../../live.svelte";
  import { DEFAULT_GENERAL } from "../../settings";
  import Card from "./Card.svelte";
  import PageHead from "./PageHead.svelte";
  import Row from "./Row.svelte";

  let { onwizard }: { onwizard: () => void } = $props();
  const g = $derived(live.general!);
</script>

<PageHead title="Geral" sub="O nome da igreja, deste computador e o que acontece ao abrir o Lumen." />

<div class="grid">
  <Card title="Igreja">
    <Row label="Nome da igreja" hint="Aparece na tela de logo (F3) e no app do celular." stack>
      <input class="wide" bind:value={g.church_name} placeholder="Ex.: Igreja Batista Esperança" />
    </Row>
    <Row label="Nome deste computador" hint="É assim que o celular encontra este computador na rede." stack>
      <input class="wide" bind:value={g.computer_name} placeholder="Ex.: Computador da mesa de som" />
    </Row>
  </Card>

  <Card title="Ao usar" onrestore={() => { g.show_service = DEFAULT_GENERAL.show_service; g.auto_open_output = DEFAULT_GENERAL.auto_open_output; }}>
    <Row label="Mostrar a ordem do culto" changed={g.show_service !== DEFAULT_GENERAL.show_service}
      hint="Coluna com a lista do culto montada antes. Desligada, você projeta direto das músicas, da Bíblia e da mídia.">
      <input type="checkbox" class="switch" bind:checked={g.show_service} />
    </Row>
    <Row label="Abrir o telão sozinho ao iniciar" changed={g.auto_open_output !== DEFAULT_GENERAL.auto_open_output}
      hint="Quando o Lumen abrir e o monitor do telão estiver ligado.">
      <input type="checkbox" class="switch" bind:checked={g.auto_open_output} />
    </Row>
    <Row label="Refazer o assistente inicial" hint="Escolhe de novo o telão, o desempenho e o celular, passo a passo." advanced>
      <button onclick={onwizard}>Abrir assistente</button>
    </Row>
  </Card>
</div>

<style>
  .grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(420px, 1fr)); gap: 22px; align-items: start; }
  .wide { width: 100%; height: 42px !important; font-size: 15px; }
</style>
