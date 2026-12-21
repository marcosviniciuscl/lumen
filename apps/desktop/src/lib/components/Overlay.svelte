<script lang="ts">
  // Letra/versículo por cima da câmera no OBS (fonte "Navegador", fundo
  // transparente). Endereço: /overlay/letra?estilo=faixa|legenda|centro|canto
  import { live } from "../live.svelte";
  import { visibleFooter } from "../settings";

  let { estilo = null, nome = null, embedded = false }: { estilo?: string | null; nome?: boolean | null; embedded?: boolean } = $props();
  const params = new URLSearchParams(location.search || location.hash.split("?")[1] || "");
  const style = $derived(estilo ?? params.get("estilo") ?? "faixa");
  const s = $derived(live.state);
  const slide = $derived(s && s.mode === "normal" ? s.live_slide : null);
  const show = $derived(!!slide?.text.trim() && !slide?.image);
  const speaker = $derived((nome ?? params.get("nome") === "1") ? s?.scene_set.speaker : "");

  let width = $state(0);
  const scale = $derived(width / 1920);
  $effect(() => {
    if (embedded) return;
    document.documentElement.style.background = "transparent";
    document.body.style.background = "transparent";
  });
</script>

<div class={["ov", { embedded }]} bind:clientWidth={width}>
  <div class="stage" style:transform={`scale(${scale})`}>
    {#key slide?.text}
      {#if show && slide}
        <div class={["box", style]}>
          <div class="txt">{slide.text}</div>
          {#if visibleFooter(slide, live.general?.text)}<div class="ref">{visibleFooter(slide, live.general?.text)}</div>{/if}
        </div>
      {/if}
    {/key}
    {#if speaker && !show}<div class="box faixa name"><div class="txt">{speaker}</div></div>{/if}
    {#if s?.alert}<div class="alert"><b>AVISO</b> {s.alert.text}</div>{/if}
  </div>
</div>

<style>
  .ov { position: fixed; inset: 0; overflow: hidden; background: transparent; }
  .ov.embedded { position: absolute; }
  .stage { position: absolute; left: 0; top: 0; width: 1920px; height: 1080px; transform-origin: 0 0; color: #fff;
    font-family: "Inter", system-ui, sans-serif; }
  .box { position: absolute; animation: in 0.45s cubic-bezier(0.2, 0.8, 0.2, 1) both; }
  .txt { font-weight: 800; white-space: pre-line; line-height: 1.2; }
  .ref { margin-top: 10px; font-size: 26px; font-weight: 700; letter-spacing: 0.1em; text-transform: uppercase; opacity: 0.85; }
  /* Faixa inferior (lower third) */
  .faixa { left: 240px; right: 240px; bottom: 90px; padding: 30px 40px; background: rgba(12, 13, 20, 0.82); border-left: 10px solid #7c5cff;
    border-radius: 16px; }
  .faixa .txt { font-size: 56px; }
  .name .txt { font-size: 52px; }
  /* Legenda: só o texto, com sombra */
  .legenda { left: 160px; right: 160px; bottom: 70px; text-align: center; text-shadow: 0 3px 12px rgba(0, 0, 0, 0.95), 0 0 3px #000; }
  .legenda .txt { font-size: 60px; }
  /* Centro */
  .centro { left: 50%; top: 50%; transform: translate(-50%, -50%); max-width: 1400px; padding: 40px 56px; text-align: center;
    background: rgba(12, 13, 20, 0.8); border-radius: 22px; animation-name: in-c; }
  .centro .txt { font-size: 64px; }
  /* Canto */
  .canto { right: 60px; bottom: 60px; max-width: 760px; padding: 22px 28px; background: rgba(12, 13, 20, 0.85); border-radius: 14px; }
  .canto .txt { font-size: 36px; }
  .canto .ref { font-size: 20px; }
  .alert { position: absolute; left: 0; right: 0; top: 0; padding: 16px 48px; background: rgba(255, 92, 92, 0.92); font-size: 38px; font-weight: 600; }
  .alert b { margin-right: 16px; }
  @keyframes in { from { opacity: 0; transform: translateY(30px); } }
  @keyframes in-c { from { opacity: 0; transform: translate(-50%, -45%); } }
</style>
