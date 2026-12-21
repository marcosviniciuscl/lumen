<script lang="ts">
  // Telas e saídas: monitor do telão e como ele é desenhado. A lista completa
  // de telas (retornos, telas pela rede) fica na tela Telas.
  import { live } from "../../live.svelte";
  import { forProfile, type PerfSettings } from "../../perf";
  import Icon from "../Icon.svelte";
  import StepScreens from "../setup/StepScreens.svelte";
  import Card from "./Card.svelte";
  import PageHead from "./PageHead.svelte";
  import Row from "./Row.svelte";
  import { tweakPerf } from "./perf";

  let { onscreens }: { onscreens: () => void } = $props();
  const base = $derived(forProfile(live.perf.profile === "custom" ? "balanced" : live.perf.profile));
  const pc = (k: keyof PerfSettings) => live.perf[k] !== base[k];
  // O mesmo objeto das configurações (mudanças gravam sozinhas).
  let general = $state(live.general!);
</script>

<PageHead title="Telas e saídas" sub="Em qual monitor fica o telão e como ele é desenhado.">
  {#snippet actions()}<button onclick={onscreens}><Icon name="monitor" size={16} /> Abrir Telas e saídas</button>{/snippet}
</PageHead>

<div class="grid">
  <Card title="Monitor do telão">
    <div id="cfg-monitor-do-telao" class="pad"><StepScreens bind:general /></div>
  </Card>

  <Card title="Desenho do telão" onrestore={() => tweakPerf({ native_render: true, output_resolution: base.output_resolution, max_outputs: base.max_outputs })}>
    <Row label="Telão HDMI nativo" hint="Desenha direto na placa de vídeo, mais leve. Desligue se a tela ficar preta."
      changed={!live.perf.native_render}>
      <input type="checkbox" class="switch" checked={live.perf.native_render} onchange={(e) => tweakPerf({ native_render: e.currentTarget.checked })} />
    </Row>
    <Row label="Resolução do telão" changed={pc("output_resolution")}>
      <select value={live.perf.output_resolution}
        onchange={(e) => tweakPerf({ output_resolution: e.currentTarget.value as PerfSettings["output_resolution"] })}>
        <option value="p720">720p (mais leve)</option>
        <option value="p1080">1080p Full HD</option>
        <option value="native">Do monitor (até 4K)</option>
      </select>
    </Row>
    <Row label="Telas ao mesmo tempo" hint="Telão, retornos e telas pela rede abertos juntos." changed={pc("max_outputs")}>
      <select value={live.perf.max_outputs} onchange={(e) => tweakPerf({ max_outputs: Number(e.currentTarget.value) })}>
        {#each [1, 2, 3, 4, 6, 8] as n}<option value={n}>{n}</option>{/each}
      </select>
    </Row>
    <p class="muted small">Retornos do pregador e do técnico, telas pela rede (TV, outro computador) e a letra para o OBS
      ficam em <b>Telas e saídas</b>.</p>
  </Card>
</div>

<style>
  .grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(440px, 1fr)); gap: 22px; align-items: start; }
  .pad { padding-top: 8px; }
  .small { font-size: 12px; line-height: 1.5; margin: 10px 0 4px; }
</style>
