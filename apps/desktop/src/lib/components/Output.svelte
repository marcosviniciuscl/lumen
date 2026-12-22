<script lang="ts">
  // Janela de saída: telão, retorno do pregador ou retorno técnico, conforme
  // a função configurada em "Telas e saídas". Só desenha o estado ao vivo.
  // Sempre dá para sair: Esc ou duplo clique fecham a janela, e ao mexer o
  // mouse aparece um aviso dizendo isso.
  import { onMount } from "svelte";
  import { live } from "../live.svelte";
  import { api, inNet, inTauri } from "../api";
  import { net } from "../net";
  import { screens } from "../screens.svelte";
  import { sound } from "../sound.svelte";
  import LiveOutput from "./LiveOutput.svelte";
  import PreacherView from "./PreacherView.svelte";
  import TechView from "./TechView.svelte";

  let { id = "main" }: { id?: string } = $props();
  $effect(() => screens.init());
  const cfg = $derived(screens.get(id));
  const role = $derived(cfg?.role ?? "presentation");
  // Só o telão principal toca o som do vídeo (senão o som sairia dobrado).
  // Tela pela rede nunca toca som (o som sai do computador do operador).
  // Com um aparelho de som escolhido, o programa toca no lugar dele: a
  // WebView só sabe usar o padrão do sistema (src-tauri/src/sound.rs).
  $effect(() => sound.init());
  const audible = $derived(id === "main" && inTauri && !(sound.available && live.general?.audio_device));

  // Tela pela rede: avisa quando a conexão cai (a imagem fica congelada até
  // voltar) e pede um toque para entrar em tela cheia (o navegador exige).
  let online = $state(true);
  let full = $state(typeof document !== "undefined" && !!document.fullscreenElement);
  if (inNet) net.on("status", (v) => (online = v));
  function fullscreen() {
    document.documentElement.requestFullscreen?.().catch(() => {});
  }

  let hint = $state(true);
  let timer: ReturnType<typeof setTimeout> | undefined;

  function showHint() {
    hint = true;
    clearTimeout(timer);
    timer = setTimeout(() => (hint = false), 3000);
  }

  function exit() {
    if (inNet) {
      if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
      else fullscreen();
      return;
    }
    api.closeScreen(id).catch(() => window.close());
  }

  // Fundo transparente (OBS): a página inteira sem cor.
  $effect(() => {
    const t = !!cfg?.transparent && role === "presentation";
    document.documentElement.style.background = t ? "transparent" : "";
    document.body.style.background = t ? "transparent" : "";
  });

  onMount(() => {
    showHint();
    return () => clearTimeout(timer);
  });
</script>

<svelte:document onfullscreenchange={() => (full = !!document.fullscreenElement)} />
<svelte:window
  onkeydown={(e) => { if (e.key === "Escape" && !inNet) exit(); }}
  onmousemove={showHint} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<main class={{ "hide-cursor": !hint, transparent: !!cfg?.transparent && role === "presentation" }} ondblclick={() => role !== "technical" && exit()}
  onclick={() => inNet && !full && fullscreen()}>
  {#if live.state && role === "preacher"}
    <div class="fit"><PreacherView textScale={cfg?.text_scale} /></div>
  {:else if live.state && role === "technical"}
    <div class="fit"><TechView /></div>
  {:else if live.state}
    <div class="fit">
      <LiveOutput {cfg} motion {audible} animate={live.state.transition === "fade" && live.perf.transitions} />
    </div>
  {/if}
  {#if inNet}
    {#if !online}<div class="net">Reconectando ao Lumen…</div>{/if}
    {#if !full && hint}
      <button class="exit" onclick={fullscreen}>Toque para tela cheia · {cfg?.name ?? "Lumen"}</button>
    {/if}
  {:else if hint}
    <button class="exit" onclick={exit}>Fechar {cfg?.name ?? "telão"} <kbd>Esc</kbd></button>
  {/if}
</main>

<style>
  main {
    width: 100vw;
    height: 100vh;
    background: #000;
    display: grid;
    place-items: center;
    position: relative;
  }
  main.hide-cursor { cursor: none; }
  main.transparent { background: transparent; }
  .fit { width: min(100vw, calc(100vh * 16 / 9)); }
  .exit {
    position: absolute;
    top: 16px;
    left: 50%;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 14px;
    border: 0;
    border-radius: 999px;
    background: rgba(20, 22, 30, 0.85);
    color: #fff;
    font: 600 13px system-ui, sans-serif;
    cursor: pointer;
  }
  .net {
    position: absolute; right: 16px; bottom: 16px; padding: 8px 14px; border-radius: 999px;
    background: rgba(255, 92, 92, 0.9); color: #fff; font: 600 13px system-ui, sans-serif;
  }
  kbd {
    padding: 1px 6px;
    border-radius: 4px;
    background: rgba(255, 255, 255, 0.18);
    font: inherit;
    font-size: 11px;
  }
</style>
