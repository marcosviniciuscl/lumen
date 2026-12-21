<script lang="ts">
  // Examina o computador, recomenda um perfil e permite ajustar cada recurso.
  import { onMount } from "svelte";
  import { api } from "../../api";
  import { forProfile, PROFILE_INFO, webglRenderer, type PerfSettings, type Profile, type Recommendation } from "../../perf";
  import Icon from "../Icon.svelte";

  let { perf = $bindable(), autoApply = false }: { perf: PerfSettings; autoApply?: boolean } = $props();

  let rec = $state<Recommendation | null>(null);
  let scanning = $state(false);
  let failed = $state(false);

  async function scan(apply: boolean) {
    scanning = true;
    failed = false;
    try {
      rec = await api.detectHardware(webglRenderer());
      if (apply) perf = forProfile(rec.profile);
    } catch {
      failed = true;
    } finally {
      scanning = false;
    }
  }

  // No assistente, aplica a recomendação logo de cara.
  onMount(() => scan(autoApply));

  const gb = (mb: number) => (mb ? `${(mb / 1024).toFixed(1).replace(".", ",")} GB` : "não informado");
  const gpuLabel = { none: "Sem placa de vídeo", integrated: "Vídeo integrado", dedicated: "Placa dedicada", unknown: "Não identificada" };

  const cards: Exclude<Profile, "custom">[] = ["light", "balanced", "full"];

  function pick(p: Profile) {
    perf = forProfile(p);
  }

  // Qualquer ajuste manual vira perfil personalizado.
  function tweak<K extends keyof PerfSettings>(key: K, value: PerfSettings[K]) {
    perf = { ...perf, [key]: value, profile: "custom" };
  }

  const toggles: { key: keyof PerfSettings; label: string; hint: string; later?: boolean }[] = [
    { key: "transitions", label: "Transição suave entre slides", hint: "Desligado: troca em corte seco" },
    { key: "text_effects", label: "Sombra no texto do telão", hint: "Deixa a letra mais legível sobre fundos claros" },
    { key: "live_thumbnails", label: "Miniaturas iguais ao telão", hint: "Desligado: miniaturas só com o texto" },
    { key: "ui_animations", label: "Animações da interface", hint: "Efeitos ao abrir menus e janelas" },
    { key: "video_backgrounds", label: "Vídeo como fundo", hint: "Fundos animados nas músicas", later: true },
    { key: "hw_decode", label: "Usar a placa de vídeo nos vídeos", hint: "Desligue se os vídeos travarem ou ficarem verdes", later: true },
    { key: "native_render", label: "Telão HDMI nativo", hint: "Desenha direto na placa de vídeo, mais leve. Desligue se a tela ficar preta" },
  ];
</script>

<div class="step">
  <section class="machine">
    <div class="mhead">
      <strong>Este computador</strong>
      <button class="ghost" onclick={() => scan(false)} disabled={scanning}>
        <Icon name="search" size={14} /> {scanning ? "Examinando…" : "Examinar de novo"}
      </button>
    </div>
    {#if scanning && !rec}
      <p class="muted">Examinando processador, memória e placa de vídeo…</p>
    {:else if failed}
      <p class="muted">Não deu para examinar este computador. Escolha um perfil abaixo.</p>
    {:else if rec}
      <div class="specs">
        <div><span class="label">Processador</span><b>{rec.hardware.threads} núcleos</b><small>{rec.hardware.cpu || "—"}</small></div>
        <div><span class="label">Memória</span><b>{gb(rec.hardware.ram_mb)}</b></div>
        <div class={{ warn: rec.hardware.gpu === "none" }}>
          <span class="label">Placa de vídeo</span><b>{gpuLabel[rec.hardware.gpu]}</b><small>{rec.hardware.gpu_name || "—"}</small>
        </div>
      </div>
      <ul class="reasons">
        {#each rec.reasons as r}<li>{r}</li>{/each}
      </ul>
    {/if}
  </section>

  <div class="cards">
    {#each cards as p}
      <button class={["card", { on: perf.profile === p }]} onclick={() => pick(p)}>
        <span class="top">
          <strong>{PROFILE_INFO[p].name}</strong>
          {#if rec?.profile === p}<span class="badge">Recomendado</span>{/if}
        </span>
        <span class="desc">{PROFILE_INFO[p].desc}</span>
        <ul>{#each PROFILE_INFO[p].points as pt}<li>{pt}</li>{/each}</ul>
      </button>
    {/each}
  </div>

  <details>
    <summary>Avançado: ligar e desligar cada recurso {perf.profile === "custom" ? "· personalizado" : ""}</summary>
    <div class="adv">
      {#each toggles as t}
        <label class="option-row">
          <span class="txt"><strong>{t.label}{#if t.later} <em>em breve</em>{/if}</strong><span>{t.hint}</span></span>
          <input type="checkbox" class="switch" checked={perf[t.key] as boolean}
            onchange={(e) => tweak(t.key, e.currentTarget.checked as never)} />
        </label>
      {/each}
      <div class="selects">
        <label class="field">Resolução do telão
          <select value={perf.output_resolution} onchange={(e) => tweak("output_resolution", e.currentTarget.value as PerfSettings["output_resolution"])}>
            <option value="p720">720p (mais leve)</option>
            <option value="p1080">1080p Full HD</option>
            <option value="native">Do monitor (até 4K)</option>
          </select>
        </label>
        <label class="field">Telas ao mesmo tempo
          <select value={perf.max_outputs} onchange={(e) => tweak("max_outputs", Number(e.currentTarget.value))}>
            {#each [1, 2, 3, 4, 6, 8] as n}<option value={n}>{n}</option>{/each}
          </select>
        </label>
        <label class="field">Câmeras ao mesmo tempo
          <select value={perf.max_cameras} onchange={(e) => tweak("max_cameras", Number(e.currentTarget.value))}>
            {#each [0, 1, 2, 3, 4] as n}<option value={n}>{n === 0 ? "Nenhuma" : n}</option>{/each}
          </select>
        </label>
        <label class="field">Prévia das câmeras
          <select value={perf.camera_preview_fps} onchange={(e) => tweak("camera_preview_fps", Number(e.currentTarget.value))}>
            <option value={0}>Desligada</option>
            <option value={1}>1 quadro/s</option>
            <option value={5}>5 quadros/s</option>
            <option value={15}>15 quadros/s</option>
            <option value={30}>30 quadros/s</option>
          </select>
        </label>
      </div>
    </div>
  </details>
</div>

<style>
  .step { display: flex; flex-direction: column; gap: 18px; }
  .machine { background: var(--s2); border-radius: 14px; padding: 16px 18px; }
  .mhead { display: flex; align-items: center; justify-content: space-between; margin-bottom: 10px; }
  .mhead button { height: 32px; font-size: 12px; }
  .specs { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 12px; }
  .specs div { display: flex; flex-direction: column; gap: 3px; min-width: 0; }
  .specs b { font-size: 16px; }
  .specs small { color: var(--dim); font-size: 11px; line-height: 1.35; overflow-wrap: anywhere; }
  .specs .warn b { color: var(--warn); }
  .reasons { margin: 12px 0 0; padding-left: 18px; color: var(--mu); font-size: 13px; line-height: 1.6; }
  .cards { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 12px; }
  .card {
    height: auto; flex-direction: column; align-items: stretch; gap: 6px; padding: 16px; text-align: left;
    background: var(--s2); border: 2px solid transparent; border-radius: 14px; font-weight: 400;
  }
  .card.on { border-color: var(--pr); background: color-mix(in srgb, var(--pr) 10%, var(--s2)); }
  .top { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .top strong { font-size: 16px; }
  .badge { background: var(--ok); color: #04210f; font-size: 10px; font-weight: 800; padding: 3px 8px; border-radius: 999px; }
  .desc { color: var(--mu); font-size: 12px; }
  .card ul { margin: 6px 0 0; padding-left: 16px; font-size: 12px; line-height: 1.6; color: var(--tx); }
  details summary { cursor: pointer; color: var(--mu); font-weight: 600; }
  .adv { display: flex; flex-direction: column; gap: 8px; margin-top: 12px; }
  em { font-style: normal; font-size: 10px; font-weight: 700; color: var(--warn); margin-left: 4px; }
  .selects { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; margin-top: 6px; }
</style>
