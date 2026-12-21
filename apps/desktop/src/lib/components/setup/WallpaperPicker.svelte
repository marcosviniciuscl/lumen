<script lang="ts">
  // Papel de parede: o que o telão mostra quando nada está no ar. Fica embaixo
  // de tudo (letras, imagens, vídeos); quando eles saem, ele aparece.
  import { onMount } from "svelte";
  import { api, onMedia, type Background, type MediaItem } from "../../api";
  import { mediaUrl, pickAndImport } from "../../media";
  import { live } from "../../live.svelte";
  import Icon from "../Icon.svelte";
  import BgLayer from "../BgLayer.svelte";

  let { value = $bindable() }: { value: Background } = $props();

  const presets: Background[] = [
    { type: "gradient", from: "#141B3A", to: "#3B1F52" },
    { type: "gradient", from: "#0F2027", to: "#2C5364" },
    { type: "gradient", from: "#232526", to: "#414345" },
    { type: "color", color: "#000000" },
  ];

  let library = $state<MediaItem[]>([]);
  const load = () => api.listMedia("all", "").then((l) => (library = l)).catch(() => {});
  onMount(() => {
    load();
    onMedia(load);
  });

  function fromMedia(m: MediaItem): Background {
    return m.kind === "video" ? { type: "video", file: m.file, thumb: m.thumb } : { type: "image", file: m.file };
  }
  const same = (a: Background, b: Background) =>
    (a.type === "image" || a.type === "video") && (b.type === "image" || b.type === "video")
      ? a.file === b.file
      : JSON.stringify(a) === JSON.stringify(b);

  async function importNew() {
    try {
      const res = await pickAndImport("any", true);
      if (res?.added[0]) value = fromMedia(res.added[0]);
    } catch (e) {
      live.showError(String(e));
    }
  }
</script>

<div class="wp">
  <div class="head">
    <div class="txt">
      <strong>Papel de parede</strong>
      <span>Fica embaixo de tudo. Aparece quando nada está no ar, ou quando um vídeo ou imagem sai.</span>
    </div>
    <div class="current"><BgLayer background={value} /></div>
  </div>

  <div class="grid">
    {#each presets as p}
      <button class={["tile", { on: same(p, value) }]} onclick={() => (value = p)} aria-label="Cor">
        <BgLayer background={p} />
      </button>
    {/each}
    {#each library as m (m.id)}
      <button class={["tile", { on: same(fromMedia(m), value) }]} title={m.name} onclick={() => (value = fromMedia(m))}>
        {#if m.thumb || m.kind === "image"}<img src={mediaUrl(m.thumb ?? m.file)} alt="" loading="lazy" />{/if}
        {#if m.kind === "video"}<span class="vid"><Icon name="video" size={10} /></span>{/if}
      </button>
    {/each}
    <button class="tile add" onclick={importNew} title="Importar imagem ou vídeo">
      <Icon name="upload" size={16} /><span>Importar</span>
    </button>
  </div>
  {#if value.type === "video" && !live.perf.video_backgrounds}
    <p class="note">Modo leve: vídeo de papel de parede aparece parado (só a imagem).</p>
  {/if}
</div>

<style>
  .wp { display: flex; flex-direction: column; gap: 12px; padding: 14px; border-radius: 12px; background: var(--s2); }
  .head { display: flex; gap: 14px; align-items: center; }
  .txt { flex: 1; display: flex; flex-direction: column; gap: 2px; }
  .txt span { color: var(--mu); font-size: 12px; line-height: 1.4; }
  .current { position: relative; width: 128px; aspect-ratio: 16 / 9; border-radius: 8px; overflow: hidden; flex: none;
    box-shadow: inset 0 0 0 1px var(--bd); }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(92px, 1fr)); gap: 8px; }
  .tile { position: relative; height: auto; aspect-ratio: 16 / 9; padding: 0; overflow: hidden; border-radius: 8px;
    background: #000; box-shadow: inset 0 0 0 1px var(--bd); }
  .tile img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .tile.on { box-shadow: 0 0 0 2px var(--pr); }
  .add { flex-direction: column; gap: 2px; background: var(--s3); color: var(--mu); font-size: 11px; }
  .vid { position: absolute; right: 3px; bottom: 3px; display: grid; place-items: center; width: 16px; height: 16px;
    border-radius: 4px; background: rgba(0, 0, 0, 0.6); color: #fff; }
  .note { margin: 0; font-size: 12px; color: var(--warn); }
</style>
