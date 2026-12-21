<script lang="ts">
  // Aparência: tema e efeitos da tela do operador (o telão não muda).
  import type { Theme } from "../../api";
  import { live } from "../../live.svelte";
  import { forProfile, type PerfSettings } from "../../perf";
  import Card from "./Card.svelte";
  import PageHead from "./PageHead.svelte";
  import Row from "./Row.svelte";
  import { tweakPerf } from "./perf";

  const g = $derived(live.general!);
  const base = $derived(forProfile(live.perf.profile === "custom" ? "balanced" : live.perf.profile));
  const pc = (k: keyof PerfSettings) => live.perf[k] !== base[k];

  const themes: { id: Theme; label: string; hint: string }[] = [
    { id: "dark", label: "Escuro", hint: "Melhor em ambiente escuro" },
    { id: "light", label: "Claro", hint: "Melhor em ambiente bem iluminado" },
    { id: "system", label: "Automático", hint: "Segue o tema do computador" },
  ];
</script>

<PageHead title="Aparência" sub="Como fica a tela do operador. O telão continua igual." />

<div class="grid">
  <Card title="Tema" onrestore={() => (g.theme = "dark")}>
    <div id="cfg-tema" class="themes">
      {#each themes as t}
        <button class={["theme", { on: g.theme === t.id }]} onclick={() => (g.theme = t.id)}>
          <span class={["sample", t.id]}><span class="bar"></span><span class="side"></span><span class="main"></span></span>
          <strong>{t.label}</strong>
          <small>{t.hint}</small>
        </button>
      {/each}
    </div>
  </Card>

  <Card title="Efeitos" onrestore={() => tweakPerf({ ui_animations: base.ui_animations, live_thumbnails: base.live_thumbnails })}>
    <Row label="Animações da interface" hint="Efeitos ao abrir menus e trocar de tela." changed={pc("ui_animations")}>
      <input type="checkbox" class="switch" checked={live.perf.ui_animations} onchange={(e) => tweakPerf({ ui_animations: e.currentTarget.checked })} />
    </Row>
    <Row label="Miniaturas iguais ao telão" hint="Desligado: as miniaturas mostram só o texto (mais leve)." changed={pc("live_thumbnails")}>
      <input type="checkbox" class="switch" checked={live.perf.live_thumbnails} onchange={(e) => tweakPerf({ live_thumbnails: e.currentTarget.checked })} />
    </Row>
  </Card>
</div>

<style>
  .grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(420px, 1fr)); gap: 22px; align-items: start; }
  .themes { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 12px; padding: 8px 0; }
  .theme { height: auto; flex-direction: column; align-items: flex-start; gap: 4px; padding: 10px 10px 12px; background: var(--s2);
    border: 2px solid transparent; border-radius: 14px; text-align: left; font-weight: 400; white-space: normal; }
  .theme.on { border-color: var(--pr); }
  .theme strong { font-size: 14px; margin-top: 6px; }
  .theme small { color: var(--mu); font-size: 11px; line-height: 1.35; }
  .sample { width: 100%; aspect-ratio: 16 / 9; border-radius: 8px; overflow: hidden; position: relative; display: grid;
    grid-template-columns: 22% 1fr; grid-template-rows: 16% 1fr; box-shadow: inset 0 0 0 1px rgba(127, 127, 127, 0.25); }
  .sample .bar { grid-column: 1 / 3; }
  .sample.dark { background: #0b0d12; }
  .sample.dark .bar, .sample.dark .side { background: #12151c; }
  .sample.dark .main { background: #1a1e27; margin: 8%; border-radius: 4px; }
  .sample.light { background: #eef0f5; }
  .sample.light .bar, .sample.light .side { background: #ffffff; }
  .sample.light .main { background: #e6e8ef; margin: 8%; border-radius: 4px; }
  .sample.system { background: linear-gradient(135deg, #0b0d12 50%, #eef0f5 50%); }
  .sample.system .bar, .sample.system .side { background: rgba(127, 127, 127, 0.25); }
  .sample.system .main { margin: 8%; border-radius: 4px; background: rgba(127, 127, 127, 0.3); }
  .sample .main::after { content: ""; position: absolute; right: 10%; bottom: 14%; width: 22%; height: 10%; border-radius: 3px; background: #7c5cff; }
</style>
