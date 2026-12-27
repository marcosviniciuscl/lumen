<script lang="ts">
  // Escolha de uma imagem de fundo (Bíblia, músicas, textos e cenas): fundos prontos, imagens da Mídia e importar.
  // Só imagem: vídeo atrás do texto tira a atenção de quem lê.
  import { onMount } from "svelte";
  import { api, onMedia, type MediaItem } from "../../api";
  import { live } from "../../live.svelte";
  import { mediaUrl, pickAndImport } from "../../media";
  import { BUILTIN_BACKGROUNDS, builtinOf } from "../../backgrounds";
  import Icon from "../Icon.svelte";

  /** `auto`: sem imagem escolhida, começa com o primeiro fundo pronto. `hint`: dica quando não há imagens. */
  let { value, onpick, auto = true, hint = " Escura atrás do texto lê melhor." }: {
    value: string | null; onpick: (file: string) => void; auto?: boolean; hint?: string;
  } = $props();

  let images = $state<MediaItem[]>([]);
  const loadImages = () => api.listMedia("images", "").then((l) => (images = l)).catch(() => {});
  onMount(() => {
    loadImages();
    onMedia(loadImages);
    // Abriu sem imagem escolhida: começa com o primeiro fundo pronto.
    if (auto && !value) void useBuiltin(BUILTIN_BACKGROUNDS[0].id);
  });
  // Fundos prontos que já entraram na Mídia não aparecem de novo em "Suas imagens".
  const own = $derived(images.filter((m) => !builtinOf(m.file)));
  const chosenBuiltin = $derived(builtinOf(value)?.id);

  // O fundo pronto entra na Mídia (uma vez) e fica escolhido.
  let busy = $state<string | null>(null);
  async function useBuiltin(id: string) {
    busy = id;
    try {
      const m = await api.builtinBackground(id);
      onpick(m.file);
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
      if (first) onpick(first.file);
      await loadImages();
    } catch (e) {
      live.showError(String(e));
    }
  }
</script>

<p class="bbg-h">Prontos</p>
<div class="bbg">
  {#each BUILTIN_BACKGROUNDS as b (b.id)}
    <button class={["bbg-item", { on: chosenBuiltin === b.id, wait: busy === b.id }]} title={b.name} aria-label={`Fundo pronto: ${b.name}`}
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
    <button class={["bbg-item", { on: value === m.file }]} title={m.name} aria-label={`Imagem: ${m.name}`} onclick={() => onpick(m.file)}>
      <img src={mediaUrl(m.thumb ?? m.file)} alt="" loading="lazy" />
      {#if value === m.file}<span class="bbg-ok"><Icon name="check" size={12} /></span>{/if}
    </button>
  {/each}
  <button class="bbg-item bbg-add" title="Importar uma imagem" onclick={importImage}>
    <Icon name="upload" size={16} /><span>Importar</span>
  </button>
</div>
{#if !own.length}<p class="muted small">Importe uma foto aqui ou em Mídia › Imagens.{hint}</p>{/if}

<style>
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
</style>
