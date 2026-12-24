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
  import AudioMixer from "./AudioMixer.svelte";
  import { screens } from "../screens.svelte";
  import { busOf, layer, slotLabel, usesCamera, type SceneDef } from "../scenes";
  import Icon from "./Icon.svelte";
  import SceneRender from "./SceneRender.svelte";
  import CameraFeed from "./CameraFeed.svelte";
  import SceneEditor from "./SceneEditor.svelte";
  import Select from "./Select.svelte";

  const s = $derived(live.state);
  $effect(() => screens.init());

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

  async function follow(o: OutputConfig) {
    try {
      await screens.save(screens.list.map((x) => (x.id === o.id ? { ...x, scenes: true } : x)));
    } catch (e) {
      live.showError(String(e));
    }
  }

  async function addStream() {
    const id = Math.random().toString(36).slice(2, 8);
    try {
      await screens.save([
        ...screens.list,
        {
          id, name: "Transmissão (OBS)", role: "presentation", monitor: null, auto_open: false, network: true,
          scenes: true, transparent: false, layers: { media: true, text: true, alerts: true, clock: false },
          safe_margin: 0, text_scale: 100,
        },
      ]);
      pick(id);
      live.showInfo("Saída criada: veja o endereço para o OBS em Telas e saídas.");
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
  $effect(() => {
    void (s?.cameras ?? []).map((c) => c.id).join();
    if (!inNet) api.waitingSources().then((w) => (waiting = w)).catch(() => {});
  });
  const waitingText = (w: WaitingSource) =>
    w.device.startsWith("janela:") ? "esperando a janela abrir (volta sozinha)"
    : w.device.startsWith("tela:") ? "esperando a tela (volta sozinha)"
    : w.device.startsWith("web:") ? "a página não abriu"
    : "a câmera não abriu";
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

  function onKey(e: KeyboardEvent) {
    if (editing || e.ctrlKey || e.metaKey) return;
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
    <div class="tabs">
      {#each outputs as o (o.id)}
        <button class={["tab", { on: out?.id === o.id }]} onclick={() => pick(o.id)}>
          <span class={["dot", { ok: screens.open.includes(o.id) || o.network, off: !o.scenes }]}></span>{o.name}
        </button>
      {/each}
      <button class="tab add" title="Nova saída para transmissão (OBS)" onclick={addStream}><Icon name="plus" size={14} /></button>
    </div>
    <span class="hint">Cada telão tem sua própria cena. Monte na Prévia e mande para o Ar.</span>
  </div>

  {#if s && out && bus}
    {#if !out.scenes}
      <div class="banner">
        <Icon name="monitor" size={16} />
        <span class="grow"><b>{out.name}</b> mostra a projeção de sempre. Ligue as cenas para montar câmera, projeção e nome.</span>
        <button class="primary sm" onclick={() => follow(out)}>Usar cenas neste telão</button>
      </div>
    {/if}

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
        <span class="ms">{bus.transition_ms ? `Fade · ${bus.transition_ms} ms` : "Sem fade"}</span>
        <input class="tbar" type="range" min="0" max="2000" step="100" value={bus.transition_ms}
          aria-label="Duração da transição" onchange={(e) => setMs(Number(e.currentTarget.value))} />
      </div>
      <div class="col">
        <div class="cap"><span class="lbl air">No ar · {out.name}</span> {program?.name ?? "—"}</div>
        <div class="screen air"><SceneRender scene={program} cfg={out} motion audible={false} /></div>
      </div>
    </div>

    <div class="row-head">
      <span class="label">Cenas</span>
      <span class="muted small">Atalhos 1–{Math.min(9, s.scene_set.scenes.length)} · Alt + número vai direto ao ar · arraste para reordenar · toque duplo manda ao ar</span>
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
          onkeydown={(e) => e.key === "Enter" && toPreview(sc.id)}>
          <div class="thumb">
            <SceneRender scene={sc} cfg={out} />
            {#if bus.program === sc.id}<span class="badge air">No ar</span>
            {:else if bus.preview === sc.id}<span class="badge pv">Prévia</span>{/if}
            <button class="edit" title="Editar cena" onclick={(e) => { e.stopPropagation(); editing = { scene: $state.snapshot(sc) as SceneDef, isNew: false }; }}>
              <Icon name="edit" size={14} />
            </button>
          </div>
          <div class="nm"><span>{sc.name}</span>{#if i < 9}<span class="num">{i + 1}</span>{/if}</div>
        </div>
      {/each}
      <button class="card new" onclick={newScene}><Icon name="plus" size={22} /> Nova cena</button>
    </div>

    <div class="row-head">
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
        <div class="src">
          <div class="top">
            <span class="feed"><CameraFeed id={c.id} live={live.perf.live_thumbnails} cover /></span>
            <div class="info">
              <b>{c.name}</b>
              <span class="muted small">{SOURCE_DETAIL[sourceKind(c.id)]}{#if browsers.byCamera(c.id)} · {shortUrl(browsers.byCamera(c.id)!.state?.url || browsers.byCamera(c.id)!.url)}{/if}</span>
              <span class="small"><span class="dot ok"></span> conectada</span>
            </div>
          </div>
          {#if !inNet && sourceKind(c.id) !== "phone"}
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
        <span class="muted small">{usedIn(usesProjection)}</span>
      </div>
      {#each waiting as w (w.device)}
        <div class="src off">
          <div class="top">
            <span class="feed empty"><Icon name={w.device.startsWith("web:") ? "globe" : w.device.startsWith("tela:") || w.device.startsWith("janela:") ? "monitor" : "camera"} size={22} /></span>
            <div class="info">
              <b>{w.name}</b>
              <span class="muted small">{SOURCE_DETAIL[sourceKind(w.camera)]}</span>
              <span class="small"><span class="dot"></span> {waitingText(w)}</span>
            </div>
          </div>
          <div class="src-act">
            {#if !w.device.startsWith("janela:") && !w.device.startsWith("tela:")}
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
    <div class="row-head"><span class="label">Mixer de áudio</span></div>
    <AudioMixer onopen={(id) => (pageOpen = id)} />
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
  .view > * { flex-shrink: 0; }
  .head { display: flex; align-items: center; gap: 22px; flex-wrap: wrap; }
  h1 { margin: 0 18px 0 0; font-size: 28px; font-weight: 800; }
  .tabs { display: flex; gap: 8px; flex-wrap: wrap; }
  .tab { height: 40px; padding: 0 16px; display: flex; align-items: center; gap: 8px; border-radius: 10px; background: var(--s1);
    border: 2px solid transparent; font-size: 13px; color: var(--mu); }
  .tab.on { border-color: var(--pr); background: var(--s2); color: var(--tx); font-weight: 700; }
  .tab.add { padding: 0 12px; }
  .hint { font-size: 12px; color: var(--dim); }
  .dot { display: inline-block; width: 8px; height: 8px; border-radius: 50%; background: var(--dim); flex: none; }
  .dot.ok { background: var(--ok); }
  .dot.off { background: var(--dim); }
  .banner { display: flex; align-items: center; gap: 12px; padding: 12px 16px; border-radius: 12px; font-size: 13px;
    background: color-mix(in srgb, var(--pr) 14%, transparent); }
  .grow { flex: 1; }
  .bus { display: grid; grid-template-columns: minmax(0, 1fr) 120px minmax(0, 1fr); gap: 16px; align-items: center; margin-top: 4px; }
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
  .tbar { writing-mode: vertical-lr; direction: rtl; width: 22px; height: 110px; accent-color: var(--pr); }
  .row-head { display: flex; align-items: center; gap: 16px; margin-top: 10px; }
  .label { font-size: 12px; font-weight: 800; letter-spacing: 0.14em; color: var(--mu); text-transform: uppercase; }
  .small { font-size: 12px; }
  .scenes { display: grid; grid-auto-flow: column; grid-auto-columns: minmax(190px, 238px); gap: 14px; overflow-x: auto; padding: 3px 3px 8px; }
  .card { display: flex; flex-direction: column; gap: 0; padding: 6px; border-radius: 12px; background: var(--s1); cursor: pointer;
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
  .nm { display: flex; justify-content: space-between; align-items: center; padding: 10px 6px 6px; font-size: 13px; font-weight: 600; }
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
  .sources { display: grid; grid-template-columns: repeat(auto-fill, minmax(300px, 1fr)); gap: 14px; }
  .src { display: flex; flex-direction: column; gap: 10px; padding: 8px 10px 12px 8px; border-radius: 12px; background: var(--s1); }
  .src.off { opacity: 0.7; }
  .top { display: flex; gap: 12px; }
  .feed { display: block; width: 140px; flex: none; aspect-ratio: 16 / 9; border-radius: 6px; overflow: hidden; background: #000; }
  .feed.empty { display: grid; place-items: center; color: var(--dim); }
  .info { display: flex; flex-direction: column; gap: 4px; min-width: 0; }
  .info b { font-size: 14px; }
  .src :global(.ui-select) { height: 32px; font-size: 12px; }
  .sm { height: 32px; padding: 0 12px; font-size: 12px; display: inline-flex; align-items: center; gap: 6px; }
</style>
