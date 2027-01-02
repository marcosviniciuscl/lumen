<script lang="ts">
  // Janela do operador: barra superior, menu lateral, ordem do culto,
  // área central (Ao vivo, músicas, Bíblia...) e saídas (ao vivo / prévia).
  // Abre na tela Ao vivo (pranchas 16a a 16d); o painel das saídas fica ao lado em todas.
  import { live } from "../live.svelte";
  import type { OutputMode } from "../api";
  import Icon from "./Icon.svelte";
  import ServicePanel from "./ServicePanel.svelte";
  import SongsView from "./SongsView.svelte";
  import BibleView from "./BibleView.svelte";
  import MediaView from "./MediaView.svelte";
  import AudioPlayer from "./AudioPlayer.svelte";
  import QuizSound from "./QuizSound.svelte";
  import { sound } from "../sound.svelte";
  import OutputsPanel from "./OutputsPanel.svelte";
  import StatusBar from "./StatusBar.svelte";
  import LiveDock from "./LiveDock.svelte";
  import LiveView from "./LiveView.svelte";
  import { recent } from "../recent.svelte";
  import ScreensView from "./ScreensView.svelte";
  import ScenesView from "./ScenesView.svelte";
  import SoundAsk from "./SoundAsk.svelte";
  import SoundView from "./SoundView.svelte";
  import InteractiveView from "./InteractiveView.svelte";
  import PluginsView from "./PluginsView.svelte";
  import QuickSearch from "./QuickSearch.svelte";
  import { modules, type ModuleId } from "../modules.svelte";
  import type { LiveState } from "../api";
  import SetupWizard from "./setup/SetupWizard.svelte";
  import SettingsView from "./settings/SettingsView.svelte";
  import { sui } from "./settings/ui.svelte";
  import type { PageId } from "../settings";
  import { actionForKey, comboOf, keyIsOwned, midi, setActionHandler, worksWhileTyping, type ActionId } from "../controls.svelte";
  import { dlog } from "../debug";
  import { inTauri, onMediaUploaded } from "../api";
  import NotificationBell from "./NotificationBell.svelte";
  import Suggestions from "./Suggestions.svelte";
  import UpdateButton from "./UpdateButton.svelte";
  import WindowControls from "./WindowControls.svelte";
  import { isMediaItem, processMedia, repairVideoThumbs } from "../media";
  import { conversions } from "../conversions.svelte";
  import { onMount, untrack } from "svelte";

  type View = "live" | "songs" | "bible" | "media" | "scenes" | "screens" | "interactive" | "sound" | "plugins" | "settings";
  // Apresentações (PowerPoint/PDF) ficam dentro da Mídia, junto de vídeos e áudios.
  type MediaTab = "videos" | "images" | "audios" | "presentations";
  let view = $state<View>("live");
  // Aba aberta dentro de "Mídia" (lembrada entre aberturas).
  let mediaTab = $state<MediaTab>((localStorage.getItem("lumen-media-tab") as MediaTab) || "videos");
  // Na tela Ao vivo, clicar num item do culto abre o item: foto, vídeo e áudio na Mídia, o resto
  // em Músicas.
  // Editar a letra do que está no ar (Ao vivo › botão direito): abre em Músicas já no editor.
  let editSong = $state(false);
  function openPicked(id: string, open = false) {
    if (view !== "live" && !open) return;
    const kind = live.item(id)?.kind;
    if (kind && isMediaItem(kind)) {
      mediaTab = kind === "video" ? "videos" : kind === "image" ? "images" : "audios";
      view = "media";
    } else view = "songs";
  }
  $effect(() => localStorage.setItem("lumen-media-tab", mediaTab));
  // Módulo de apresentações desligado (Plugins): a aba some e volta para Vídeos.
  const shownMediaTab = $derived<MediaTab>(mediaTab === "presentations" && !modules.on("import") ? "videos" : mediaTab);
  let selectedId = $state<string | null>(null);
  let searchOpen = $state(false); // Ctrl+K: busca em tudo
  let searchStart = $state(""); // texto já digitado (busca grande da tela Ao vivo)
  function openSearch(text = "") {
    searchStart = text;
    searchOpen = true;
  }

  // "Continuar projeção" (tela Ao vivo): anota o que vai ao ar e onde parou.
  let seen: LiveState | null = null;
  $effect(() => {
    const st = live.state;
    if (!st) return;
    untrack(() => recent.track(seen, st));
    seen = st;
  });
  let forceWizard = $state(false);
  const wizardOpen = $derived((live.needsSetup && !!live.general) || forceWizard);
  function openSettings(page?: PageId) {
    if (page) sui.page = page;
    view = "settings";
  }
  // Ordem do culto: escondida por padrão (Configurações › Geral ou botão "Culto").
  const showService = $derived(live.general?.show_service ?? false);
  // Barra de status embaixo (Configurações › Geral, ligada por padrão).
  const showBar = $derived(live.general?.status_bar ?? true);
  const serviceCount = $derived(live.state?.service.items.length ?? 0);

  // As telas marcadas para abrir ao iniciar abrem pelo vigia de monitores do Rust
  // (src-tauri/src/monitors.rs), que também as abre quando o projetor é ligado depois.

  // Arquivo enviado pelo celular: gera a miniatura aqui (o celular só manda
  // o arquivo). Um por vez, como na importação.
  let uploads = Promise.resolve();
  onMount(() => {
    // Miniaturas de vídeo pretas (feitas antes da correção): refaz uma vez,
    // depois que a janela já abriu.
    const repair = setTimeout(() => void repairVideoThumbs(), 4000);
    conversions.init();
    void onMediaUploaded((m) => {
      live.showInfo(`Chegou do celular: ${m.name}`);
      uploads = uploads.then(() =>
        processMedia(m).catch(() => {
          window.dispatchEvent(new CustomEvent("lumen-media-error", { detail: m }));
        }),
      );
    });
    return () => clearTimeout(repair);
  });

  // Itens do menu que pertencem a um módulo (Plugins pode desligar).
  const MODULE_OF: Partial<Record<string, ModuleId>> = { scenes: "scenes", interactive: "interactive" };
  const nav: { id: View | null; icon: string; label: string }[] = [
    { id: "live", icon: "play", label: "Ao vivo" },
    { id: "songs", icon: "music", label: "Músicas" },
    { id: "bible", icon: "book", label: "Bíblia" },
    { id: "media", icon: "video", label: "Mídia" },
    { id: "scenes", icon: "camera", label: "Cenas" },
    { id: "interactive", icon: "clock", label: "Interativos" },
    { id: "sound", icon: "volume", label: "Som" },
  ];

  function typing(e: KeyboardEvent) {
    const t = e.target as HTMLElement | null;
    // A lista de escolha (Select.svelte) é um botão com role=combobox: as setas são dela.
    return (
      !!t &&
      (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT" || t.isContentEditable || t.getAttribute("role") === "combobox")
    );
  }


  // Ações dos atalhos de teclado e do controle MIDI (Configurações › Atalhos e MIDI).
  const MODES: Partial<Record<ActionId, OutputMode>> = { clear: "clear", background: "background", logo: "logo", black: "black" };
  function run(id: ActionId) {
    const mode = MODES[id];
    if (mode) return live.send({ type: "toggle_mode", mode });
    const st = live.state;
    switch (id) {
      case "next": return live.send({ type: "next" });
      case "prev": return live.send({ type: "prev" });
      case "go_live": return live.send({ type: "preview_to_live" });
      case "clear_live": return live.send({ type: "clear_live" });
      case "search":
        if (searchOpen) searchOpen = false;
        else openSearch();
        return;
      case "bible": view = "bible"; return;
      case "play_pause": {
        // Com vídeo (com som) ou música no ar, toca/pausa; senão, próximo slide.
        const video = !!st && st.live_media?.kind === "video" && st.mode === "normal" && !(st.live_audio && st.playback.muted);
        if (st && (video || st.live_audio)) {
          const audio = !video;
          const p = audio ? st.audio_playback : st.playback;
          return live.send({ type: p.playing ? "media_pause" : "media_play", audio });
        }
        return live.send({ type: "next" });
      }
    }
  }
  onMount(() => {
    setActionHandler(run);
    void midi.start();
    sound.init();
  });

  function onKey(e: KeyboardEvent) {
    // A tela de atalhos está gravando uma tecla nova.
    if ((e.target as HTMLElement | null)?.dataset?.keycapture) return;
    const combo = comboOf(e);
    if (!combo) return;
    const id = actionForKey(combo, live.general?.controls);
    if (!id) return;
    if (!worksWhileTyping(combo) && (typing(e) || document.querySelector("dialog[open]"))) return;
    if (keyIsOwned(e)) return;
    e.preventDefault();
    dlog(`tecla ${combo} → ${id}`);
    run(id);
  }

  // Desligaram "Usar cenas" com a tela Cenas aberta.
  $effect(() => {
    if (view === "scenes" && live.state && !modules.on("scenes")) view = "live";
  });
  $effect(() => dlog(`tela do operador: ${view}`));

  // Pedidos dos celulares esperando o operador (Controle remoto › Projetar sem aprovação).
  const pending = $derived(live.state?.pending ?? []);
</script>

<svelte:window onkeydown={onKey} />

<!-- Versículo pela busca: abre a Bíblia, menos na tela Ao vivo (ela já mostra o capítulo). -->
<QuickSearch bind:open={searchOpen} start={searchStart} onverse={() => { if (view !== "live") view = "bible"; }}
  onview={(v, tab) => { if (v === "settings") openSettings(); else view = v; if (tab) mediaTab = tab; }}
  onsettings={(page, label) => { view = "settings"; sui.reveal(page, label); }}
  onsong={(id) => { selectedId = id; view = "songs"; }} />

<div class={["shell", { "no-service": !showService }]}>
  <header class="topbar" data-tauri-drag-region="deep">
    <div class="brand">
      <img class="logo" src="/logo.svg" alt="" />
      <strong>Lumen</strong>
      <span class="muted">{live.general?.church_name || live.state?.service.name || ""}</span>
      {#if live.perf.profile === "light"}
        <button class="lite" title="Modo leve ligado: recursos pesados desligados" onclick={() => { view = "settings"; sui.reveal("perf", "Perfil de desempenho"); }}>Modo leve</button>
      {/if}
      {#if live.general?.debug_mode}
        <button class="lite dbg" title="Modo de depuração ligado: o Lumen está anotando tudo. Clique para gerar o relatório ou desligar."
          onclick={() => { view = "settings"; sui.reveal("general", "Modo de depuração"); }}><i></i>Depuração</button>
      {/if}
    </div>

    <button class="search" onclick={() => openSearch()}>
      <Icon name="search" size={16} />
      <span>Buscar versículo, música, mídia…</span>
      <kbd>Ctrl K</kbd>
    </button>

    <div class="right">
      <button class={["screens", { on: showService && view !== "screens" }]} title={showService ? "Esconder a ordem do culto" : "Mostrar a ordem do culto"}
        onclick={() => { live.patchGeneral({ show_service: !showService }); if (view === "screens") view = "live"; }}>
        <Icon name="list" size={16} /> Culto
        {#if serviceCount}<span class="badge">{serviceCount}</span>{/if}
      </button>
      <button class={["screens", { on: view === "screens" }]} onclick={() => (view = view === "screens" ? "live" : "screens")}>
        <Icon name="monitor" size={16} /> Telas
      </button>
    </div>
    <UpdateButton />
    <NotificationBell />
    {#if inTauri}<span class="winsep"></span><WindowControls />{/if}
  </header>

  <!-- Faixa própria, que não cobre nada; sem sugestão não ocupa espaço. -->
  <Suggestions onaction={(a) => {
    if (a === "perf") openSettings("perf");
    else if (a === "media") view = "media";
    else view = modules.on("scenes") ? "scenes" : "screens";
  }} />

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
    <button class={["nav", { active: view === "settings" }]} title="Configurações" onclick={() => openSettings()}>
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
  {:else if view === "sound"}
    <section class="wide"><SoundView /></section>
  {:else if view === "plugins"}
    <section class="wide"><PluginsView /></section>
  {:else if view === "settings"}
    <section class="wide"><SettingsView onwizard={() => (forceWizard = true)} onscreens={() => (view = "screens")}
      onplugins={() => (view = "plugins")} /></section>
  {:else}
  <!-- Na tela Ao vivo, clicar num item do culto abre o item (openPicked). -->
  {#if showService}<ServicePanel bind:selectedId onpick={openPicked} />{/if}

  <section class="center">
    {#if view === "live"}
      <LiveView onsearch={openSearch} onopen={(v, opt) => { if (opt?.item) selectedId = opt.item; editSong = !!opt?.edit; if (opt?.tab) mediaTab = opt.tab; view = v; }} />
    {:else if view === "songs"}
      <SongsView bind:selectedId bind:editNow={editSong} />
    {:else if view === "bible"}
      <BibleView />
    {:else if view === "media"}
      {#key shownMediaTab}<MediaView mode={shownMediaTab} bind:selectedId onmode={(m) => (mediaTab = m)} />{/key}
    {/if}
  </section>

  <OutputsPanel onopen={() => (view = "live")} />
  {/if}
  {#if showBar}
    <StatusBar onscreens={() => (view = "screens")} onsettings={openSettings}
      oninteractive={() => (view = "interactive")} />
  {/if}
  <!-- Sem libmpv a música toca aqui; com ela, o programa toca (sound.rs). -->
  {#if !sound.available}<AudioPlayer /><QuizSound />{/if}
</div>

{#if wizardOpen}
  <SetupWizard onclose={() => (forceWizard = false)} />
{/if}

<!-- Canto inferior direito: pedidos de aprovação por cima do controle rápido do que está no ar. -->
<div class={["corner", { sbar: showBar }]}>
  {#if pending.length}
    <div class="pending">
      {#each pending as p (p.id)}
        <div class="req">
          <Icon name="phone" size={18} />
          <div class="what"><strong>{p.device}</strong><span>quer projetar {p.label}</span></div>
          <button class="ghost" onclick={() => live.send({ type: "reject_pending", id: p.id })}>Recusar</button>
          <button class="primary" onclick={() => live.send({ type: "approve_pending", id: p.id })}>Projetar</button>
        </div>
      {/each}
    </div>
  {/if}
  {#if !wizardOpen && view !== "sound"}<SoundAsk />{/if}
  {#if !wizardOpen}<LiveDock active={view !== "live"} onopen={() => (view = "live")} />{/if}
</div>

{#if live.error}
  <div class={["toast", { sbar: showBar }]}>{live.error}</div>
{:else if live.info}
  <div class={["toast", "info", { sbar: showBar }]}>{live.info}</div>
{/if}

<style>
  .shell {
    height: 100vh;
    display: grid;
    grid-template-columns: 76px 300px minmax(0, 1fr) minmax(420px, 32vw);
    grid-template-rows: 56px auto minmax(0, 1fr) auto;
    grid-template-areas: "top top top top" "sg sg sg sg" "rail service center outputs" "status status status status";
  }
  .shell.no-service {
    grid-template-columns: 76px minmax(0, 1fr) minmax(420px, 32vw);
    grid-template-areas: "top top top" "sg sg sg" "rail center outputs" "status status status";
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
  .winsep { width: 1px; height: 24px; background: var(--bd); flex-shrink: 0; }
  .brand strong { font-size: 17px; }
  .logo { width: 32px; height: 32px; flex-shrink: 0; display: block; }
  .search {
    flex: 1; max-width: 560px; margin: 0 auto; justify-content: flex-start;
    background: var(--bg); color: var(--dim); font-weight: 400; border: 1px solid var(--bd);
  }
  .search span { flex: 1; text-align: left; }
  kbd { background: var(--s3); color: var(--mu); border-radius: 6px; padding: 2px 7px; font: 600 11px inherit; }
  .right { display: flex; gap: 6px; align-items: center; }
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
  .wide { grid-column: 2 / -1; grid-row: 3; min-width: 0; min-height: 0; }
  .grow { flex: 1; }
  .lite {
    height: 24px; padding: 0 10px; border-radius: 999px; font-size: 11px; font-weight: 700;
    background: color-mix(in srgb, var(--warn) 16%, transparent); color: var(--warn);
  }
  /* Ponto piscando: lembra que o registro está crescendo. */
  .dbg { gap: 6px; flex-shrink: 0; }
  .dbg i { width: 7px; height: 7px; border-radius: 50%; background: var(--warn); }

  .corner { position: fixed; right: 20px; bottom: 20px; z-index: 20; display: flex; flex-direction: column; align-items: flex-end; gap: 8px; }
  .corner.sbar { bottom: 44px; }
  .pending { display: flex; flex-direction: column; gap: 8px; }
  .req { display: flex; align-items: center; gap: 12px; padding: 12px 12px 12px 16px; border-radius: 14px;
    background: var(--s2); border: 1px solid var(--pr); box-shadow: 0 10px 30px rgba(0,0,0,.4); }
  .req :global(svg) { color: var(--pr-l); }
  .what { display: flex; flex-direction: column; min-width: 180px; }
  .what span { color: var(--mu); font-size: 12px; }
  .toast.info { border-color: var(--ok, #2bd68a); }
  /* Por cima da barra de status. */
  .toast.sbar { bottom: 52px; }
  .toast {
    position: fixed; left: 50%; bottom: 24px; transform: translateX(-50%);
    background: var(--s3); border: 1px solid var(--live); color: var(--tx);
    padding: 12px 18px; border-radius: 12px; box-shadow: 0 10px 30px rgba(0,0,0,.4);
  }
</style>
