<script lang="ts">
  // Bíblia: versões instaladas e como os versículos aparecem no telão.
  import { onMount } from "svelte";
  import { api, onMedia, type MediaItem, type Slide } from "../../api";
  import { live } from "../../live.svelte";
  import { mediaUrl, pickAndImport } from "../../media";
  import { BUILTIN_BACKGROUNDS, builtinOf } from "../../backgrounds";
  import Icon from "../Icon.svelte";
  import SlideView from "../SlideView.svelte";
  import StepBible from "../setup/StepBible.svelte";
  import Card from "./Card.svelte";
  import PageHead from "./PageHead.svelte";
  import Row from "./Row.svelte";
  import Seg from "./Seg.svelte";

  const t = $derived(live.general!.text);
  function setText(patch: Partial<typeof t>) {
    live.general!.text = { ...t, ...patch };
  }

  // Fundo atrás dos versículos: só imagem (vídeo tira a atenção de quem lê).
  let images = $state<MediaItem[]>([]);
  const loadImages = () => api.listMedia("images", "").then((l) => (images = l)).catch(() => {});
  onMount(() => {
    loadImages();
    onMedia(loadImages);
  });
  // Fundos prontos que já entraram na Mídia não aparecem de novo em "Suas imagens".
  const own = $derived(images.filter((m) => !builtinOf(m.file)));
  const chosenBuiltin = $derived(builtinOf(t.bible_background)?.id);
  // "Imagem" escolhido e nenhuma ainda: começa com o primeiro fundo pronto.
  let wantImage = $state(false);
  const choice = $derived(t.bible_background || wantImage ? "image" : "none");
  function pick(v: "none" | "image") {
    wantImage = v === "image";
    if (v === "none") setText({ bible_background: null });
    else if (!t.bible_background) void useBuiltin(BUILTIN_BACKGROUNDS[0].id);
  }
  // O fundo pronto entra na Mídia (uma vez) e fica escolhido.
  let busy = $state<string | null>(null);
  async function useBuiltin(id: string) {
    busy = id;
    try {
      const m = await api.builtinBackground(id);
      setText({ bible_background: m.file });
      await loadImages();
    } catch (e) {
      live.showError(String(e));
    } finally {
      busy = null;
    }
  }
  async function importImage() {
    try {
      const r = await pickAndImport("image", false);
      const first = r?.added[0];
      if (first) setText({ bible_background: first.file });
      await loadImages();
    } catch (e) {
      live.showError(String(e));
    }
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
    <Row label="Fundo dos versículos" hint="Fica atrás do texto enquanto um versículo está no ar. Só imagem: vídeo tira a atenção de quem lê."
      changed={!!t.bible_background}>
      <Seg value={choice} onchange={pick} options={[{ value: "none", label: "Sem fundo" }, { value: "image", label: "Imagem" }]} />
    </Row>
    {#if choice === "image"}
      <p class="bbg-h">Prontos</p>
      <div class="bbg">
        {#each BUILTIN_BACKGROUNDS as b (b.id)}
          <button class={["bbg-item", { on: chosenBuiltin === b.id, wait: busy === b.id }]} title={b.name}
            disabled={!!busy} onclick={() => useBuiltin(b.id)}>
            <img src={b.thumb} alt="" loading="lazy" />
            <span class="bbg-name">{b.name}</span>
            {#if chosenBuiltin === b.id}<span class="bbg-ok"><Icon name="check" size={12} /></span>{/if}
          </button>
        {/each}
      </div>
      <p class="bbg-h">Suas imagens</p>
      <div class="bbg">
        {#each own as m (m.id)}
          <button class={["bbg-item", { on: t.bible_background === m.file }]} title={m.name} onclick={() => setText({ bible_background: m.file })}>
            <img src={mediaUrl(m.thumb ?? m.file)} alt="" loading="lazy" />
            {#if t.bible_background === m.file}<span class="bbg-ok"><Icon name="check" size={12} /></span>{/if}
          </button>
        {/each}
        <button class="bbg-item bbg-add" title="Importar uma imagem" onclick={importImage}>
          <Icon name="upload" size={16} /><span>Importar</span>
        </button>
      </div>
      {#if !own.length}<p class="muted small">Importe uma foto aqui ou em Mídia › Imagens. Escura atrás do texto lê melhor.</p>{/if}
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
  .bbg { display: grid; grid-template-columns: repeat(auto-fill, minmax(92px, 1fr)); gap: 8px; margin: 4px 0 10px; }
  /* height: auto: o botão padrão tem 36px e a miniatura ficava minúscula. */
  .bbg-item { position: relative; width: 100%; height: auto; aspect-ratio: 16 / 9; padding: 0; overflow: hidden; border-radius: 8px; background: #000;
    border: 0; box-shadow: inset 0 0 0 1px var(--bd); }
  .bbg-item img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .bbg-item.on { box-shadow: 0 0 0 2px var(--pr); }
  .bbg-ok { position: absolute; top: 4px; right: 4px; width: 18px; height: 18px; border-radius: 50%; background: var(--pr); color: #fff;
    display: grid; place-items: center; }
  .bbg-h { font-size: 11px; font-weight: 700; letter-spacing: .06em; text-transform: uppercase; color: var(--mu); margin: 8px 0 0; }
  .bbg-name { position: absolute; left: 0; right: 0; bottom: 0; padding: 10px 6px 4px; font-size: 10.5px; font-weight: 600; color: #fff;
    text-align: left; background: linear-gradient(transparent, rgba(0, 0, 0, .7)); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .bbg-item.wait { opacity: .6; }
  .bbg-add { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 2px; background: var(--s2);
    color: var(--mu); font-size: 11px; }
  .bprev { border-radius: 10px; overflow: hidden; margin-top: 6px; }
  @media (max-width: 1250px) { .grid { grid-template-columns: minmax(0, 1fr); } }
</style>
