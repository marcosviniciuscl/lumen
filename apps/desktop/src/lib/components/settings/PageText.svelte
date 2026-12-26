<script lang="ts">
  // Texto e slides (prancha 13a).
  import type { Slide, TextStyle } from "../../api";
  import { live } from "../../live.svelte";
  import { PRESET_FIELDS, TEXT_PRESETS, textPreset } from "../../settings";
  import Icon from "../Icon.svelte";
  import SlideView from "../SlideView.svelte";
  import BackgroundPicker from "./BackgroundPicker.svelte";
  import Card from "./Card.svelte";
  import PageHead from "./PageHead.svelte";
  import Row from "./Row.svelte";
  import Seg from "./Seg.svelte";
  import Select from "../Select.svelte";

  const g = $derived(live.general!);
  const t = $derived(g.text);
  // Base para marcar "alterado": o perfil escolhido (ou o padrão).
  const base = $derived(textPreset(t.preset === "custom" ? "standard" : t.preset));
  const changed = (k: keyof TextStyle) => t[k] !== base[k];

  /** Perfil que bate com os campos atuais (senão, personalizado). */
  function detect(s: TextStyle): TextStyle["preset"] {
    return TEXT_PRESETS.find((p) => PRESET_FIELDS.every((k) => textPreset(p.id)[k] === s[k]))?.id ?? "custom";
  }

  function set(patch: Partial<TextStyle>) {
    const next = { ...t, ...patch };
    g.text = { ...next, preset: detect(next) };
  }

  function pick(p: TextStyle["preset"]) {
    const pre = textPreset(p);
    g.text = { ...t, ...Object.fromEntries(PRESET_FIELDS.map((k) => [k, pre[k]])), preset: p };
  }

  const restore = (keys: (keyof TextStyle)[]) => set(Object.fromEntries(keys.map((k) => [k, base[k]])));

  // Fundo das músicas e textos (como o dos versículos): papel de parede, preto liso ou imagem.
  // "Imagem" escolhido e nenhuma ainda: o BackgroundPicker começa com o primeiro fundo pronto.
  let wantImage = $state(false);
  const bgChoice = $derived(!t.text_background_on ? "wallpaper" : t.text_background || wantImage ? "image" : "black");
  function pickBg(v: "wallpaper" | "black" | "image") {
    wantImage = v === "image";
    if (v === "wallpaper") set({ text_background_on: false });
    else if (v === "black") set({ text_background_on: true, text_background: null });
    else set({ text_background_on: true });
  }

  const FONTS = ["Inter", "Montserrat", "Roboto", "Open Sans", "Lato", "Poppins", "Noto Sans", "Ubuntu", "Arial", "Verdana", "Georgia"];

  let tab = $state<"song" | "verse" | "alert">("song");
  const SAMPLES: Record<typeof tab, Slide> = {
    song: { label: "Coro", text: "Te louvarei\nno vale ou no monte", footer: "TE LOUVAREI · MINISTÉRIO", footer_kind: "song_info" },
    verse: { label: "23:1", text: "O Senhor é o meu pastor;\nnada me faltará.", footer: "SALMOS 23:1 · ACF", footer_kind: "reference" },
    alert: { label: "Coro", text: "Te louvarei\nno vale ou no monte" },
  };
  const wallpaper = $derived(live.state?.wallpaper ?? { type: "gradient" as const, from: "#141B3A", to: "#3B1F52" });
</script>

<PageHead title="Texto e slides"
  sub="Como letras, versículos e avisos aparecem no telão. Os padrões já funcionam bem para a maioria das igrejas.">
  {#snippet actions()}<button onclick={() => (g.text = textPreset("standard"))}>Restaurar padrões</button>{/snippet}
</PageHead>

<div class="label">Perfil pronto</div>
<div id="cfg-perfil-pronto" class="chips">
  {#each TEXT_PRESETS as p}
    <button class={["chip", { on: t.preset === p.id }]} onclick={() => pick(p.id)}>{p.label}</button>
  {/each}
  {#if t.preset === "custom"}<span class="chip custom">Personalizado</span>{/if}
</div>

<div class="cols">
  <div class="col">
    <Card title="Fonte" onrestore={() => restore(["font", "size", "weight", "shadow"])}>
      <Row label="Família da fonte" hint="Inter é a recomendada para leitura a distância." changed={changed("font")}>
        <Select value={t.font} onchange={(v) => set({ font: v })} options={[...FONTS, ...(FONTS.includes(t.font) ? [] : [t.font])].map((f) => ({ value: f, label: f }))} />
      </Row>
      <Row label="Tamanho" hint="Automático ajusta para caber sem cortar palavras." changed={changed("size")}>
        <Seg value={t.size} onchange={(v) => set({ size: v })}
          options={[{ value: "auto", label: "Automático" }, { value: "small", label: "P" }, { value: "medium", label: "M" }, { value: "large", label: "G" }]} />
      </Row>
      <Row label="Peso" changed={changed("weight")}>
        <Seg value={t.weight} onchange={(v) => set({ weight: v })}
          options={[{ value: "normal", label: "Normal" }, { value: "semibold", label: "Seminegrito" }, { value: "bold", label: "Negrito" }]} />
      </Row>
      <Row label="Sombra no texto" changed={changed("shadow")}
        hint={live.perf.text_effects ? "Melhora a leitura sobre vídeos e fotos claras." : "Desligada pelo perfil de desempenho (Desempenho e rede)."}>
        <input type="checkbox" class="switch" checked={t.shadow} onchange={(e) => set({ shadow: e.currentTarget.checked })} />
      </Row>
    </Card>

    <Card title="Fundo das músicas e textos" onrestore={() => restore(["text_background_on", "text_background"])}>
      <Row label="Atrás da letra" hint="Fica atrás do texto enquanto uma música ou um texto está no ar. O papel de parede volta quando sai."
        changed={changed("text_background_on") || changed("text_background")}>
        <Seg value={bgChoice} onchange={pickBg}
          options={[{ value: "wallpaper", label: "Papel de parede" }, { value: "black", label: "Preto liso" }, { value: "image", label: "Imagem" }]} />
      </Row>
      {#if bgChoice === "image"}
        <BackgroundPicker value={t.text_background} onpick={(file) => set({ text_background_on: true, text_background: file })} />
      {/if}
    </Card>

    <Card title="Posição e quebra de linha" onrestore={() => restore(["align", "position", "max_lines", "contrast"])}>
      <Row label="Alinhamento" changed={changed("align")}>
        <Seg value={t.align} onchange={(v) => set({ align: v })}
          options={[{ value: "left", label: "Esquerda" }, { value: "center", label: "Centro" }, { value: "right", label: "Direita" }]} />
      </Row>
      <Row label="Posição vertical" changed={changed("position")}>
        <Seg value={t.position} onchange={(v) => set({ position: v })}
          options={[{ value: "top", label: "Topo" }, { value: "middle", label: "Meio" }, { value: "bottom", label: "Rodapé" }]} />
      </Row>
      <Row label="Máximo de linhas por slide" hint="Ao usar uma música, divide estrofes longas automaticamente." changed={changed("max_lines")}>
        <Seg value={t.max_lines} onchange={(v) => set({ max_lines: v })}
          options={[{ value: 2, label: "2" }, { value: 4, label: "4" }, { value: 6, label: "6" }, { value: 0, label: "Livre" }]} />
      </Row>
      <Row label="Faixa escura atrás do texto" hint="Alto contraste: o texto fica sobre uma faixa preta, legível sobre qualquer fundo."
        advanced changed={changed("contrast")}>
        <input type="checkbox" class="switch" checked={t.contrast} onchange={(e) => set({ contrast: e.currentTarget.checked })} />
      </Row>
    </Card>

    <Card title="Informações no slide" onrestore={() => restore(["show_reference", "show_song_info"])}>
      <Row label="Mostrar referência do versículo" hint="Ex.: SALMOS 23:1 · NVI" changed={changed("show_reference")}>
        <input type="checkbox" class="switch" checked={t.show_reference} onchange={(e) => set({ show_reference: e.currentTarget.checked })} />
      </Row>
      <Row label="Mostrar nome e autor da música" hint="No primeiro e no último slide" changed={changed("show_song_info")}>
        <input type="checkbox" class="switch" checked={t.show_song_info} onchange={(e) => set({ show_song_info: e.currentTarget.checked })} />
      </Row>
    </Card>
  </div>

  <div class="col">
    <section class="preview">
      <header>
        <span class="label">Prévia</span>
        <Seg value={tab} onchange={(v) => (tab = v)}
          options={[{ value: "song", label: "Letra" }, { value: "verse", label: "Versículo" }, { value: "alert", label: "Aviso" }]} />
      </header>
      <div class="screen">
        <SlideView slide={SAMPLES[tab]} {wallpaper} textStyle={t} effects={live.perf.text_effects}
          alert={tab === "alert" ? { text: "Culto de oração na quarta, às 19h30" } : null} />
      </div>
      <p class="muted cap">A prévia muda na hora, sem precisar salvar.</p>
    </section>

    <section class="peritem">
      <h3><Icon name="star" size={18} /> Configurações por item</h3>
      <p class="muted">Aqui ficam os padrões gerais, usados em todas as músicas, versículos e avisos — no telão, nas telas
        pela rede e na letra do OBS.</p>
      <p class="legend"><span class="bar"></span> = alterado do padrão</p>
    </section>
  </div>
</div>

<style>
  .label { margin-bottom: 10px; }
  .chips { display: flex; flex-wrap: wrap; gap: 10px; margin-bottom: 24px; }
  .chip { height: 36px; padding: 0 20px; border-radius: 999px; background: var(--s1); color: var(--tx); font-weight: 500; font-size: 13px;
    border: 2px solid transparent; }
  .chip.on { border-color: var(--pr); background: color-mix(in srgb, var(--pr) 18%, var(--s1)); font-weight: 700; color: #fff; }
  :global([data-theme="light"]) .chip.on { color: var(--tx); }
  .chip.custom { display: inline-flex; align-items: center; border: 2px dashed var(--bd); color: var(--mu); }
  .cols { display: grid; grid-template-columns: minmax(0, 1.12fr) minmax(0, 1fr); gap: 24px; align-items: start; }
  .col { display: flex; flex-direction: column; gap: 22px; min-width: 0; }
  .preview, .peritem { background: var(--s1); border-radius: 16px; padding: 22px 24px; }
  .preview header { display: flex; align-items: center; justify-content: space-between; margin-bottom: 16px; }
  .screen { border-radius: 10px; overflow: hidden; }
  .cap { font-size: 12px; margin: 16px 0 0; }
  .peritem h3 { margin: 0 0 14px; font-size: 16px; display: flex; align-items: center; gap: 10px; }
  .peritem h3 :global(svg) { color: var(--warn); }
  .peritem p { margin: 0; font-size: 13px; line-height: 1.6; }
  .legend { display: flex; align-items: center; gap: 8px; margin-top: 28px !important; font-size: 12px !important; color: var(--mu); }
  .bar { width: 3px; height: 16px; border-radius: 2px; background: var(--warn); }
  @media (max-width: 1250px) { .cols { grid-template-columns: minmax(0, 1fr); } }
</style>
