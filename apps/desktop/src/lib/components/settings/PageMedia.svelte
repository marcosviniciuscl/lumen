<script lang="ts">
  // Vídeos e imagens: papel de parede e como os vídeos tocam.
  import { onMount } from "svelte";
  import { api, inTauri, type Background } from "../../api";
  import { live } from "../../live.svelte";
  import { forProfile } from "../../perf";
  import Icon from "../Icon.svelte";
  import WallpaperPicker from "../setup/WallpaperPicker.svelte";
  import Card from "./Card.svelte";
  import PageHead from "./PageHead.svelte";
  import Row from "./Row.svelte";
  import Seg from "./Seg.svelte";
  import { tweakPerf } from "./perf";

  const g = $derived(live.general!);
  const base = $derived(forProfile(live.perf.profile === "custom" ? "balanced" : live.perf.profile));

  // O papel de parede é do telão (vai ao ar na hora).
  let wallpaper = $state<Background>(live.state?.wallpaper ?? { type: "color", color: "#000000" });
  let first = true;
  $effect(() => {
    const w = $state.snapshot(wallpaper);
    if (first) return void (first = false);
    if (JSON.stringify(w) !== JSON.stringify(live.state?.wallpaper)) void live.send({ type: "set_wallpaper", wallpaper: w });
  });

  let folder = $state("");
  onMount(() => {
    api.mediaFolder().then((f) => (folder = f)).catch(() => {});
  });
</script>

<PageHead title="Vídeos e imagens" sub="O fundo do telão e como os vídeos tocam." />

<div class="grid">
  <Card title="Papel de parede">
    <div id="cfg-papel-de-parede" class="pad"><WallpaperPicker bind:value={wallpaper} /></div>
  </Card>

  <Card title="Vídeos" onrestore={() => { g.video_end_hold = false; tweakPerf({ video_backgrounds: base.video_backgrounds, hw_decode: base.hw_decode }); }}>
    <Row label="Ao terminar o vídeo" hint="Vídeos que não repetem. “Sumir” mostra o que está embaixo (o fundo ou a letra)."
      changed={g.video_end_hold}>
      <Seg value={g.video_end_hold ? "hold" : "hide"} onchange={(v) => (g.video_end_hold = v === "hold")}
        options={[{ value: "hide", label: "Sumir" }, { value: "hold", label: "Ficar no último quadro" }]} />
    </Row>
    <Row label="Vídeo como fundo" hint="Fundos animados nas músicas. Desligado, aparece a imagem parada."
      changed={live.perf.video_backgrounds !== base.video_backgrounds}>
      <input type="checkbox" class="switch" checked={live.perf.video_backgrounds} onchange={(e) => tweakPerf({ video_backgrounds: e.currentTarget.checked })} />
    </Row>
    <Row label="Decodificação de vídeo por hardware" hint="Usa a placa de vídeo. Desligue se os vídeos travarem ou ficarem verdes."
      changed={live.perf.hw_decode !== base.hw_decode}>
      <input type="checkbox" class="switch" checked={live.perf.hw_decode} onchange={(e) => tweakPerf({ hw_decode: e.currentTarget.checked })} />
    </Row>
    {#if inTauri}
      <Row label="Pasta da mídia" hint={folder || "Onde ficam as fotos, vídeos e músicas importados."} advanced>
        <button onclick={() => api.openMediaFolder().catch((e) => live.showError(String(e)))}><Icon name="folder" size={15} /> Abrir</button>
      </Row>
    {/if}
  </Card>
</div>

<style>
  .grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(440px, 1fr)); gap: 22px; align-items: start; }
  .pad { padding-top: 6px; }
  .pad :global(.wp) { background: transparent; padding: 0; }
</style>
