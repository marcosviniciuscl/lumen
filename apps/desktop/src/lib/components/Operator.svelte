<script lang="ts">
  // Janela do operador: barra superior, menu lateral, ordem do culto,
  // área central (músicas / Bíblia) e saídas (ao vivo / prévia).
  import { live } from "../live.svelte";
  import type { OutputMode } from "../api";
  import Icon from "./Icon.svelte";
  import ServicePanel from "./ServicePanel.svelte";
  import SongsView from "./SongsView.svelte";
  import BibleView from "./BibleView.svelte";
  import MediaView from "./MediaView.svelte";
  import AudioPlayer from "./AudioPlayer.svelte";
  import OutputsPanel from "./OutputsPanel.svelte";
  import ScreensView from "./ScreensView.svelte";
  import ScenesView from "./ScenesView.svelte";
  import InteractiveView from "./InteractiveView.svelte";
  import ImportView from "./ImportView.svelte";
  import TransmissionView from "./TransmissionView.svelte";
  import PluginsView from "./PluginsView.svelte";
  import { modules, type ModuleId } from "../modules.svelte";
  import { obs } from "../obs.svelte";
  import type { LiveState } from "../api";
  import SetupWizard from "./setup/SetupWizard.svelte";
  import SettingsDialog from "./setup/SettingsDialog.svelte";
  import { api, inTauri, onMediaUploaded } from "../api";
  import { processMedia } from "../media";
  import { onMount } from "svelte";

  type View = "songs" | "bible" | "media" | "backgrounds" | "scenes" | "screens" | "interactive" | "import" | "stream" | "plugins";
  type MediaTab = "videos" | "images" | "audios";
  let view = $state<View>("songs");
  // Aba aberta dentro de "Mídia" (lembrada entre aberturas).
  let mediaTab = $state<MediaTab>((localStorage.getItem("lumen-media-tab") as MediaTab) || "videos");
  $effect(() => localStorage.setItem("lumen-media-tab", mediaTab));
  let selectedId = $state<string | null>(null);
  let searchFocus = $state(0); // incrementa para pedir foco na busca
  let showSettings = $state<false | "general" | "perf">(false);
  let forceWizard = $state(false);
  // Ordem do culto: escondida por padrão (Ajustes › Geral ou botão "Culto").
  const showService = $derived(live.general?.show_service ?? false);
  const serviceCount = $derived(live.state?.service.items.length ?? 0);

  // Abre sozinhas as telas marcadas para abrir ao iniciar (uma vez por sessão),
  // só nos monitores que estão ligados.
  let autoOpened = false;
  $effect(() => {
    const g = live.general;
    if (autoOpened || !inTauri || !g?.setup_done) return;
    autoOpened = true;
    Promise.all([api.monitors(), api.getOutputs()]).then(async ([ms, outs]) => {
      // Com uma tela só (notebook sem projetor), não abre nada sozinho.
      if (ms.length < 2) return;
      for (const o of outs) {
        if (o.auto_open && o.monitor && ms.some((m) => m.name === o.monitor)) {
          await api.openScreen(o.id).catch((e) => live.showError(String(e)));
        }
      }
    });
  });

  // Arquivo enviado pelo celular: gera a miniatura aqui (o celular só manda
  // o arquivo). Um por vez, como na importação.
  let uploads = Promise.resolve();
  onMount(() => {
    void onMediaUploaded((m) => {
      live.showInfo(`Chegou do celular: ${m.name}`);
      uploads = uploads.then(() =>
        processMedia(m).catch(() => {
          window.dispatchEvent(new CustomEvent("lumen-media-error", { detail: m }));
        }),
      );
    });
  });

  // Itens do menu que pertencem a um módulo (Plugins pode desligar).
  const MODULE_OF: Partial<Record<string, ModuleId>> = { scenes: "scenes", import: "import", interactive: "interactive", stream: "stream" };
  const nav: { id: View | null; icon: string; label: string }[] = [
    { id: "songs", icon: "music", label: "Músicas" },
    { id: "bible", icon: "book", label: "Bíblia" },
    { id: "media", icon: "video", label: "Mídia" },
    { id: "backgrounds", icon: "layers", label: "Fundos" },
    { id: "scenes", icon: "camera", label: "Cenas" },
    { id: "import", icon: "file", label: "Importar" },
    { id: "interactive", icon: "clock", label: "Interativos" },
    { id: "stream", icon: "radio", label: "Transmissão" },
    { id: null, icon: "bell", label: "Avisos" },
  ];

  const quick: { mode: OutputMode; label: string; key: string }[] = [
    { mode: "clear", label: "Limpar", key: "F1" },
    { mode: "background", label: "Fundo", key: "F2" },
    { mode: "logo", label: "Logo", key: "F3" },
    { mode: "black", label: "Preto", key: "F4" },
  ];

  function typing(e: KeyboardEvent) {
    const t = e.target as HTMLElement | null;
    return !!t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT" || t.isContentEditable);
  }

  // Controle do OBS: reconecta ao abrir e troca a cena do OBS conforme o que vai ao ar.
  onMount(() => obs.start());
  let lastState: LiveState | null = null;
  $effect(() => {
    const st = live.state;
    if (!st) return;
    obs.onState(lastState, st);
    lastState = st;
  });

  function onKey(e: KeyboardEvent) {
    const fkeys: Record<string, OutputMode> = { F1: "clear", F2: "background", F3: "logo", F4: "black" };
    if (fkeys[e.key]) {
      e.preventDefault();
      live.send({ type: "toggle_mode", mode: fkeys[e.key] });
      return;
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      view = "songs";
      searchFocus++;
      return;
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "b") {
      e.preventDefault();
      view = "bible";
      return;
    }
    if (typing(e) || document.querySelector("dialog[open]")) return;
    if (e.key === "Escape") return;
    // Com vídeo (com som) ou música no ar, Espaço toca/pausa.
    const st = live.state;
    if (e.key === " " && st) {
      const video = st.live_media?.kind === "video" && st.mode === "normal" && !(st.live_audio && st.playback.muted);
      if (video || st.live_audio) {
        e.preventDefault();
        const audio = !video;
        const p = audio ? st.audio_playback : st.playback;
        live.send({ type: p.playing ? "media_pause" : "media_play", audio });
        return;
      }
    }
    if (["ArrowRight", "ArrowDown", "PageDown", " "].includes(e.key)) {
      e.preventDefault();
      live.send({ type: "next" });
    } else if (["ArrowLeft", "ArrowUp", "PageUp"].includes(e.key)) {
      e.preventDefault();
      live.send({ type: "prev" });
    } else if (e.key === "Enter") {
      e.preventDefault();
      live.send({ type: "preview_to_live" });
    }
  }
</script>

<svelte:window onkeydown={onKey} />

<div class={["shell", { "no-service": !showService }]}>
  <header class="topbar">
    <div class="brand">
      <div class="logo"><Icon name="sun" size={18} stroke={2.2} /></div>
      <strong>Lumen</strong>
      <span class="muted">{live.general?.church_name || live.state?.service.name || ""}</span>
      {#if live.perf.profile === "light"}
        <button class="lite" title="Modo leve ligado: recursos pesados desligados" onclick={() => (showSettings = "perf")}>Modo leve</button>
      {/if}
    </div>

    <button class="search" onclick={() => { view = "songs"; searchFocus++; }}>
      <Icon name="search" size={16} />
      <span>Buscar música…</span>
      <kbd>Ctrl K</kbd>
    </button>

    <div class="right">
      <button class={["screens", { on: showService && view !== "screens" }]} title={showService ? "Esconder a ordem do culto" : "Mostrar a ordem do culto"}
        onclick={() => { live.patchGeneral({ show_service: !showService }); if (view === "screens") view = "songs"; }}>
        <Icon name="list" size={16} /> Culto
        {#if serviceCount}<span class="badge">{serviceCount}</span>{/if}
      </button>
      <button class={["screens", { on: view === "screens" }]} onclick={() => (view = view === "screens" ? "songs" : "screens")}>
        <Icon name="monitor" size={16} /> Telas
      </button>
      {#each quick as q}
        <button
          class={["quick", { on: live.state?.mode === q.mode }]}
          onclick={() => live.send({ type: "toggle_mode", mode: q.mode })}>
          <span>{q.label}</span><small>{q.key}</small>
        </button>
      {/each}
    </div>
  </header>

  <nav class="rail">
    {#each nav.filter((n) => !n.id || !(MODULE_OF[n.id] && !modules.on(MODULE_OF[n.id]!))) as n}
      <button
        class={["nav", { active: n.id !== null && view === n.id }]}
        disabled={n.id === null}
        title={n.id === null ? "Em breve" : n.label}
        onclick={() => n.id && (view = n.id)}>
        <Icon name={n.icon} size={22} />
        <span>{n.label}</span>
      </button>
    {/each}
    <span class="grow"></span>
    <button class={["nav", { active: view === "plugins" }]} title="Plugins" onclick={() => (view = "plugins")}>
      <Icon name="puzzle" size={22} />
      <span>Plugins</span>
    </button>
    <button class={["nav", { active: view === "screens" }]} title="Telas e saídas" onclick={() => (view = "screens")}>
      <Icon name="monitor" size={22} />
      <span>Telas</span>
    </button>
    <button class="nav" title="Ajustes" onclick={() => (showSettings = "general")}>
      <Icon name="settings" size={22} />
      <span>Ajustes</span>
    </button>
  </nav>

  {#if view === "screens"}
    <section class="wide"><ScreensView /></section>
  {:else if view === "scenes"}
    <section class="wide"><ScenesView /></section>
  {:else if view === "interactive"}
    <section class="wide"><InteractiveView /></section>
  {:else if view === "import"}
    <section class="wide"><ImportView /></section>
  {:else if view === "plugins"}
    <section class="wide"><PluginsView /></section>
  {:else if view === "stream"}
    <section class="wide"><TransmissionView /></section>
  {:else}
  {#if showService}<ServicePanel bind:selectedId />{/if}

  <section class="center">
    {#if view === "songs"}
      <SongsView bind:selectedId {searchFocus} />
    {:else if view === "bible"}
      <BibleView />
    {:else if view === "media"}
      {#key mediaTab}<MediaView mode={mediaTab} bind:selectedId onmode={(m) => { if (m !== "backgrounds") mediaTab = m; }} />{/key}
    {:else if view === "backgrounds"}
      <MediaView mode="backgrounds" bind:selectedId />
    {/if}
  </section>

  <OutputsPanel />
  {/if}
  <AudioPlayer />
</div>

{#if (live.needsSetup && live.general) || forceWizard}
  <SetupWizard onclose={() => (forceWizard = false)} />
{:else if showSettings}
  <SettingsDialog tab={showSettings} onclose={() => (showSettings = false)}
    onwizard={() => { showSettings = false; forceWizard = true; }} />
{/if}

{#if live.error}
  <div class="toast">{live.error}</div>
{:else if live.info}
  <div class="toast info">{live.info}</div>
{/if}

<style>
  .shell {
    height: 100vh;
    display: grid;
    grid-template-columns: 76px 300px minmax(0, 1fr) minmax(420px, 32vw);
    grid-template-rows: 56px minmax(0, 1fr);
    grid-template-areas: "top top top top" "rail service center outputs";
  }
  .shell.no-service {
    grid-template-columns: 76px minmax(0, 1fr) minmax(420px, 32vw);
    grid-template-areas: "top top top" "rail center outputs";
  }
  /* Janela pequena (notebook, janela não maximizada): colunas mais estreitas. */
  @media (max-width: 1360px) {
    .shell { grid-template-columns: 68px 240px minmax(0, 1fr) minmax(340px, 30vw); }
    .shell.no-service { grid-template-columns: 68px minmax(0, 1fr) minmax(340px, 32vw); }
    .brand { min-width: 0; }
    .brand .muted { display: none; }
    .search kbd { display: none; }
  }
  @media (max-width: 1100px) {
    .quick { min-width: 0; padding: 0 8px; }
    .quick small { display: none; }
    .search { display: none; }
    .right { margin-left: auto; }
  }
  .topbar {
    grid-area: top;
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 0 12px 0 20px;
    background: var(--s1);
    border-bottom: 1px solid var(--bd);
  }
  .brand { display: flex; align-items: center; gap: 10px; min-width: 260px; }
  .brand strong { font-size: 17px; }
  .logo {
    width: 28px; height: 28px; border-radius: 8px; color: #fff;
    display: grid; place-items: center;
    background: linear-gradient(135deg, #9b7bff, #5b3fe0);
  }
  .search {
    flex: 1; max-width: 560px; margin: 0 auto; justify-content: flex-start;
    background: var(--bg); color: var(--dim); font-weight: 400; border: 1px solid var(--bd);
  }
  .search span { flex: 1; text-align: left; }
  kbd { background: var(--s3); color: var(--mu); border-radius: 6px; padding: 2px 7px; font: 600 11px inherit; }
  .right { display: flex; gap: 6px; align-items: center; }
  .quick { flex-direction: column; gap: 0; height: 38px; min-width: 62px; padding: 0 10px; line-height: 1.1; font-size: 12px; }
  .quick small { color: var(--dim); font-size: 10px; }
  .quick.on { background: var(--live); color: #fff; }
  .quick.on small { color: #fff; }
  .badge { min-width: 18px; height: 18px; padding: 0 5px; border-radius: 999px; font-size: 11px; font-weight: 700;
    display: inline-grid; place-items: center; background: var(--pr); color: #fff; }

  .rail {
    grid-area: rail;
    background: var(--s1);
    border-right: 1px solid var(--bd);
    display: flex; flex-direction: column; gap: 4px; padding: 10px 8px;
  }
  .nav {
    flex-direction: column; height: 60px; gap: 4px; padding: 0;
    background: transparent; color: var(--mu); font-size: 11px; font-weight: 500;
  }
  .nav.active { background: color-mix(in srgb, var(--pr) 16%, transparent); color: var(--tx); font-weight: 600; }
  .nav.active :global(svg) { color: var(--pr-l); }

  .center { grid-area: center; min-width: 0; min-height: 0; }
  .wide { grid-column: 2 / -1; grid-row: 2; min-width: 0; min-height: 0; }
  .grow { flex: 1; }
  .lite {
    height: 24px; padding: 0 10px; border-radius: 999px; font-size: 11px; font-weight: 700;
    background: color-mix(in srgb, var(--warn) 16%, transparent); color: var(--warn);
  }

  .toast.info { border-color: var(--ok, #2bd68a); }
  .toast {
    position: fixed; left: 50%; bottom: 24px; transform: translateX(-50%);
    background: var(--s3); border: 1px solid var(--live); color: var(--tx);
    padding: 12px 18px; border-radius: 12px; box-shadow: 0 10px 30px rgba(0,0,0,.4);
  }
</style>
