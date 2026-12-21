<script lang="ts">
  // Músicas: como as letras viram slides.
  import { live } from "../../live.svelte";
  import { DEFAULT_GENERAL } from "../../settings";
  import Card from "./Card.svelte";
  import PageHead from "./PageHead.svelte";
  import Row from "./Row.svelte";
  import Seg from "./Seg.svelte";

  const g = $derived(live.general!);
  const t = $derived(g.text);
  const setText = (patch: Partial<typeof t>) => (g.text = { ...t, ...patch, preset: "max_lines" in patch ? "custom" : t.preset });
</script>

<PageHead title="Músicas" sub="Como as letras viram slides. Vale para as músicas que entrarem no culto daqui em diante." />

<div class="grid">
  <Card title="Slides" onrestore={() => { setText({ max_lines: 4 }); g.song_blank_end = false; }}>
    <Row label="Máximo de linhas por slide" hint="Estrofes maiores são divididas em partes iguais. Também em Texto e slides." changed={t.max_lines !== 4}>
      <Seg value={t.max_lines} onchange={(v) => setText({ max_lines: v })}
        options={[{ value: 2, label: "2" }, { value: 4, label: "4" }, { value: 6, label: "6" }, { value: 0, label: "Livre" }]} />
    </Row>
    <Row label="Slide vazio no fim da música" hint="Depois do último slide, o telão fica só com o fundo." changed={g.song_blank_end !== DEFAULT_GENERAL.song_blank_end}>
      <input type="checkbox" class="switch" bind:checked={g.song_blank_end} />
    </Row>
    <Row label="Mostrar nome e autor da música" hint="No primeiro e no último slide." changed={t.show_song_info}>
      <input type="checkbox" class="switch" checked={t.show_song_info} onchange={(e) => setText({ show_song_info: e.currentTarget.checked })} />
    </Row>
  </Card>
  <Card title="Como escrever as letras">
    <ul class="tips">
      <li>Escreva o nome da parte entre colchetes: <code>[Verso 1]</code>, <code>[Coro]</code>, <code>[Ponte]</code>.</li>
      <li>Uma linha em branco começa um novo slide.</li>
      <li>Ao mudar o máximo de linhas, as músicas que já estão no culto são divididas de novo.</li>
    </ul>
  </Card>
</div>

<style>
  .grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(420px, 1fr)); gap: 22px; align-items: start; }
  .tips { margin: 6px 0 4px; padding-left: 18px; line-height: 1.8; font-size: 13px; color: var(--mu); }
  code { background: var(--s3); color: var(--tx); padding: 1px 6px; border-radius: 5px; }
</style>
