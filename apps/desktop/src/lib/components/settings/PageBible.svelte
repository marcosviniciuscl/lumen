<script lang="ts">
  // Bíblia: versões instaladas e como os versículos aparecem no telão.
  import type { Slide } from "../../api";
  import { live } from "../../live.svelte";
  import SlideView from "../SlideView.svelte";
  import StepBible from "../setup/StepBible.svelte";
  import BackgroundPicker from "./BackgroundPicker.svelte";
  import Card from "./Card.svelte";
  import PageHead from "./PageHead.svelte";
  import Row from "./Row.svelte";
  import Seg from "./Seg.svelte";

  const t = $derived(live.general!.text);
  function setText(patch: Partial<typeof t>) {
    live.general!.text = { ...t, ...patch };
  }

  // Fundo atrás dos versículos: só imagem (vídeo tira a atenção de quem lê).
  // "Imagem" escolhido e nenhuma ainda: o BackgroundPicker começa com o primeiro fundo pronto.
  let wantImage = $state(false);
  const choice = $derived(t.bible_background || wantImage ? "image" : "none");
  function pick(v: "none" | "image") {
    wantImage = v === "image";
    if (v === "none") setText({ bible_background: null });
  }

  const SAMPLE: Slide = {
    label: "3:16",
    text: "Porque Deus amou o mundo de tal maneira que deu o seu Filho unigênito.",
    footer: "JOÃO 3:16",
    footer_kind: "reference",
  };
  const wallpaper = $derived(live.state?.wallpaper ?? { type: "gradient" as const, from: "#141B3A", to: "#3B1F52" });
</script>

<PageHead title="Bíblia" sub="Versões instaladas e como os versículos aparecem no telão." />

<div class="grid">
  <Card title="Versões da Bíblia">
    <div id="cfg-versoes-da-biblia" class="body"><StepBible /></div>
  </Card>
  <Card title="No telão">
    <Row label="Mostrar referência do versículo" hint="Ex.: SALMOS 23:1 · NVI, embaixo do texto." changed={!t.show_reference}>
      <input type="checkbox" class="switch" checked={t.show_reference} onchange={(e) => setText({ show_reference: e.currentTarget.checked })} />
    </Row>
    <Row label="Máximo de linhas do versículo" changed={!!t.bible_max_lines}
      hint="Para a letra ficar grande: o versículo comprido é dividido em até 3 partes, e o Próximo passa as partes. A referência mostra (1/3).">
      <Seg value={t.bible_max_lines ?? 0} onchange={(v) => setText({ bible_max_lines: v })}
        options={[{ value: 0, label: "Inteiro" }, { value: 2, label: "2" }, { value: 3, label: "3" }, { value: 4, label: "4" }, { value: 5, label: "5" }]} />
    </Row>
    <Row label="Fundo dos versículos" hint="Fica atrás do texto enquanto um versículo está no ar. Só imagem: vídeo tira a atenção de quem lê."
      changed={!!t.bible_background}>
      <Seg value={choice} onchange={pick} options={[{ value: "none", label: "Sem fundo" }, { value: "image", label: "Imagem" }]} />
    </Row>
    {#if choice === "image"}
      <BackgroundPicker value={t.bible_background} onpick={(file) => setText({ bible_background: file })} />
    {/if}
    <div class="bprev"><SlideView slide={SAMPLE} {wallpaper} effects={live.perf.text_effects} /></div>
    <p class="muted small">
      Sem fundo: texto sobre preto liso. O papel de parede volta quando o versículo sai do telão. Fonte, tamanho e posição
      ficam em <b>Texto e slides</b> e valem para letras e versículos.
    </p>
  </Card>
</div>

<style>
  .grid { display: grid; grid-template-columns: minmax(0, 1.4fr) minmax(320px, 1fr); gap: 22px; align-items: start; }
  .body { padding-top: 6px; }
  .small { font-size: 12px; line-height: 1.5; margin: 8px 0 4px; }
  .bprev { border-radius: 10px; overflow: hidden; margin-top: 6px; }
  @media (max-width: 1250px) { .grid { grid-template-columns: minmax(0, 1fr); } }
</style>
