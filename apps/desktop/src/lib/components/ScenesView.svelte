<script lang="ts">
  // Cenas (prancha 14): cada telão que segue as cenas tem a sua Prévia e o seu
  // Ar, como numa mesa de corte. Monta na prévia e manda ao ar.
  import { onMount } from "svelte";
  import { live } from "../live.svelte";
  import { api, inNet, type OutputConfig, type WaitingSource } from "../api";
  import { browsers } from "../browsers.svelte";
  import { browserIdOf, shortUrl, sourceKind, SOURCE_DETAIL } from "../sources";
  import BrowserControl from "./BrowserControl.svelte";
  import AddSource, { ADD_KINDS, type AddKind } from "./AddSource.svelte";
  import SceneMixer from "./SceneMixer.svelte";
  import SoundBar from "./SoundBar.svelte";
  import { mediaChannel, sourceSound, type SourceLevel } from "../channels.svelte";
  import { sound } from "../sound.svelte";
  import SourceSound from "./SourceSound.svelte";
  import { levels } from "../levels.svelte";
  import { screens } from "../screens.svelte";
  import { busOf, cameraOf, layer, slotLabel, usesCamera, type SceneDef } from "../scenes";
  import Icon from "./Icon.svelte";
  import { openMenu, type MenuEntry } from "../context.svelte";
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

  // Barra do fade: acompanha o arrasto; vale ao soltar.
  const FADE_MAX = 2000;
  let dragMs = $state<number | null>(null);
  const fadeMs = $derived(dragMs ?? bus?.transition_ms ?? 0);
  $effect(() => {
    void bus?.transition_ms;
    dragMs = null;
  });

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
  // As opções dos botões do cartão da fonte (celular se desliga no próprio celular).
  const canTurnOff = (id: string) => !inNet && sourceKind(id) !== "phone";
  const sourceOptions = (id: string): MenuEntry[] => canTurnOff(id) ? [
    !!browserIdOf(id) && { label: "Mexer na página", icon: "globe", run: () => (pageOpen = browserIdOf(id)) },
    { label: "Desligar", icon: "x", run: () => turnOff(id) },
  ] : [];
  const canRetry = (w: WaitingSource) => !w.device.startsWith("janela:") && !w.device.startsWith("tela:") && w.note !== "desconectada";
  const waitingOptions = (w: WaitingSource): MenuEntry[] => [
    canRetry(w) && { label: "Tentar de novo", icon: "restart", run: () => retry(w) },
    { label: "Esquecer", icon: "x", run: () => forgetSource(w) },
  ];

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
    return names.length ? `Em: ${names.join(", ")}` : "Fora do ar";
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

{#snippet sceneBar(sc: SceneDef, onAir: boolean)}
  {#each [sceneSound(sc, onAir)] as x}
    <div class="card-sound"><SoundBar level={x.level} status={x.status} name={x.name} /></div>
  {/each}
{/snippet}

{#snippet sourceBar(id: string)}
  {#each [sourceSound(id)] as x}
    {#if x}<SoundBar level={x.level} status={x.status} name="Som" />
    {:else}<SoundBar status={{ tone: "off", text: "Fonte sem som", dim: true }} />{/if}
  {/each}
{/snippet}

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
    <span class="hint">{tab === "autos" ? "Cada telão tem as suas automações." : "Cada telão tem sua própria cena. Monte na Prévia e mande para o Ar."}</span>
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
    <div class="bus">
      <div class="col">
        <div class="cap"><span class="lbl pv">Prévia</span> {preview?.name ?? "—"}</div>
        <div class="screen pv"><SceneRender scene={preview} cfg={out} motion={live.perf.live_thumbnails} /></div>
      </div>
      <div class="mid">
        <button class="cut" onclick={() => take(true)} title="Troca na hora">Corte</button>
        <button class="trans" onclick={() => take(false)} title="Troca com a transição">
          <Icon name="chevronRight" size={20} /> Transição
        </button>
        <span class="ms">{fadeMs ? `Fade · ${fadeMs} ms` : "Sem fade"}</span>
        <div class="tbar" style:--p={fadeMs / FADE_MAX}>
          <input type="range" min="0" max={FADE_MAX} step="100" value={fadeMs} aria-label="Duração da transição"
            oninput={(e) => (dragMs = Number(e.currentTarget.value))} onchange={(e) => setMs(Number(e.currentTarget.value))} />
        </div>
      </div>
      <div class="col">
        <div class="cap"><span class="lbl air">No ar · {out.name}</span> {program?.name ?? "—"}</div>
        <div class="screen air">
          <ScreenCopy id={out.scenes && !out.network && screens.open.includes(out.id) ? out.id : null}>
            <SceneRender scene={program} cfg={out} motion audible={false} />
          </ScreenCopy>
        </div>
      </div>
    </div>

    <div class="desk">
    <section class="panel pn-scenes">
      <div class="pn-head" title="Atalhos 1–{Math.min(9, s.scene_set.scenes.length)} · Alt + número vai direto ao ar · arraste para reordenar · toque duplo manda ao ar">
        <span class="label">Cenas</span>
        <span class="muted small">1–{Math.min(9, s.scene_set.scenes.length)} prévia · toque duplo: ao ar</span>
      </div>
      <div class="scenes">
        {#each s.scene_set.scenes as sc, i (sc.id)}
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
            {@render sceneBar(sc, bus.program === sc.id)}
            <div class="nm"><span>{sc.name}</span>{#if i < 9}<span class="num">{i + 1}</span>{/if}</div>
          </div>
        {/each}
        <button class="card new" onclick={newScene}><Icon name="plus" size={22} /> Nova cena</button>
      </div>
    </section>
    <section class="panel pn-sources">
      <div class="pn-head">
        <span class="label">Fontes</span>
        <span class="grow"></span>
        <div class="addwrap">
          <button class="sm" aria-haspopup="menu" aria-expanded={menuOpen} onclick={() => (menuOpen = !menuOpen)}>
            <Icon name="plus" size={14} /> Adicionar fonte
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
        {#each s.cameras.map((c) => ({ c, slot: s.scene_set.slots.indexOf(c.id) })) as { c, slot } (c.id)}
          <div class="src" role="group" aria-label={c.name} oncontextmenu={(e) => openMenu(e, sourceOptions(c.id))}>
            <div class="top">
              <span class="feed"><CameraFeed id={c.id} live={live.perf.live_thumbnails} cover /></span>
              <div class="info">
                <b>{c.name}</b>
                <span class="muted small">{SOURCE_DETAIL[sourceKind(c.id)]}{#if browsers.byCamera(c.id)} · {shortUrl(browsers.byCamera(c.id)!.state?.url || browsers.byCamera(c.id)!.url)}{/if}</span>
                <span class="small"><span class="dot ok"></span> conectada</span>
              </div>
            </div>
            {#if canTurnOff(c.id)}
              <div class="src-act">
                {#if browserIdOf(c.id)}
                  <button class="sm" onclick={() => (pageOpen = browserIdOf(c.id))}><Icon name="globe" size={13} /> Mexer na página</button>
                {/if}
                <button class="sm ghost" title="Desliga a fonte (ela não volta sozinha ao abrir o Lumen)" onclick={() => turnOff(c.id)}>Desligar</button>
              </div>
            {/if}
            <Select value={slot >= 0 ? String(slot) : ""} label="Vaga da câmera"
              onchange={(v) => {
                if (slot >= 0) send({ type: "set_camera_slot", slot, camera: null });
                if (v !== "") send({ type: "set_camera_slot", slot: Number(v), camera: c.id });
              }}
              options={[{ value: "", label: "Sem vaga" }, ...s.scene_set.slots.map((_, i) => ({ value: String(i), label: slotLabel(i) }))]} />
            {@render sourceBar(c.id)}
            {#if !inNet && (sourceKind(c.id) === "window" || sourceKind(c.id) === "screen")}<SourceSound id={c.id} screen={sourceKind(c.id) === "screen"} />{/if}
            <span class="muted small">{inScenes(c.id) ? usedIn(usesCam(c.id)) : "Em nenhuma cena: escolha uma vaga ou ponha numa cena (Editar cena › Adicionar)"}</span>
          </div>
        {/each}
        <div class="src">
          <div class="top">
            <span class="feed proj"><SceneRender scene={s.scene_set.scenes.find((x) => x.template === "projecao") ?? null} /></span>
            <div class="info">
              <b>Projeção</b>
              <span class="muted small">Saída do Lumen (interna)</span>
              <span class="small"><span class="dot ok"></span> 0 ms</span>
            </div>
          </div>
          {#each [mediaChannel(false), mediaChannel(true)] as m (m?.id)}
            {#if m}<SoundBar level={m.level} status={m.status} name={m.name} />{/if}
          {/each}
          <span class="muted small">{usedIn(usesProjection)}</span>
        </div>
        {#each waiting as w (w.device)}
          <div class="src off" role="group" aria-label={w.name} oncontextmenu={(e) => openMenu(e, waitingOptions(w))}>
            <div class="top">
              <span class="feed empty"><Icon name={w.device.startsWith("web:") ? "globe" : w.device.startsWith("tela:") || w.device.startsWith("janela:") ? "monitor" : "camera"} size={22} /></span>
              <div class="info">
                <b>{w.name}</b>
                <span class="muted small">{SOURCE_DETAIL[sourceKind(w.camera)]}</span>
                <span class="small"><span class="dot"></span> {waitingText(w)}</span>
              </div>
            </div>
            <div class="src-act">
              {#if canRetry(w)}
                <button class="sm" onclick={() => retry(w)}>Tentar de novo</button>
              {/if}
              <button class="sm ghost" title="Não volta mais sozinha" onclick={() => forgetSource(w)}>Esquecer</button>
            </div>
          </div>
        {/each}
        {#each s.scene_set.slots as id, i}
          {#if id && !s.cameras.some((c) => c.id === id) && !waiting.some((w) => w.camera === id)}
            <div class="src off">
              <div class="top">
                <span class="feed empty"><Icon name="camera" size={22} /></span>
                <div class="info">
                  <b>{slotLabel(i)}</b>
                  <span class="muted small">desconectada</span>
                  <span class="small"><span class="dot"></span> —</span>
                </div>
              </div>
              <span class="muted small">Volta sozinha quando reconectar</span>
            </div>
          {/if}
        {/each}
      </div>
    </section>
    <section class="panel pn-sound">
      <div class="pn-head"><span class="label">Som</span></div>
      <SceneMixer />
    </section>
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
  /* As telas não passam de uns 30% da altura: os painéis de baixo ficam à vista. */
  .bus { display: grid; grid-template-columns: minmax(0, 1fr) 120px minmax(0, 1fr); gap: 16px; align-items: center; margin-top: 4px;
    width: 100%; max-width: calc(107vh + 152px); align-self: center; }
  .col { display: flex; flex-direction: column; gap: 10px; min-width: 0; }
  .cap { font-size: 13px; color: var(--mu); }
  .lbl { font-size: 12px; font-weight: 800; letter-spacing: 0.12em; text-transform: uppercase; margin-right: 10px; }
  .lbl.pv { color: var(--pr-l); }
  .lbl.air { color: var(--live); }
  .screen { border-radius: 10px; overflow: hidden; background: #000; }
  .screen.pv { box-shadow: 0 0 0 3px var(--pr); }
  .screen.air { box-shadow: 0 0 0 3px var(--live); }
  .mid { display: flex; flex-direction: column; align-items: center; gap: 12px; padding-top: 26px; }
  .cut, .trans { width: 112px; height: 52px; border-radius: 10px; font-size: 14px; font-weight: 700; }
  .cut { background: var(--s2); }
  .trans { height: 76px; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 2px;
    background: var(--pr); color: #fff; }
  .ms { font-size: 11px; color: var(--mu); }
  /* Desenhada aqui: em pé, o WebKit pinta a parte cheia a partir do topo, longe da bolinha. */
  .tbar { position: relative; width: 22px; height: 110px; }
  .tbar::before { content: ""; position: absolute; inset: 0 8px; border-radius: 3px;
    background: linear-gradient(to top, var(--pr) calc(10px + var(--p) * (100% - 20px)), var(--s3) 0); }
  .tbar input { -webkit-appearance: none; appearance: none; position: absolute; inset: 0; writing-mode: vertical-lr; direction: rtl;
    width: 22px; height: 110px; margin: 0; padding: 0; border: 0; background: none; cursor: pointer; }
  .tbar input::-webkit-slider-thumb { -webkit-appearance: none; width: 20px; height: 20px; border-radius: 50%; background: #fff;
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.35); }
  .tbar input:focus-visible { outline: 2px solid var(--pr); outline-offset: 2px; border-radius: 11px; }
  .label { font-size: 12px; font-weight: 800; letter-spacing: 0.14em; color: var(--mu); text-transform: uppercase; }
  .small { font-size: 12px; }
  /* Cenas, fontes e som lado a lado; em janela estreita, empilham. */
  .desk { display: grid; grid-template-columns: minmax(0, 1.25fr) minmax(0, 1fr) minmax(0, auto); gap: 14px; align-items: start; margin-top: 10px; }
  .panel { display: flex; flex-direction: column; gap: 10px; min-width: 0; padding: 12px; border-radius: 14px; background: var(--s1); border: 1px solid var(--bd); }
  .pn-head { display: flex; align-items: center; gap: 10px; min-height: 32px; }
  .pn-head .muted { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .pn-sound { max-width: 380px; }
  @container (max-width: 1040px) {
    .desk { grid-template-columns: minmax(0, 1fr) minmax(0, auto); }
    .pn-scenes { grid-column: 1 / -1; }
    .pn-sound { max-width: 300px; }
  }
  @container (max-width: 640px) {
    .desk { grid-template-columns: minmax(0, 1fr); }
    .pn-sound { max-width: none; }
  }
  .card-sound { padding: 8px 4px 0; }
  .scenes { display: grid; grid-template-columns: repeat(auto-fill, minmax(160px, 1fr)); gap: 10px; }
  .card { display: flex; flex-direction: column; gap: 0; padding: 6px; border-radius: 12px; background: var(--s2); cursor: pointer; min-width: 0;
    border: 2px solid transparent; text-align: left; }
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
  .nm { display: flex; justify-content: space-between; align-items: center; padding: 6px 4px 2px; font-size: 13px; font-weight: 600; }
  .num { color: var(--dim); font-size: 12px; }
  .card.new { align-items: center; justify-content: center; gap: 8px; min-height: 150px; height: auto; color: var(--mu);
    border: 2px dashed var(--bd); background: transparent; flex-direction: row; }
  .addwrap { position: relative; }
  .menu-veil { position: fixed; inset: 0; z-index: 20; }
  .addmenu { position: absolute; right: 0; top: calc(100% + 6px); z-index: 21; width: 300px; display: flex; flex-direction: column;
    padding: 6px; border-radius: 12px; background: var(--s2); border: 1px solid var(--bd); box-shadow: 0 12px 32px rgba(0, 0, 0, 0.45); }
  .addmenu button { display: flex; align-items: center; gap: 12px; padding: 8px 10px; height: auto; background: none; text-align: left; border-radius: 8px; }
  .addmenu button:hover, .addmenu button:focus-visible { background: var(--s3); }
  .am-tx { display: flex; flex-direction: column; gap: 2px; }
  .am-tx b { font-size: 13px; }
  .am-tx small { font-size: 12px; color: var(--mu); }
  .src-act { display: flex; gap: 8px; }
  .pg { width: min(1280px, 94vw); height: min(860px, 92vh); padding: 0; background: var(--s1); color: var(--tx);
    border: 1px solid var(--bd); border-radius: 16px; display: flex; flex-direction: column; }
  .pg:not([open]) { display: none; }
  .pg::backdrop { background: rgba(0, 0, 0, 0.6); }
  .pg header { display: flex; align-items: center; gap: 10px; padding: 16px 20px 8px; }
  .pg h2 { margin: 0; flex: 1; font-size: 18px; }
  .pg-close { width: 36px; padding: 0; }
  .pg-body { flex: 1; min-height: 0; padding: 0 20px 20px; display: flex; flex-direction: column; }
  .sources { display: grid; grid-template-columns: repeat(auto-fill, minmax(240px, 1fr)); gap: 10px; }
  .src { display: flex; flex-direction: column; gap: 10px; min-width: 0; padding: 8px 10px 12px 8px; border-radius: 12px; background: var(--s2); }
  .src.off { opacity: 0.7; }
  .top { display: flex; gap: 12px; }
  .feed { display: block; width: 104px; flex: none; aspect-ratio: 16 / 9; border-radius: 6px; overflow: hidden; background: #000; }
  .feed.empty { display: grid; place-items: center; color: var(--dim); }
  .info { display: flex; flex-direction: column; gap: 4px; min-width: 0; }
  .info b { font-size: 14px; }
  .src :global(.ui-select) { height: 32px; font-size: 12px; }
  .sm { height: 32px; padding: 0 12px; font-size: 12px; display: inline-flex; align-items: center; gap: 6px; }
</style>
