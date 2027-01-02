<script lang="ts">
  // Vídeos e imagens: papel de parede, como os vídeos tocam e por onde sai o som.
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
  import Select from "../Select.svelte";
  import { sound } from "../../sound.svelte";
  import { tweakPerf } from "./perf";
  import { DEFAULT_GENERAL } from "../../settings";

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
    // Lista de novo: o HDMI do telão ou a placa de som podem ter sido ligados agora.
    sound.init();
    void sound.refresh();
  });

  // Aparelho que sumiu (placa desligada) continua na lista, para não trocar sozinho.
  const deviceOptions = $derived([
    { value: "", label: "Padrão do sistema" },
    ...sound.devices.map((d) => ({ value: d.name, label: d.description || d.name })),
    ...(g.audio_device && !sound.devices.some((d) => d.name === g.audio_device)
      ? [{ value: g.audio_device, label: `${g.audio_device} (desligado)` }]
      : []),
  ]);
  const techOptions = $derived([
    { value: "", label: "Nenhuma (sem som)" },
    ...sound.devices.filter((d) => d.name !== g.audio_device).map((d) => ({ value: d.name, label: d.description || d.name })),
    ...(g.tech_device && !sound.devices.some((d) => d.name === g.tech_device && d.name !== g.audio_device)
      ? [{ value: g.tech_device, label: g.tech_device === g.audio_device ? "A mesma da igreja (sem som)" : `${g.tech_device} (desligado)` }]
      : []),
  ]);
  let testing = $state(false);
  async function testSound() {
    testing = true;
    try {
      await api.soundTest();
      await new Promise((r) => setTimeout(r, 1200));
    } catch (e) {
      live.showError(String(e));
    } finally {
      testing = false;
    }
  }
</script>

<PageHead title="Vídeos e imagens" sub="O fundo do telão, como os vídeos tocam e por onde sai o som." />

<div class="grid">
  <Card title="Papel de parede">
    <div id="cfg-papel-de-parede" class="pad"><WallpaperPicker bind:value={wallpaper} /></div>
  </Card>

  <Card title="Vídeos" onrestore={() => { g.video_end_hold = false; g.auto_convert = false; tweakPerf({ video_backgrounds: base.video_backgrounds, hw_decode: base.hw_decode }); }}>
    <Row label="Ao terminar o vídeo" hint="Vídeos que não repetem. “Sumir” mostra o que está embaixo (o fundo ou a letra)."
      changed={g.video_end_hold}>
      <Seg value={g.video_end_hold ? "hold" : "hide"} onchange={(v) => (g.video_end_hold = v === "hold")}
        options={[{ value: "hide", label: "Sumir" }, { value: "hold", label: "Ficar no último quadro" }]} />
    </Row>
    <Row label="Vídeo como fundo" hint="Fundos animados nas músicas. Desligado, aparece a imagem parada."
      changed={live.perf.video_backgrounds !== base.video_backgrounds}>
      <input type="checkbox" class="switch" checked={live.perf.video_backgrounds} onchange={(e) => tweakPerf({ video_backgrounds: e.currentTarget.checked })} />
    </Row>
    <Row label="Converter vídeos ao importar" changed={g.auto_convert}
      hint="Vídeos em AV1 e outros formatos pesados viram H.264 sozinhos, com o telão sem vídeo. Desligado, a Mídia mostra o botão Converter.">
      <input type="checkbox" class="switch" bind:checked={g.auto_convert} />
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

  <Card title="Do celular" onrestore={() => (g.keep_phone_media = true)}>
    <Row label="Guardar o que o celular projetar" changed={!g.keep_phone_media}
      hint="Vídeo, música e foto vão ao ar na hora e o computador guarda uma cópia na Mídia; da próxima vez abre daqui. Desligado, nada fica no computador.">
      <input type="checkbox" class="switch" bind:checked={g.keep_phone_media} />
    </Row>
  </Card>

  <Card title="Som" onrestore={() => { g.audio_device = null; g.tech_device = null; g.sound_fade_ms = DEFAULT_GENERAL.sound_fade_ms; g.quiz_sound = DEFAULT_GENERAL.quiz_sound; g.quiz_volume = DEFAULT_GENERAL.quiz_volume; }}>
    <Row label="Saída de som" changed={!!g.audio_device} stack
      hint={sound.available
        ? "Por onde saem a música e o som dos vídeos: o alto-falante do computador, o HDMI do telão ou a placa da mesa de som. O som sai mesmo com o telão fechado. Mais saídas e o mixer ficam na tela Som."
        : inTauri
          ? "Falta a libmpv (vem junto do programa instalado): o som sai pelo padrão do sistema."
          : "Só no programa instalado. Aqui o som sai pelo navegador."}>
      <div class="snd">
        <Select value={g.audio_device ?? ""} disabled={!sound.available} options={deviceOptions}
          onchange={(v) => (g.audio_device = v || null)} />
        <button disabled={!sound.available || testing} onclick={testSound}><Icon name="volume" size={15} /> {testing ? "Tocando…" : "Testar o som"}</button>
      </div>
    </Row>
    <Row label="Saída do técnico" changed={!!g.tech_device} stack
      hint="Por onde você ouve o Visualizar da Mídia, como um fone em outra placa de som. Nunca sai pela igreja: sem uma saída separada, a prévia fica sem som.">
      <div class="snd">
        <Select value={g.tech_device ?? ""} disabled={!sound.available} options={techOptions} onchange={(v) => (g.tech_device = v || null)} />
      </div>
    </Row>
    <Row label="Começo suave" changed={g.sound_fade_ms !== DEFAULT_GENERAL.sound_fade_ms}
      hint="O som do vídeo e da música sobe aos poucos ao começar, para não estourar na caixa.">
      <Seg value={String(g.sound_fade_ms)} onchange={(v) => (g.sound_fade_ms = Number(v))}
        options={[{ value: "0", label: "Desligado" }, { value: "1500", label: "1,5 s" }, { value: "3000", label: "3 s" }, { value: "5000", label: "5 s" }]} />
    </Row>
    <Row label="Sons do quiz" changed={g.quiz_sound !== DEFAULT_GENERAL.quiz_sound || g.quiz_volume !== DEFAULT_GENERAL.quiz_volume}
      hint="Tique-taque nas contagens, passagem para a próxima pergunta, plim na resposta e fanfarra no ranking. Saem pelo mesmo aparelho da música.">
      <div class="qsnd">
        <input type="range" min="0" max="100" step="5" bind:value={g.quiz_volume} disabled={!g.quiz_sound} aria-label="Volume dos sons do quiz" />
        <input type="checkbox" class="switch" bind:checked={g.quiz_sound} />
      </div>
    </Row>
  </Card>
</div>

<style>
  .grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(440px, 1fr)); gap: 22px; align-items: start; }
  .pad { padding-top: 6px; }
  .pad :global(.wp) { background: transparent; padding: 0; }
  .snd { display: flex; gap: 8px; align-items: center; width: 100%; }
  .snd :global(.ui-select) { flex: 1; min-width: 0; }
  .snd button { flex-shrink: 0; }
  .qsnd { display: flex; gap: 12px; align-items: center; }
  .qsnd input[type="range"] { width: 140px; }
</style>
