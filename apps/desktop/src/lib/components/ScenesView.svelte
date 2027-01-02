<script lang="ts">
  // Cenas (prancha 14): cada telão que segue as cenas tem a sua Prévia e o seu
  // Ar, como numa mesa de corte. Monta na prévia e manda ao ar.
  import { onMount } from "svelte";
  import { live } from "../live.svelte";
  import { api, inNet, type OutputConfig, type WaitingSource } from "../api";
  import { browsers } from "../browsers.svelte";
  import { browserIdOf, shortUrl, sourceKind, SOURCE_DETAIL, type SourceKind } from "../sources";
  import BrowserControl from "./BrowserControl.svelte";
  import AddSource, { ADD_KINDS, type AddKind } from "./AddSource.svelte";
  import SceneMixer from "./SceneMixer.svelte";
  import SoundBar from "./SoundBar.svelte";
  import Meter from "./Meter.svelte";
  import { mediaChannel, sourceSound, type SourceLevel } from "../channels.svelte";
  import { sound } from "../sound.svelte";
  import SourceSound from "./SourceSound.svelte";
  import { levels } from "../levels.svelte";
  import { screens } from "../screens.svelte";
  import { busOf, cameraOf, layer, slotLabel, usesCamera, type SceneDef } from "../scenes";
  import Icon from "./Icon.svelte";
  import { openMenu, openMenuAt, type MenuEntry } from "../context.svelte";
  import SceneRender from "./SceneRender.svelte";
  import ScreenCopy from "./ScreenCopy.svelte";
  import CameraFeed from "./CameraFeed.svelte";
  import SceneAutos from "./SceneAutos.svelte";
  import SceneEditor from "./SceneEditor.svelte";
  import Select from "./Select.svelte";

  const s = $derived(live.state);
  $effect(() => screens.init());
  $effect(() => levels.watch());
  $effect(() => levels.watchComputer());
  // Os aparelhos de som, para saber se cada canal tem por onde sair.
  onMount(() => {
    sound.init();
    const t = setInterval(() => void sound.refresh(), 5000);
    return () => clearInterval(t);
  });

  // Telões: os de apresentação (os que seguem as cenas primeiro).
  const outputs = $derived(screens.list.filter((o) => o.role === "presentation"));
  let picked = $state(localStorage.getItem("lumen-scenes-output") ?? "");
  const out = $derived(
    outputs.find((o) => o.id === picked) ?? outputs.find((o) => o.scenes) ?? outputs[0] ?? null,
  );
  const pick = (id: string) => {
    picked = id;
    localStorage.setItem("lumen-scenes-output", id);
  };
  const bus = $derived(s && out ? busOf(s, out.id) : null);
  const scene = (id: string | undefined) => s?.scene_set.scenes.find((x) => x.id === id) ?? null;
  const preview = $derived(scene(bus?.preview));
  const program = $derived(scene(bus?.program));

  const send = (cmd: Parameters<typeof live.send>[0]) => live.send(cmd);
  const toPreview = (id: string) => out && send({ type: "scene_preview", output: out.id, scene: id });
  const toAir = (id: string) => out && send({ type: "scene_program", output: out.id, scene: id });
  const take = (cut: boolean) => out && send({ type: "scene_take", output: out.id, cut });
  const setMs = (ms: number) => out && send({ type: "set_scene_transition", output: out.id, ms });

  let tab = $state<"scenes" | "autos">("scenes");

  // Duração da transição (a do telão escolhido; um valor fora da lista continua aparecendo).
  const FADES = [0, 100, 200, 300, 400, 500, 600, 700, 800, 900, 1000, 1200, 1500, 2000];
  const fadeOptions = $derived(
    [...new Set([...FADES, bus?.transition_ms ?? 0])].sort((a, b) => a - b)
      .map((ms) => ({ value: ms, label: ms ? `Fade ${ms} ms` : "Sem fade" })),
  );

  async function follow(o: OutputConfig) {
    try {
      await screens.save(screens.list.map((x) => (x.id === o.id ? { ...x, scenes: true } : x)));
    } catch (e) {
      live.showError(String(e));
    }
  }

  // ---- Editor ----
  let editing = $state<{ scene: SceneDef; isNew: boolean } | null>(null);
  function newScene() {
    const id = `cena-${Math.random().toString(36).slice(2, 7)}`;
    editing = {
      isNew: true,
      scene: { id, name: "Nova cena", template: null, auto: [], layers: [layer("projecao", { type: "projection" }, 0, 0, 100, 100)] },
    };
  }

  const edit = (sc: SceneDef) => (editing = { scene: $state.snapshot(sc) as SceneDef, isNew: false });
  function removeScene(sc: SceneDef) {
    if (confirm(`Apagar a cena “${sc.name}”?`)) send({ type: "delete_scene", id: sc.id });
  }
  const sceneOptions = (sc: SceneDef): MenuEntry[] => [
    { label: "Pôr no ar", icon: "play", run: () => toAir(sc.id) },
    { label: "Pôr na prévia", icon: "eye", run: () => toPreview(sc.id) },
    "-",
    { label: "Editar", icon: "edit", run: () => edit(sc) },
    { label: "Apagar", icon: "trash", danger: true, run: () => removeScene(sc) },
  ];

  // ---- Arrastar para reordenar ----
  let dragging = $state<string | null>(null);
  let over = $state<number | null>(null);
  function drop(i: number) {
    if (dragging) send({ type: "move_scene", id: dragging, to: i });
    dragging = null;
    over = null;
  }

  // ---- Fontes ----
  // "Adicionar fonte" abre a lista de tipos (como o "+" do OBS); o tipo
  // escolhido abre a janela de configurar (AddSource).
  let menuOpen = $state(false);
  let adding = $state<AddKind | null>(null);
  const kinds = $derived(ADD_KINDS.filter((k) => !inNet || !k.pc));
  function startAdd(k: AddKind) {
    menuOpen = false;
    adding = k;
  }
  // Fontes guardadas que ainda não voltaram (janela de um programa fechado,
  // câmera desconectada): voltam sozinhas; aqui dá para esquecer.
  let waiting = $state<WaitingSource[]>([]);
  const loadWaiting = () => {
    if (!inNet) api.waitingSources().then((w) => (waiting = w)).catch(() => {});
  };
  $effect(() => {
    void (s?.cameras ?? []).map((c) => c.id).join();
    loadWaiting();
  });
  // Enquanto falta alguma, o motivo muda (o cabo voltou, mas outro programa está usando).
  const missing = $derived(waiting.length > 0);
  $effect(() => {
    if (!missing) return;
    const t = setInterval(loadWaiting, 3000);
    return () => clearInterval(t);
  });
  const waitingText = (w: WaitingSource) =>
    w.device.startsWith("janela:") ? "esperando a janela abrir (volta sozinha)"
    : w.device.startsWith("tela:") ? "esperando a tela (volta sozinha)"
    : w.device.startsWith("web:") ? "a página não abriu"
    : w.note === "desconectada" ? "desconectada (volta sozinha ao ligar o cabo)"
    : w.note?.startsWith("A câmera não abriu") ? "não abriu: confira o cabo e se outro programa está usando"
    : (w.note ?? "abrindo a câmera…");
  async function retry(w: WaitingSource) {
    try {
      if (w.device.startsWith("web:")) await api.browserSetOn(w.device.slice(4), true);
      else await api.setLocalCamera(w.device, w.name, true);
    } catch (e) {
      live.showError(String(e));
    }
  }
  async function forgetSource(w: WaitingSource) {
    await api.forgetSource(w.device).catch((e) => live.showError(String(e)));
    waiting = waiting.filter((x) => x.device !== w.device);
  }
  // Navegador embutido: páginas salvas; ligada vira câmera.
  onMount(() => {
    if (!inNet) browsers.start();
  });
  // Janela para mexer na página.
  let pageOpen = $state<string | null>(null);
  const pageInfo = $derived(pageOpen ? (browsers.list?.sources.find((b) => b.id === pageOpen) ?? null) : null);
  let pageDialog: HTMLDialogElement | undefined = $state();
  $effect(() => {
    if (pageInfo && pageDialog && !pageDialog.open) pageDialog.showModal();
  });
  const closePage = () => {
    pageDialog?.close();
    pageOpen = null;
  };
  /** Fonte deste computador que dá para desligar no cartão. */
  async function turnOff(id: string) {
    const kind = sourceKind(id);
    const web = browserIdOf(id);
    try {
      if (web) await api.browserSetOn(web, false);
      else if (kind === "screen" || kind === "window") await api.setScreenSource(id.replace(/^pc-(tela|janela)-/, "$1:"), "", false);
      else if (kind === "pc") {
        const cam = (await api.localCameras()).find((c) => c.id === id);
        if (cam) await api.setLocalCamera(cam.device, cam.name, false);
      }
    } catch (e) {
      live.showError(String(e));
    }
  }
  // Opções do "⋯" e do botão direito na fonte (celular se desliga no próprio celular).
  const canTurnOff = (id: string) => !inNet && sourceKind(id) !== "phone";
  const slotOf = (id: string) => s?.scene_set.slots.indexOf(id) ?? -1;
  function setSlot(id: string, to: number | null) {
    const from = slotOf(id);
    if (from >= 0) send({ type: "set_camera_slot", slot: from, camera: null });
    if (to !== null) send({ type: "set_camera_slot", slot: to, camera: id });
  }
  const sourceOptions = (id: string): MenuEntry[] => [
    !!browserIdOf(id) && canTurnOff(id) && { label: "Mexer na página", icon: "globe", run: () => (pageOpen = browserIdOf(id)) },
    "-",
    // A marcada é a vaga de agora.
    { label: "Sem vaga", icon: slotOf(id) < 0 ? "check" : undefined, run: () => setSlot(id, null) },
    ...(s?.scene_set.slots ?? []).map((_, i) => ({ label: slotLabel(i), icon: slotOf(id) === i ? "check" : undefined, run: () => setSlot(id, i) })),
    "-",
    canTurnOff(id) && { label: "Desligar (não volta sozinha)", icon: "x", run: () => turnOff(id) },
  ];
  const canRetry = (w: WaitingSource) => !w.device.startsWith("janela:") && !w.device.startsWith("tela:") && w.note !== "desconectada";
  const waitingOptions = (w: WaitingSource): MenuEntry[] => [
    canRetry(w) && { label: "Tentar de novo", icon: "restart", run: () => retry(w) },
    { label: "Esquecer", icon: "x", run: () => forgetSource(w) },
  ];
  // Vagas com uma câmera que não está aqui (um celular que saiu, por exemplo).
  const lostSlots = $derived(
    (s?.scene_set.slots ?? [])
      .map((id, i) => ({ id, i }))
      .filter(({ id }) => id && !s!.cameras.some((c) => c.id === id) && !waiting.some((w) => w.camera === id)),
  );
  const lost = $derived(waiting.length + lostSlots.length);
  const lostText = $derived.by(() => {
    const cameras = waiting.every((w) => !/^(web|tela|janela):/.test(w.device));
    if (lost === 1) return cameras ? "1 câmera desconectada" : "1 fonte fora";
    return `${lost} ${cameras ? "câmeras desconectadas" : "fontes fora"}`;
  });
  let showLost = $state(false);

  // O que a linha de cada fonte mostra.
  const SHORT: Record<SourceKind, string> = { phone: "Celular", pc: "Webcam", screen: "Tela", window: "Janela", browser: "Navegador" };
  const sourceRow = (c: { id: string; name: string }) => ({
    c,
    slot: slotOf(c.id),
    web: browsers.byCamera(c.id),
    used: inScenes(c.id) ? usedIn(usesCam(c.id)) : "",
    pcSound: !inNet && (sourceKind(c.id) === "window" || sourceKind(c.id) === "screen"),
  });

  // Em quais telões uma vaga (ou a projeção) está no ar agora.
  function usedIn(test: (sc: SceneDef) => boolean) {
    if (!s) return "";
    const names = screens.list
      .filter((o) => o.scenes)
      .filter((o) => {
        const sc = scene(busOf(s, o.id).program);
        return sc && test(sc);
      })
      .map((o) => o.name);
    return names.length ? `No ar em: ${names.join(", ")}` : "";
  }
  const usesCam = (id: string) => (sc: SceneDef) => !!s && sc.layers.some(usesCamera(s.scene_set, id));
  const inScenes = (id: string) => !!s && s.scene_set.scenes.some(usesCam(id));
  const usesProjection = (sc: SceneDef) => sc.layers.some((l) => l.visible && l.type === "projection");

  // O som que a cena traz. No ar: o que está saindo agora; fora dele: o que vai sair quando entrar.
  function sceneSound(sc: SceneDef, onAir: boolean): SourceLevel {
    const ids = s ? sc.layers.filter((l) => l.visible && l.type === "camera").map((l) => cameraOf(s.scene_set, l)) : [];
    const own = ids.flatMap((id) => (id ? (sourceSound(id) ?? []) : []));
    const media = [mediaChannel(false), mediaChannel(true)].flatMap((m) => m ?? []);
    if (onAir) {
      const out = [...media, ...own].filter((x) => !x.status.dim && x.level > 0.02).sort((a, b) => b.level - a.level)[0];
      if (out) return { name: out.name, level: out.level, status: out.status };
    }
    if (own.length) return own.sort((a, b) => b.level - a.level)[0];
    if (usesProjection(sc) && media.length) {
      const ok = media.find((m) => m.status.tone === "ok") ?? media[0];
      return { name: "Vídeo e música", level: 0, status: ok.status };
    }
    return { name: "", level: 0, status: { tone: "off", text: "Sem som", dim: true } };
  }

  function onKey(e: KeyboardEvent) {
    if (editing || tab !== "scenes" || e.ctrlKey || e.metaKey) return;
    const t = e.target as HTMLElement;
    if (t.closest("input, textarea, select, [contenteditable], [role=combobox]") || document.querySelector("dialog[open]")) return;
    const n = Number(e.key);
    const sc = Number.isInteger(n) && n >= 1 ? s?.scene_set.scenes[n - 1] : null;
    if (!sc) return;
    e.preventDefault();
    e.stopPropagation();
    // 1–9 põe na prévia; Alt + número manda direto ao ar.
    if (e.altKey) toAir(sc.id);
    else toPreview(sc.id);
  }
</script>

<svelte:window onkeydown={onKey} />

{#if editing}
  <SceneEditor scene={editing.scene} isNew={editing.isNew} output={out} onclose={() => (editing = null)} />
{:else}
<div class="view scroll">
  <div class="head">
    <h1>Cenas</h1>
    <div class="seg2" role="tablist">
      <button role="tab" aria-selected={tab === "scenes"} class={{ on: tab === "scenes" }} onclick={() => (tab = "scenes")}>Mesa</button>
      <button role="tab" aria-selected={tab === "autos"} class={{ on: tab === "autos" }} onclick={() => (tab = "autos")}>Automações</button>
    </div>
    <div class="tabs">
      {#each outputs as o (o.id)}
        <button class={["tab", { on: out?.id === o.id }]} onclick={() => pick(o.id)}>
          <span class={["dot", { ok: screens.open.includes(o.id) || o.network, off: !o.scenes }]}></span>{o.name}
        </button>
      {/each}
    </div>
    {#if tab === "autos"}<span class="hint">Cada telão tem as suas automações.</span>{/if}
  </div>

  {#if s && out && bus}
    {#if !out.scenes}
      <div class="banner">
        <Icon name="monitor" size={16} />
        <span class="grow"><b>{out.name}</b> mostra a projeção de sempre. Ligue as cenas para montar câmera, projeção e nome.</span>
        <button class="primary sm" onclick={() => follow(out)}>Usar cenas neste telão</button>
      </div>
    {/if}

    {#if tab === "autos"}
      <SceneAutos output={out} />
    {:else}
    <div class="mesa">
    <div class="main">
    <section class="panel">
    <div class="bus">
      <div class="col">
        <div class="cap"><span class="lbl pv">Prévia</span> {preview?.name ?? "—"}</div>
        <div class="screen pv"><SceneRender scene={preview} cfg={out} motion={live.perf.live_thumbnails} /></div>
      </div>
      <div class="mid">
        <button class="trans" onclick={() => take(false)} title="Troca com a transição">
          Transição <Icon name="chevronRight" size={18} />
        </button>
        <button class="cut" onclick={() => take(true)} title="Troca na hora">Corte</button>
        <Select value={bus.transition_ms} label="Duração da transição" options={fadeOptions} onchange={(v) => setMs(v)} />
      </div>
      <div class="col">
        <div class="cap" title={out.name}><span class="lbl air">No ar</span> {program?.name ?? "—"}</div>
        <div class="screen air">
          <ScreenCopy id={out.scenes && !out.network && screens.open.includes(out.id) ? out.id : null}>
            <SceneRender scene={program} cfg={out} motion audible={false} />
          </ScreenCopy>
        </div>
      </div>
    </div>
    </section>

    <section class="panel">
      <div class="pn-head" title="Atalhos 1–{Math.min(9, s.scene_set.scenes.length)} · Alt + número vai direto ao ar · arraste para reordenar">
        <span class="label">Cenas</span>
        <span class="muted small">clique: prévia · dois cliques: ao ar</span>
      </div>
      <div class="scenes">
        {#each s.scene_set.scenes as sc, i (sc.id)}
          {#each [sceneSound(sc, bus.program === sc.id)] as x}
          <div
            class={["card", { pv: bus.preview === sc.id, air: bus.program === sc.id, over: over === i && dragging !== sc.id }]}
            role="button"
            tabindex="0"
            draggable="true"
            ondragstart={() => (dragging = sc.id)}
            ondragover={(e) => { e.preventDefault(); over = i; }}
            ondragleave={() => over === i && (over = null)}
            ondrop={() => drop(i)}
            ondragend={() => { dragging = null; over = null; }}
            onclick={() => toPreview(sc.id)}
            ondblclick={() => toAir(sc.id)}
            oncontextmenu={(e) => openMenu(e, sceneOptions(sc))}
            onkeydown={(e) => e.key === "Enter" && toPreview(sc.id)}>
            <div class="thumb">
              <SceneRender scene={sc} cfg={out} />
              {#if bus.program === sc.id}<span class="badge air">No ar</span>
              {:else if bus.preview === sc.id}<span class="badge pv">Prévia</span>{/if}
              <button class="edit" title="Editar cena" onclick={(e) => { e.stopPropagation(); edit(sc); }}>
                <Icon name="edit" size={14} />
              </button>
            </div>
            <div class="card-sound" title={x.name ? `Som: ${x.name} · ${x.status.text.toLowerCase()}` : x.status.text}>
              <Meter level={x.level} dim={x.status.dim} label={`Som de ${sc.name}: ${x.status.text}`} />
            </div>
            <div class="nm">
              {#if i < 9}<span class="num">{i + 1}</span>{/if}
              <span class="nm-t">{sc.name}</span>
              {#if x.status.tone === "bad" || x.status.tone === "wait"}<span class={["warn", x.status.tone]}>{x.status.text.toLowerCase()}</span>{/if}
            </div>
          </div>
          {/each}
        {/each}
        <button class="card new" onclick={newScene}><Icon name="plus" size={18} /> Nova cena</button>
      </div>
    </section>
    </div>

    <div class="side">
    <section class="panel">
      <div class="pn-head"><span class="label">Som</span></div>
      <SceneMixer />
    </section>

    <section class="panel">
      <div class="pn-head">
        <span class="label">Fontes</span>
        <span class="grow"></span>
        <div class="addwrap">
          <button class="sm" aria-haspopup="menu" aria-expanded={menuOpen} onclick={() => (menuOpen = !menuOpen)}>
            <Icon name="plus" size={14} /> Adicionar
          </button>
          {#if menuOpen}
            <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
            <div class="menu-veil" onclick={() => (menuOpen = false)}></div>
            <div class="addmenu" role="menu">
              {#each kinds as k (k.kind)}
                <button role="menuitem" onclick={() => startAdd(k.kind)}>
                  <Icon name={k.icon} size={16} />
                  <span class="am-tx"><b>{k.label}</b><small>{k.hint}</small></span>
                </button>
              {/each}
            </div>
          {/if}
        </div>
      </div>
      <div class="sources">
        {#each s.cameras.map(sourceRow) as { c, slot, web, used, pcSound } (c.id)}
          <div class="src" role="group" aria-label={c.name} oncontextmenu={(e) => openMenu(e, sourceOptions(c.id))}>
            <div class="top">
              <span class="feed"><CameraFeed id={c.id} live={live.perf.live_thumbnails} cover /></span>
              <div class="info">
                <b title={c.name}>{c.name}</b>
                <span class="muted small" title={web ? shortUrl(web.state?.url || web.url) : SOURCE_DETAIL[sourceKind(c.id)]}>
                  {SHORT[sourceKind(c.id)]} · {slot >= 0 ? slotLabel(slot) : "sem vaga"}{#if used}{" · "}<span class="onair" title={used}>no ar</span>{:else if !inScenes(c.id)}{" · "}<span title="Escolha uma vaga no ⋯ ou ponha numa cena (Editar cena › Adicionar)">em nenhuma cena</span>{/if}
                </span>
              </div>
              {#if browserIdOf(c.id) && canTurnOff(c.id)}
                <button class="sm" onclick={() => (pageOpen = browserIdOf(c.id))}>Mexer na página</button>
              {/if}
              <button class="sm ghost more" aria-label={`Opções: ${c.name}`} title="Vaga da câmera, desligar" onclick={(e) => openMenuAt(e, sourceOptions(c.id))}>⋯</button>
            </div>
            {#if pcSound}
              {#each [sourceSound(c.id)] as x}
                {#if x}<SoundBar level={x.level} status={x.status} name="Som" />{/if}
              {/each}
              <SourceSound id={c.id} screen={sourceKind(c.id) === "screen"} />
            {/if}
          </div>
        {/each}
        <div class="src">
          <div class="top">
            <span class="feed"><SceneRender scene={s.scene_set.scenes.find((x) => x.template === "projecao") ?? null} /></span>
            <div class="info">
              <b>Projeção</b>
              <span class="muted small">Saída do Lumen{#if usedIn(usesProjection)}{" · "}<span class="onair" title={usedIn(usesProjection)}>no ar</span>{/if}</span>
            </div>
          </div>
        </div>
      </div>
      {#if lost}
        <button class="lost" aria-expanded={showLost} onclick={() => (showLost = !showLost)}>
          <span>⚠ {lostText}</span><b>{showLost ? "Ocultar ▴" : "Ver ▸"}</b>
        </button>
        {#if showLost}
          <div class="sources">
            {#each waiting as w (w.device)}
              <div class="src" role="group" aria-label={w.name} oncontextmenu={(e) => openMenu(e, waitingOptions(w))}>
                <div class="top">
                  <div class="info">
                    <b title={w.name}>{w.name}</b>
                    <span class="muted small" title={w.note ?? ""}>{waitingText(w)}</span>
                  </div>
                  <button class="sm ghost more" aria-label={`Opções: ${w.name}`} title="Opções" onclick={(e) => openMenuAt(e, waitingOptions(w))}>⋯</button>
                </div>
              </div>
            {/each}
            {#each lostSlots as l (l.i)}
              <div class="src">
                <div class="info">
                  <b>{slotLabel(l.i)}</b>
                  <span class="muted small">desconectada: volta sozinha quando reconectar</span>
                </div>
              </div>
            {/each}
          </div>
        {/if}
      {/if}
    </section>
    </div>
    </div>
    {/if}
  {:else if s}
    <p class="muted">Nenhum telão de apresentação. Crie um em Telas e saídas.</p>
  {/if}
</div>
{/if}

{#if adding}
  <AddSource kind={adding} onclose={() => (adding = null)} />
{/if}

{#if pageInfo}
  <dialog class="pg" bind:this={pageDialog} oncancel={(e) => { e.preventDefault(); closePage(); }}>
    <header>
      <h2>{pageInfo.name}</h2>
      <button class="ghost pg-close" onclick={closePage} aria-label="Fechar"><Icon name="x" /></button>
    </header>
    <div class="pg-body"><BrowserControl src={pageInfo} /></div>
  </dialog>
{/if}

<style>
  .view { height: 100%; box-sizing: border-box; padding: 22px 40px 28px; display: flex; flex-direction: column; gap: 14px; }
  .view { container-type: inline-size; }
  .view > * { flex-shrink: 0; }
  .head { display: flex; align-items: center; gap: 22px; flex-wrap: wrap; }
  h1 { margin: 0 18px 0 0; font-size: 28px; font-weight: 800; }
  .seg2 { display: flex; gap: 4px; padding: 4px; border-radius: 10px; background: var(--s1); }
  .seg2 button { height: 32px; padding: 0 14px; border-radius: 7px; background: none; color: var(--mu); }
  .seg2 button.on { background: var(--pr); color: #fff; font-weight: 700; }
  .tabs { display: flex; gap: 8px; flex-wrap: wrap; }
  .tab { height: 40px; padding: 0 16px; display: flex; align-items: center; gap: 8px; border-radius: 10px; background: var(--s1);
    border: 2px solid transparent; font-size: 13px; color: var(--mu); }
  .tab.on { border-color: var(--pr); background: var(--s2); color: var(--tx); font-weight: 700; }
  .hint { font-size: 12px; color: var(--dim); }
  .dot { display: inline-block; width: 8px; height: 8px; border-radius: 50%; background: var(--dim); flex: none; }
  .dot.ok { background: var(--ok); }
  .dot.off { background: var(--dim); }
  .banner { display: flex; align-items: center; gap: 12px; padding: 12px 16px; border-radius: 12px; font-size: 13px;
    background: color-mix(in srgb, var(--pr) 14%, transparent); }
  .grow { flex: 1; }
  .small { font-size: 12px; }
  .label { font-size: 12px; font-weight: 800; letter-spacing: 0.14em; color: var(--mu); text-transform: uppercase; }
  /* À esquerda o que se usa o tempo todo (telas e cenas); à direita, som e fontes. Em janela estreita, a direita desce. */
  .mesa { display: grid; grid-template-columns: minmax(0, 1fr) clamp(320px, 24cqw, 392px); gap: 14px; align-items: start; }
  .main, .side { display: flex; flex-direction: column; gap: 14px; min-width: 0; }
  .panel { display: flex; flex-direction: column; gap: 10px; min-width: 0; padding: 14px; border-radius: 14px; background: var(--s1); border: 1px solid var(--bd); }
  .pn-head { display: flex; align-items: center; gap: 10px; min-height: 32px; }
  .pn-head .muted { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  /* As telas não passam de uns 30% da altura: as cenas ficam à vista. */
  .bus { display: grid; grid-template-columns: minmax(0, 1fr) 130px minmax(0, 1fr); gap: 16px; align-items: center;
    width: 100%; max-width: calc(110vh + 162px); align-self: center; padding: 3px; box-sizing: border-box; }
  .col { display: flex; flex-direction: column; gap: 10px; min-width: 0; }
  .cap { font-size: 13px; color: var(--mu); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .lbl { font-size: 12px; font-weight: 800; letter-spacing: 0.12em; text-transform: uppercase; margin-right: 8px; }
  .lbl.pv { color: var(--pr-l); }
  .lbl.air { color: var(--live); }
  .screen { border-radius: 10px; overflow: hidden; background: #000; }
  .screen.pv { box-shadow: 0 0 0 3px var(--pr); }
  .screen.air { box-shadow: 0 0 0 3px var(--live); }
  .mid { display: flex; flex-direction: column; align-items: stretch; gap: 10px; padding-top: 24px; min-width: 0; }
  .cut, .trans { border-radius: 10px; font-size: 14px; font-weight: 700; }
  .trans { height: 84px; display: flex; align-items: center; justify-content: center; gap: 4px; background: var(--pr); color: #fff; }
  .cut { height: 48px; background: var(--s2); }
  .mid :global(.ui-select) { height: 32px; font-size: 12px; }
  .scenes { display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: 12px; }
  .card { display: flex; flex-direction: column; gap: 0; padding: 4px; border-radius: 12px; cursor: pointer; min-width: 0;
    border: 2px solid transparent; background: none; text-align: left; }
  .card:hover { background: var(--s2); }
  .card.pv { border-color: var(--pr); }
  .card.air { border-color: var(--live); }
  .card.over { box-shadow: -4px 0 0 var(--pr-l); }
  .thumb { position: relative; border-radius: 8px; overflow: hidden; }
  .badge { position: absolute; left: 8px; top: 8px; padding: 3px 9px; border-radius: 999px; font-size: 11px; font-weight: 800;
    text-transform: uppercase; color: #fff; }
  .badge.pv { background: var(--pr); }
  .badge.air { background: var(--live); }
  .edit { position: absolute; right: 6px; top: 6px; width: 28px; height: 28px; padding: 0; display: grid; place-items: center;
    border-radius: 8px; background: rgba(0, 0, 0, 0.6); color: #fff; opacity: 0; }
  .card:hover .edit, .edit:focus-visible { opacity: 1; }
  .card-sound { padding: 6px 2px 0; }
  .nm { display: flex; align-items: center; gap: 8px; min-width: 0; padding: 6px 4px 2px; font-size: 13px; font-weight: 700; }
  .nm-t { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .num { color: var(--dim); }
  .warn { flex: none; padding: 1px 8px; border-radius: 999px; font-size: 11px; color: var(--tx); background: color-mix(in srgb, var(--warn) 24%, transparent); }
  .warn.bad { background: color-mix(in srgb, var(--live) 24%, transparent); }
  .card.new { align-items: center; justify-content: center; gap: 8px; min-height: 150px; height: auto; color: var(--mu);
    border: 2px dashed var(--bd); flex-direction: row; }
  .addwrap { position: relative; }
  .menu-veil { position: fixed; inset: 0; z-index: 20; }
  .addmenu { position: absolute; right: 0; top: calc(100% + 6px); z-index: 21; width: 300px; display: flex; flex-direction: column;
    padding: 6px; border-radius: 12px; background: var(--s2); border: 1px solid var(--bd); box-shadow: 0 12px 32px rgba(0, 0, 0, 0.45); }
  .addmenu button { display: flex; align-items: center; gap: 12px; padding: 8px 10px; height: auto; background: none; text-align: left; border-radius: 8px; }
  .addmenu button:hover, .addmenu button:focus-visible { background: var(--s3); }
  .am-tx { display: flex; flex-direction: column; gap: 2px; }
  .am-tx b { font-size: 13px; }
  .am-tx small { font-size: 12px; color: var(--mu); }
  .pg { width: min(1280px, 94vw); height: min(860px, 92vh); padding: 0; background: var(--s1); color: var(--tx);
    border: 1px solid var(--bd); border-radius: 16px; display: flex; flex-direction: column; }
  .pg:not([open]) { display: none; }
  .pg::backdrop { background: rgba(0, 0, 0, 0.6); }
  .pg header { display: flex; align-items: center; gap: 10px; padding: 16px 20px 8px; }
  .pg h2 { margin: 0; flex: 1; font-size: 18px; }
  .pg-close { width: 36px; padding: 0; }
  .pg-body { flex: 1; min-height: 0; padding: 0 20px 20px; display: flex; flex-direction: column; }
  .sources { display: flex; flex-direction: column; }
  .src { display: flex; flex-direction: column; gap: 8px; min-width: 0; padding: 9px 0; border-top: 1px solid var(--bd); }
  .top { display: flex; align-items: center; gap: 10px; min-width: 0; }
  .feed { display: block; width: 64px; flex: none; aspect-ratio: 16 / 9; border-radius: 5px; overflow: hidden; background: #000; }
  .info { flex: 1; display: flex; flex-direction: column; gap: 3px; min-width: 0; }
  .info b, .info > span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .info b { font-size: 14px; }
  .onair { color: var(--live); font-weight: 700; }
  .src :global(.ui-select) { height: 32px; font-size: 12px; }
  .sm { height: 32px; padding: 0 12px; font-size: 12px; display: inline-flex; align-items: center; gap: 6px; flex: none; }
  .more { width: 32px; padding: 0; justify-content: center; font-size: 16px; }
  .lost { display: flex; align-items: center; justify-content: space-between; gap: 10px; height: auto; padding: 10px 12px; border-radius: 10px;
    font-size: 13px; text-align: left; background: color-mix(in srgb, var(--warn) 18%, transparent); }
  .lost b { flex: none; font-size: 12px; }
  @container (max-width: 1080px) {
    .mesa { grid-template-columns: minmax(0, 1fr); }
    .side { display: grid; grid-template-columns: repeat(auto-fit, minmax(280px, 1fr)); align-items: start; }
  }
  @container (max-width: 620px) {
    .bus { grid-template-columns: minmax(0, 1fr); }
    .mid { padding-top: 0; }
  }
</style>
