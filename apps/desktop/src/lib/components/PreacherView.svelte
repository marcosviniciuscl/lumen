<script lang="ts">
  // Retorno do pregador (tela 07): o que está no telão, o que vem depois,
  // cronômetro da pregação, hora e recado do técnico. Quadro de 1920×1080.
  import { live } from "../live.svelte";
  import { timerElapsed } from "../api";
  import { clockDur, hhmm, ticker } from "../time.svelte";
  import Fit from "./Fit.svelte";

  let { textScale = 100 }: { textScale?: number } = $props();

  const clock = ticker(1000);
  const s = $derived(live.state);
  const item = $derived(live.item(s?.live?.item));
  const nextItem = $derived(live.item(s?.preview?.item));

  // Referência/rótulo do que está no ar (ex.: "SALMOS 23:1 · NVI").
  const head = $derived.by(() => {
    if (!s) return "";
    if (s.live_slide) return s.live_slide.footer || [item?.title, s.live_slide.label].filter(Boolean).join(" · ");
    if (s.live_camera) return "Câmera no telão";
    if (s.live_media) return s.live_media.kind === "video" ? "Vídeo no telão" : "Imagem no telão";
    return "";
  });
  const mainText = $derived(s?.live_slide?.text ?? "");
  const nextHead = $derived(
    s?.preview_slide ? (nextItem && nextItem.id !== item?.id ? `${nextItem.title} · ${s.preview_slide.label}` : s.preview_slide.label) : "",
  );

  const preach = $derived(s ? timerElapsed(s.stage.preach, clock.now) : 0);
  const goal = $derived(s?.stage.preach.goal_ms ?? 0);
  const pct = $derived(goal ? Math.min(1, preach / goal) : 0);
  const tone = $derived(!goal ? "ok" : preach >= goal ? "over" : preach >= goal * 0.85 ? "warn" : "ok");

  // Recado novo pisca algumas vezes para chamar atenção.
  let flash = $state(false);
  let lastMsg = 0;
  $effect(() => {
    const at = s?.stage.message?.at_ms ?? 0;
    if (!at || at === lastMsg) return;
    lastMsg = at;
    flash = true;
    const t = setTimeout(() => (flash = false), 3000);
    return () => clearTimeout(t);
  });

  // Ajusta o tamanho do texto principal para caber.
  let textEl: HTMLDivElement | undefined = $state();
  $effect(() => {
    void mainText;
    const el = textEl;
    if (!el) return;
    const max = Math.round((96 * textScale) / 100);
    let size = max;
    el.style.fontSize = `${size}px`;
    while (size > 32 && el.scrollHeight > el.clientHeight + 1) {
      size -= 4;
      el.style.fontSize = `${size}px`;
    }
  });
</script>

<Fit>
  <div class="pv">
    <div class="left">
      <div class="head">{head || " "}</div>
      <div class="main" bind:this={textEl}>{mainText}</div>
      {#if s?.preview_slide?.text}
        <div class="next-h">PRÓXIMO · {nextHead}</div>
        <div class="next">{s.preview_slide.text}</div>
      {/if}
    </div>

    <div class="side">
      <div class="lbl">PREGAÇÃO</div>
      <div class={["timer", tone, { paused: !s?.stage.preach.running && preach > 0 }]}>{clockDur(preach)}</div>
      {#if goal}
        <div class="bar"><span class={tone} style:width={`${pct * 100}%`}></span></div>
        <div class="rest">
          {#if preach < goal}restam {clockDur(goal - preach)} de {clockDur(goal)}{:else}passou {clockDur(preach - goal)} da meta{/if}
        </div>
      {/if}
      <div class="lbl hora">HORA</div>
      <div class="now">{hhmm(clock.now)}</div>
    </div>

    {#if s?.stage.message}
      <div class={["msg", { flash }]}>
        <span class="tag">TÉCNICO</span>
        <span class="mt">{s.stage.message.text}</span>
      </div>
    {/if}
  </div>
</Fit>

<style>
  .pv { position: absolute; inset: 0; background: #000; color: #fff; font-family: inherit; }
  .left { position: absolute; left: 80px; top: 64px; right: 560px; bottom: 200px; display: flex; flex-direction: column; }
  .head { color: #ffb547; font-size: 30px; font-weight: 800; letter-spacing: 0.06em; text-transform: uppercase; }
  .main { margin-top: 24px; flex: 1 1 auto; min-height: 0; max-height: 560px; overflow: hidden; font-weight: 800;
    line-height: 1.12; letter-spacing: -0.01em; white-space: pre-line; }
  .next-h { margin-top: 32px; color: #9b8cff; font-size: 24px; font-weight: 800; letter-spacing: 0.06em; }
  .next { margin-top: 10px; color: #8a91a8; font-size: 44px; font-weight: 600; line-height: 1.25; white-space: pre-line;
    max-height: 170px; overflow: hidden; }
  .side { position: absolute; right: 60px; top: 64px; width: 420px; bottom: 456px; padding-left: 60px;
    border-left: 2px solid #23252e; }
  .lbl { color: #5d6273; font-size: 24px; font-weight: 800; letter-spacing: 0.1em; }
  .timer { font-size: 150px; font-weight: 800; line-height: 1.05; font-variant-numeric: tabular-nums; letter-spacing: -0.03em; }
  .timer.ok { color: #2bd68a; }
  .timer.warn { color: #ffb547; }
  .timer.over { color: #ff5a6a; }
  .timer.paused { opacity: 0.55; }
  .bar { margin-top: 28px; height: 12px; border-radius: 6px; background: #23252e; overflow: hidden; }
  .bar span { display: block; height: 100%; border-radius: 6px; }
  .bar .ok { background: #2bd68a; }
  .bar .warn { background: #ffb547; }
  .bar .over { background: #ff5a6a; }
  .rest { margin-top: 18px; color: #8a91a8; font-size: 26px; font-weight: 600; }
  .hora { margin-top: 70px; }
  .now { font-size: 84px; font-weight: 800; font-variant-numeric: tabular-nums; }
  .msg { position: absolute; left: 80px; right: 60px; bottom: 40px; min-height: 90px; padding: 18px 28px; border-radius: 18px;
    background: #361217; display: flex; align-items: center; gap: 54px; }
  .msg.flash { animation: flash 0.5s ease-in-out 6 alternate; }
  @keyframes flash { to { background: #8a1c28; } }
  .tag { color: #ff5a6a; font-size: 24px; font-weight: 800; letter-spacing: 0.08em; }
  .mt { font-size: 40px; font-weight: 800; }
</style>
