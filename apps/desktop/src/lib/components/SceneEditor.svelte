<script lang="ts">
  // Editor de cena (prancha 15): camadas arrastáveis num quadro 1920×1080,
  // layouts rápidos, vagas de câmera, automação e propriedades da camada.
  import type { OutputConfig, Slide } from "../api";
  import { live } from "../live.svelte";
  import {
    SLOTS, layer, layerTitle, slotLabel, templates, triggerLabel,
    type Enter, type Fit, type Layer, type LayerKind, type SceneDef, type Strength, type Trigger,
  } from "../scenes";
  import Icon from "./Icon.svelte";
  import SceneRender from "./SceneRender.svelte";

  let { scene, isNew, output, onclose }: { scene: SceneDef; isNew: boolean; output: OutputConfig | null; onclose: () => void } =
    $props();

  const s = $derived(live.state!);
  // svelte-ignore state_referenced_locally
  let draft = $state<SceneDef>(JSON.parse(JSON.stringify(scene)));
  // svelte-ignore state_referenced_locally
  const saved = JSON.stringify(scene);
  const dirty = $derived(isNew || JSON.stringify(draft) !== saved);
  // svelte-ignore state_referenced_locally
  let selected = $state<string | null>(scene.layers.find((l) => l.type === "camera")?.id ?? scene.layers[scene.layers.length - 1]?.id ?? null);
  const sel = $derived(draft.layers.find((l) => l.id === selected) ?? null);

  // ---- Desfazer ----
  let history = $state<string[]>([]);
  const remember = () => (history = [...history.slice(-49), JSON.stringify(draft)]);
  function undo() {
    const last = history[history.length - 1];
    if (!last) return;
    history = history.slice(0, -1);
    draft = JSON.parse(last);
  }
  function change(fn: () => void) {
    remember();
    fn();
  }
  function setSel<K extends keyof Layer>(k: K, v: Layer[K]) {
    if (!sel) return;
    change(() => ((sel as Layer)[k] = v));
  }

  // ---- Salvar ----
  const template = $derived(draft.template ? templates().find((t) => t.id === draft.template) ?? null : null);
  const edited = $derived(!!template && JSON.stringify(template.layers) !== JSON.stringify(draft.layers));
  function save() {
    live.send({ type: "save_scene", scene: $state.snapshot(draft) });
    onclose();
  }
  function saveAsNew() {
    const id = `cena-${Math.random().toString(36).slice(2, 7)}`;
    live.send({ type: "save_scene", scene: { ...$state.snapshot(draft), id, name: `${draft.name} (cópia)`, template: null, auto: [] } });
    onclose();
  }
  function restore() {
    if (!template) return;
    change(() => (draft.layers = JSON.parse(JSON.stringify(template.layers))));
  }
  function remove() {
    if (!confirm(`Apagar a cena “${draft.name}”?`)) return;
    live.send({ type: "delete_scene", id: draft.id });
    onclose();
  }
  function back() {
    if (dirty && !confirm("Sair sem salvar as mudanças desta cena?")) return;
    onclose();
  }

  // ---- Layouts rápidos ----
  const cam = (slot: number): LayerKind => ({ type: "camera", slot });
  const proj: LayerKind = { type: "projection" };
  const bg = () => layer("fundo", { type: "background" }, 0, 0, 100, 100);
  const quick: { id: string; label: string; make: () => Layer[] }[] = [
    { id: "full", label: "Tela cheia", make: () => [layer("camera", cam(0), 0, 0, 100, 100)] },
    { id: "side", label: "Lado a lado", make: () => [bg(), layer("camera", cam(0), 2, 26.5, 47, 47, { radius: 16, shadow: "soft" }), layer("projecao", proj, 51, 26.5, 47, 47, { radius: 16, shadow: "soft" })] },
    { id: "6040", label: "60 / 40", make: () => [bg(), layer("projecao", proj, 2, 20, 60, 60, { radius: 16, shadow: "soft" }), layer("camera", cam(0), 64, 32, 34, 34, { radius: 16, shadow: "soft" })] },
    { id: "corner", label: "Canto", make: () => [layer("projecao", proj, 0, 0, 100, 100), layer("camera", cam(0), 71, 69, 26, 26, { radius: 14, shadow: "strong" })] },
    { id: "lower", label: "Terço inferior", make: () => [layer("camera", cam(0), 0, 0, 100, 100), layer("legenda", { type: "caption" }, 6, 76, 88, 17)] },
    { id: "three", label: "Três câmeras", make: () => [bg(), layer("camera", cam(0), 2, 18, 64, 64, { radius: 14 }), layer("camera-2", cam(1), 68, 18, 30, 30, { radius: 14 }), layer("camera-3", cam(2), 68, 52, 30, 30, { radius: 14 })] },
  ];
  function applyQuick(q: (typeof quick)[number]) {
    change(() => {
      const keep = draft.layers.filter((l) => l.type === "name" || l.type === "logo");
      draft.layers = [...q.make(), ...keep];
      selected = draft.layers.find((l) => l.type === "camera")?.id ?? draft.layers[0]?.id ?? null;
    });
  }

  // ---- Camadas ----
  let addOpen = $state(false);
  const addable: { label: string; kind: LayerKind; box: [number, number, number, number] }[] = [
    ...Array.from({ length: SLOTS }, (_, i) => ({ label: slotLabel(i), kind: cam(i), box: [60, 55, 36, 36] as [number, number, number, number] })),
    { label: "Projeção", kind: proj, box: [0, 0, 100, 100] },
    { label: "Legenda (letra/versículo)", kind: { type: "caption" }, box: [6, 76, 88, 17] },
    { label: "Nome do pregador", kind: { type: "name" }, box: [4, 80, 34, 9] },
    { label: "Logo", kind: { type: "logo" }, box: [0, 0, 100, 100] },
    { label: "Logo no canto", kind: { type: "logo" }, box: [88, 4, 9, 16] },
    { label: "Fundo escuro", kind: { type: "background" }, box: [0, 0, 100, 100] },
  ];
  function addLayer(a: (typeof addable)[number]) {
    addOpen = false;
    change(() => {
      const id = `${a.kind.type}-${Math.random().toString(36).slice(2, 6)}`;
      const l = layer(id, a.kind, ...a.box, a.kind.type === "name" ? { enter: "slide_left" } : {});
      // Fundo vai para baixo de tudo; o resto por cima.
      if (a.kind.type === "background") draft.layers.unshift(l);
      else draft.layers.push(l);
      selected = id;
    });
  }
  function removeLayer(id: string) {
    change(() => {
      draft.layers = draft.layers.filter((l) => l.id !== id);
      if (selected === id) selected = null;
    });
  }
  const subtitle = (l: Layer) => {
    switch (l.type) {
      case "camera": {
        const id = s.scene_set.slots[l.slot];
        return `vaga → ${s.cameras.find((c) => c.id === id)?.name ?? "sem câmera"}`;
      }
      case "projection": return "saída do Lumen";
      case "caption": return "letra ou versículo no ar";
      case "name": return "texto automático";
      case "logo": return "logo da igreja";
      case "background": return "degradê escuro";
    }
  };
  const kindIcon: Record<LayerKind["type"], string> = {
    camera: "video", projection: "monitor", caption: "type", name: "type", logo: "star", background: "image",
  };
  // Lista de camadas: a de cima primeiro (como nos editores de imagem).
  const listed = $derived([...draft.layers].reverse());
  let dragLayer = $state<string | null>(null);
  function dropLayer(target: string) {
    if (!dragLayer || dragLayer === target) return;
    change(() => {
      const from = draft.layers.findIndex((l) => l.id === dragLayer);
      const [l] = draft.layers.splice(from, 1);
      const to = draft.layers.findIndex((x) => x.id === target);
      draft.layers.splice(to + 1, 0, l);
    });
    dragLayer = null;
  }

  // ---- Automação (no telão aberto) ----
  const triggers: Trigger[] = ["bible", "song", "video", "black"];
  const hasAuto = (t: Trigger) => !!output && draft.auto.some((a) => a.on === t && a.output === output.id);
  function toggleAuto(t: Trigger) {
    if (!output) return;
    change(() => {
      draft.auto = hasAuto(t)
        ? draft.auto.filter((a) => !(a.on === t && a.output === output.id))
        : [...draft.auto, { on: t, output: output.id }];
    });
  }

  // ---- Quadro: mover e redimensionar ----
  let zoom = $state<"fit" | "100">("fit");
  let canvas = $state<HTMLDivElement>();
  let guides = $state<{ x: number | null; y: number | null }>({ x: null, y: null });
  const SNAP = 1.2;
  function snap(vals: number[], targets: number[]): [number, number | null] {
    for (const t of targets) for (const v of vals) if (Math.abs(v - t) < SNAP) return [t - v, t];
    return [0, null];
  }
  function startDrag(e: PointerEvent, l: Layer, handle: string | null) {
    e.preventDefault();
    e.stopPropagation();
    selected = l.id;
    if (!canvas) return;
    remember();
    const r = canvas.getBoundingClientRect();
    const start = { x: e.clientX, y: e.clientY, l: { ...l } };
    const others = draft.layers.filter((o) => o.id !== l.id && o.visible);
    const tx = [0, 50, 100, ...others.flatMap((o) => [o.x, o.x + o.w, o.x + o.w / 2])];
    const ty = [0, 50, 100, ...others.flatMap((o) => [o.y, o.y + o.h, o.y + o.h / 2])];
    const ratio = start.l.w / start.l.h;
    const move = (ev: PointerEvent) => {
      const dx = ((ev.clientX - start.x) / r.width) * 100;
      const dy = ((ev.clientY - start.y) / r.height) * 100;
      const L = draft.layers.find((x) => x.id === l.id);
      if (!L) return;
      let { x, y, w, h } = start.l;
      if (!handle) {
        x += dx; y += dy;
        const [sx, gx] = snap([x, x + w / 2, x + w], tx);
        const [sy, gy] = snap([y, y + h / 2, y + h], ty);
        x += sx; y += sy;
        guides = { x: gx, y: gy };
      } else {
        if (handle.includes("e")) w += dx;
        if (handle.includes("s")) h += dy;
        if (handle.includes("w")) { x += dx; w -= dx; }
        if (handle.includes("n")) { y += dy; h -= dy; }
        // Shift mantém a proporção.
        if (ev.shiftKey && handle.length === 2) {
          const nh = w / ratio;
          if (handle.includes("n")) y += h - nh;
          h = nh;
        }
        w = Math.max(3, w); h = Math.max(3, h);
        guides = { x: null, y: null };
      }
      const round = (v: number) => Math.round(v * 10) / 10;
      Object.assign(L, { x: round(x), y: round(y), w: round(w), h: round(h) });
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      guides = { x: null, y: null };
      // Clique sem mexer não conta como mudança.
      if (history[history.length - 1] === JSON.stringify(draft)) history = history.slice(0, -1);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  }
  function onKey(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") {
      e.preventDefault();
      undo();
      return;
    }
    const t = e.target as HTMLElement;
    if (t.closest("input, textarea, select")) return;
    if (sel && (e.key === "Delete" || e.key === "Backspace")) {
      e.preventDefault();
      removeLayer(sel.id);
    } else if (sel && e.key.startsWith("Arrow")) {
      e.preventDefault();
      e.stopPropagation();
      const step = e.shiftKey ? 5 : 0.5;
      change(() => {
        if (e.key === "ArrowLeft") sel.x -= step;
        if (e.key === "ArrowRight") sel.x += step;
        if (e.key === "ArrowUp") sel.y -= step;
        if (e.key === "ArrowDown") sel.y += step;
      });
    }
  }
  const centered = (l: Layer) => Math.abs(l.x + l.w / 2 - 50) < 0.6 || Math.abs(l.y + l.h / 2 - 50) < 0.6;

  // ---- Prévia com conteúdo real ----
  const samples: { label: string; slide: Slide | null }[] = [
    { label: "Bíblia", slide: { label: "1", text: "O Senhor é o meu pastor; nada me faltará.", footer: "Salmos 23:1" } },
    { label: "Música", slide: { label: "C", text: "Te louvarei\nno vale ou no monte" } },
    { label: "No ar agora", slide: null },
  ];

  const fits: [Fit, string][] = [["fill", "Preencher"], ["fit", "Caber"], ["crop", "Cortar"]];
  const strengths: [Strength, string][] = [["none", "nenhuma"], ["soft", "suave"], ["strong", "forte"]];
  const enters: [Enter, string][] = [["none", "Nenhuma"], ["fade", "Aparecer"], ["slide_left", "Deslizar da esquerda"], ["slide_up", "Subir de baixo"]];
  const num = (v: string, min: number, max: number) => Math.min(max, Math.max(min, Number(v) || 0));
</script>

<svelte:window onkeydown={onKey} />

<div class="ed">
  <div class="top">
    <button class="crumb" onclick={back}><Icon name="chevronLeft" size={18} /> Cenas</button>
    <span class="sep">/</span>
    <input class="title" bind:value={draft.name} onfocus={remember} aria-label="Nome da cena" maxlength="60" />
    {#if template}<span class="tag">Modelo padrão{edited ? " · editado" : ""}</span>{:else if isNew}<span class="tag new">Nova</span>{/if}
    <span class="grow"></span>
    {#if !isNew}<button class="ghost" onclick={remove}><Icon name="trash" size={16} /></button>{/if}
    <button disabled={!history.length} onclick={undo}>Desfazer</button>
    <button onclick={saveAsNew}>Salvar como novo modelo</button>
    <button class="primary" disabled={!draft.name.trim()} onclick={save}>Salvar</button>
  </div>

  <div class="body">
    <aside class="left scroll">
      <span class="label">Layout rápido</span>
      <div class="quick">
        {#each quick as q}
          <button class="q" onclick={() => applyQuick(q)}>
            <span class={["qi", q.id]}><i></i><i></i><i></i></span>{q.label}
          </button>
        {/each}
      </div>

      <div class="lhead"><span class="label">Camadas</span>
        <button class="link" onclick={() => (addOpen = !addOpen)}><Icon name="plus" size={13} /> Adicionar</button>
      </div>
      {#if addOpen}
        <div class="menu">
          {#each addable as a}<button onclick={() => addLayer(a)}><Icon name={kindIcon[a.kind.type]} size={15} /> {a.label}</button>{/each}
        </div>
      {/if}
      <div class="layers">
        {#each listed as l (l.id)}
          <div
            class={["ly", { on: selected === l.id, hidden: !l.visible }]}
            role="button" tabindex="0" draggable="true"
            ondragstart={() => (dragLayer = l.id)}
            ondragover={(e) => e.preventDefault()}
            ondrop={() => dropLayer(l.id)}
            onclick={() => (selected = l.id)}
            onkeydown={(e) => e.key === "Enter" && (selected = l.id)}>
            <span class="grip"><Icon name="grip" size={14} /></span>
            <span class={["ic", l.type]}><Icon name={kindIcon[l.type]} size={16} /></span>
            <span class="tx"><b>{layerTitle(l)}</b><small>{subtitle(l)}</small></span>
            <button class="eye" title={l.visible ? "Esconder" : "Mostrar"}
              onclick={(e) => { e.stopPropagation(); change(() => (l.visible = !l.visible)); }}>
              <Icon name={l.visible ? "eye" : "eyeOff"} size={16} />
            </button>
          </div>
        {/each}
      </div>

      <span class="label">Vagas de câmera</span>
      <p class="muted small">As cenas usam vagas, não câmeras fixas. Troque a câmera de uma vaga e todas as cenas que a usam mudam juntas.</p>
      {#each s.scene_set.slots as id, i}
        <label class="field">{slotLabel(i)}
          <select value={id ?? ""} onchange={(e) => live.send({ type: "set_camera_slot", slot: i, camera: e.currentTarget.value || null })}>
            <option value="">Nenhuma</option>
            {#each s.cameras as c}<option value={c.id}>{c.name}</option>{/each}
            {#if id && !s.cameras.some((c) => c.id === id)}<option value={id}>Desconectada</option>{/if}
          </select>
        </label>
      {/each}
      <label class="field">Nome do pregador
        <input value={s.scene_set.speaker} placeholder="Ex.: Pr. João Silva"
          onchange={(e) => live.send({ type: "set_speaker", name: e.currentTarget.value })} />
      </label>

      <span class="label">Automação</span>
      {#if output}
        {#each triggers as t}
          <label class="auto">
            <span>Usar esta cena no <b>{output.name}</b> ao {triggerLabel[t]}</span>
            <input type="checkbox" class="switch" checked={hasAuto(t)} onchange={() => toggleAuto(t)} />
          </label>
        {/each}
      {:else}
        <p class="muted small">Escolha um telão na tela Cenas.</p>
      {/if}
    </aside>

    <main class="center scroll">
      <div class="chead">
        <span class="muted">{output?.name ?? "Telão"} · 1920×1080</span>
        <div class="seg">
          <button class={{ on: zoom === "fit" }} onclick={() => (zoom = "fit")}>Ajustar</button>
          <button class={{ on: zoom === "100" }} onclick={() => (zoom = "100")}>100%</button>
        </div>
      </div>
      <div class={["wrap", zoom === "100" && "full"]}>
        <div class="canvas" bind:this={canvas} role="presentation" onpointerdown={() => (selected = null)}>
          <SceneRender scene={draft} cfg={output} placeholders motion={live.perf.live_thumbnails} />
          {#each draft.layers as l (l.id)}
            {#if l.visible}
              <div
                class={["box", { on: selected === l.id }]}
                role="presentation"
                style:left={`${l.x}%`} style:top={`${l.y}%`} style:width={`${l.w}%`} style:height={`${l.h}%`}
                onpointerdown={(e) => startDrag(e, l, null)}>
                {#if selected === l.id}
                  {#each ["nw", "n", "ne", "e", "se", "s", "sw", "w"] as h}
                    <span class={["hd", h]} role="presentation" onpointerdown={(e) => startDrag(e, l, h)}></span>
                  {/each}
                  <span class="size">{Math.round(l.w * 19.2)} × {Math.round(l.h * 10.8)}{centered(l) ? " · centralizado" : ""}</span>
                {/if}
              </div>
            {/if}
          {/each}
          {#if guides.x !== null}<span class="guide v" style:left={`${guides.x}%`}></span>{/if}
          {#if guides.y !== null}<span class="guide h" style:top={`${guides.y}%`}></span>{/if}
        </div>
      </div>
      <p class="muted small hint">Arraste para mover · cantos para redimensionar · Shift mantém a proporção · as guias alinham sozinhas · setas ajustam fino</p>

      <span class="label">Prévia com conteúdo real</span>
      <div class="samples">
        {#each samples as sm}
          <div class="sample">
            <div class="sv"><SceneRender scene={draft} cfg={output} sample={sm.slide} /></div>
            <span class="muted small">{sm.label}</span>
          </div>
        {/each}
      </div>
    </main>

    <aside class="right scroll">
      {#if sel}
        <div class="ph">
          <b>{layerTitle(sel)}</b>
          <span class="muted small">{sel.type === "camera" ? "Camada de vídeo" : sel.type === "projection" ? "Saída do Lumen" : "Camada de texto e imagem"}</span>
        </div>
        {#if sel.type === "camera"}
          <label class="field">Vaga
            <select value={String(sel.slot)} onchange={(e) => setSel("slot" as keyof Layer, Number(e.currentTarget.value) as never)}>
              {#each Array(SLOTS) as _, i}<option value={String(i)}>{slotLabel(i)}</option>{/each}
            </select>
          </label>
        {/if}
        <span class="label">Posição e tamanho</span>
        <div class="xywh">
          {#each [["x", "X"], ["y", "Y"], ["w", "L"], ["h", "A"]] as [k, lbl]}
            <label class="num"><span>{lbl}</span>
              <input type="number" step="0.5" value={sel[k as "x"]}
                onchange={(e) => setSel(k as "x", num(e.currentTarget.value, k === "w" || k === "h" ? 1 : -50, 150))} /><i>%</i>
            </label>
          {/each}
        </div>
        {#if sel.type === "camera" || sel.type === "projection"}
          <span class="label">Enquadramento</span>
          <div class="seg wide">
            {#each fits as [f, lbl]}<button class={{ on: sel.fit === f }} onclick={() => setSel("fit", f)}>{lbl}</button>{/each}
          </div>
        {/if}
        <span class="label">Aparência</span>
        <label class="prop">Cantos arredondados
          <span><input type="number" min="0" max="200" value={sel.radius} onchange={(e) => setSel("radius", num(e.currentTarget.value, 0, 540))} /> px</span>
        </label>
        <label class="prop">Borda
          <select value={sel.border} onchange={(e) => setSel("border", e.currentTarget.value as Strength)}>
            {#each strengths as [v, lbl]}<option value={v}>{lbl}</option>{/each}
          </select>
        </label>
        <label class="prop">Sombra
          <select value={sel.shadow} onchange={(e) => setSel("shadow", e.currentTarget.value as Strength)}>
            {#each strengths as [v, lbl]}<option value={v}>{lbl}</option>{/each}
          </select>
        </label>
        {#if sel.type === "camera"}
          <span class="label">Efeitos</span>
          <label class="auto"><span>Espelhar</span>
            <input type="checkbox" class="switch" checked={sel.mirror} onchange={() => setSel("mirror", !sel.mirror)} />
          </label>
        {/if}
        <span class="label">Animação de entrada</span>
        <div class="anim">
          <select value={sel.enter} onchange={(e) => setSel("enter", e.currentTarget.value as Enter)}>
            {#each enters as [v, lbl]}<option value={v}>{lbl}</option>{/each}
          </select>
          <select value={String(sel.enter_ms)} disabled={sel.enter === "none"} onchange={(e) => setSel("enter_ms", Number(e.currentTarget.value))}>
            {#each [200, 400, 600, 800, 1200] as ms}<option value={String(ms)}>{ms} ms</option>{/each}
          </select>
        </div>
        <button class="danger-ghost" onclick={() => removeLayer(sel.id)}><Icon name="trash" size={15} /> Remover camada</button>
      {:else}
        <div class="ph"><b>Nenhuma camada escolhida</b><span class="muted small">Clique numa camada no quadro ou na lista.</span></div>
      {/if}

      <div class="models">
        <b><Icon name="star" size={16} /> Modelos padrão</b>
        <p class="muted small">Editar um modelo padrão muda só a sua cópia. O original continua disponível em “Restaurar modelo”.
          “Salvar como novo modelo” cria outra cena a partir desta.</p>
        {#if template}<button class="sm" disabled={!edited} onclick={restore}>Restaurar modelo</button>{/if}
      </div>
    </aside>
  </div>
</div>

<style>
  .ed { height: 100%; display: flex; flex-direction: column; padding: 18px 28px 20px; box-sizing: border-box; gap: 16px; }
  .top { display: flex; align-items: center; gap: 12px; }
  .crumb { display: flex; align-items: center; gap: 4px; background: none; color: var(--mu); padding: 0 4px; font-size: 15px; }
  .sep { color: var(--dim); }
  .title { font-size: 24px; font-weight: 800; background: none; border: 1px solid transparent; border-radius: 8px; padding: 2px 6px;
    width: auto; min-width: 140px; field-sizing: content; color: var(--tx); }
  .title:hover, .title:focus { border-color: var(--bd); }
  .tag { padding: 4px 12px; border-radius: 999px; font-size: 12px; font-weight: 700; color: var(--warn);
    background: color-mix(in srgb, var(--warn) 18%, transparent); }
  .tag.new { color: var(--pr-l); background: color-mix(in srgb, var(--pr) 18%, transparent); }
  .grow { flex: 1; }
  .top button { height: 40px; padding: 0 18px; }
  .ghost { background: none; color: var(--mu); }
  .body { flex: 1; min-height: 0; display: grid; grid-template-columns: 290px minmax(0, 1fr) 320px; gap: 22px; }
  .left, .right { background: var(--s1); border-radius: 14px; padding: 18px; display: flex; flex-direction: column; gap: 10px; overflow-y: auto; }
  .center { background: var(--s1); border-radius: 14px; padding: 18px 24px; display: flex; flex-direction: column; gap: 12px; overflow-y: auto; }
  .label { font-size: 11px; font-weight: 800; letter-spacing: 0.12em; color: var(--dim); text-transform: uppercase; margin-top: 8px; }
  .small { font-size: 12px; line-height: 1.45; margin: 0; }
  .quick { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px; }
  .q { height: auto; padding: 8px 6px; display: flex; flex-direction: column; align-items: center; gap: 6px; font-size: 11px;
    background: var(--s2); border-radius: 10px; color: var(--mu); }
  .q:hover { color: var(--tx); box-shadow: 0 0 0 2px var(--pr); }
  /* Desenho de cada layout: roxo = projeção, marrom = câmera, branco = legenda. */
  .qi { position: relative; width: 60px; height: 34px; border-radius: 4px; background: #1d2030; overflow: hidden; }
  .qi i { position: absolute; border-radius: 2px; }
  .qi i:nth-child(1) { background: #8a73e6; } .qi i:nth-child(2) { background: #a8814a; } .qi i:nth-child(3) { background: #e8e8f0; }
  .qi.full i:nth-child(1) { inset: 0; background: #a8814a; }
  .qi.side i:nth-child(1) { left: 3%; top: 25%; width: 45%; height: 50%; } .qi.side i:nth-child(2) { right: 3%; top: 25%; width: 45%; height: 50%; }
  .qi.\36 040 i:nth-child(1) { left: 3%; top: 15%; width: 58%; height: 70%; } .qi.\36 040 i:nth-child(2) { right: 3%; top: 30%; width: 33%; height: 40%; }
  .qi.corner i:nth-child(1) { inset: 0; } .qi.corner i:nth-child(2) { right: 6%; bottom: 8%; width: 28%; height: 30%; }
  .qi.lower i:nth-child(1) { inset: 0; background: #a8814a; } .qi.lower i:nth-child(3) { left: 8%; right: 8%; bottom: 8%; height: 16%; }
  .qi.three i:nth-child(1) { left: 3%; top: 15%; width: 62%; height: 70%; background: #a8814a; }
  .qi.three i:nth-child(2) { right: 3%; top: 15%; width: 28%; height: 32%; } .qi.three i:nth-child(3) { right: 3%; bottom: 15%; width: 28%; height: 32%; background: #2bd98f; }
  .lhead { display: flex; justify-content: space-between; align-items: center; }
  .link { background: none; color: var(--pr-l); height: auto; padding: 0; margin-top: 8px; font-size: 12px; font-weight: 700;
    display: flex; align-items: center; gap: 4px; }
  .menu { display: flex; flex-direction: column; background: var(--s2); border-radius: 10px; padding: 4px; }
  .menu button { justify-content: flex-start; background: none; height: 34px; display: flex; align-items: center; gap: 8px; font-size: 13px; }
  .menu button:hover { background: var(--s3); }
  .layers { display: flex; flex-direction: column; gap: 6px; }
  .ly { display: flex; align-items: center; gap: 10px; padding: 8px; border-radius: 10px; border: 2px solid transparent; cursor: pointer; }
  .ly:hover { background: var(--s2); }
  .ly.on { border-color: var(--pr); background: var(--s2); }
  .ly.hidden .tx, .ly.hidden .ic { opacity: 0.4; }
  .grip { color: var(--dim); cursor: grab; display: flex; }
  .ic { width: 32px; height: 32px; border-radius: 8px; display: grid; place-items: center; background: var(--s3); color: var(--mu); flex: none; }
  .ic.camera { color: var(--warn); } .ic.projection { color: var(--pr-l); }
  .tx { display: flex; flex-direction: column; min-width: 0; flex: 1; }
  .tx b { font-size: 13px; } .tx small { font-size: 11px; color: var(--mu); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .eye { background: none; color: var(--mu); width: 30px; height: 30px; padding: 0; display: grid; place-items: center; }
  .field { display: flex; flex-direction: column; gap: 6px; font-size: 13px; font-weight: 600; }
  .field select, .field input { height: 38px; }
  .auto { display: flex; align-items: center; gap: 12px; justify-content: space-between; font-size: 13px; color: var(--mu); }
  .auto b { color: var(--tx); font-weight: 600; }
  .chead { display: flex; justify-content: space-between; align-items: center; font-size: 13px; }
  .seg { display: flex; background: var(--s2); border-radius: 10px; padding: 3px; }
  .seg button { height: 30px; padding: 0 14px; background: none; font-size: 12px; color: var(--mu); }
  .seg button.on { background: var(--s3); color: var(--tx); font-weight: 700; }
  .seg.wide button { flex: 1; }
  .wrap { padding: 18px 26px; }
  .wrap.full { overflow: auto; }
  .wrap.full .canvas { width: 1920px; }
  .canvas { position: relative; border-radius: 6px; overflow: visible; outline: 1px solid var(--bd); touch-action: none; }
  .box { position: absolute; cursor: move; box-sizing: border-box; }
  .box:hover { outline: 1px dashed rgba(160, 139, 255, 0.8); }
  .box.on { outline: 2px solid var(--pr); }
  .hd { position: absolute; width: 10px; height: 10px; background: #fff; border: 1px solid var(--pr); border-radius: 2px; transform: translate(-50%, -50%); }
  .hd.nw { left: 0; top: 0; cursor: nwse-resize; } .hd.n { left: 50%; top: 0; cursor: ns-resize; } .hd.ne { left: 100%; top: 0; cursor: nesw-resize; }
  .hd.e { left: 100%; top: 50%; cursor: ew-resize; } .hd.se { left: 100%; top: 100%; cursor: nwse-resize; } .hd.s { left: 50%; top: 100%; cursor: ns-resize; }
  .hd.sw { left: 0; top: 100%; cursor: nesw-resize; } .hd.w { left: 0; top: 50%; cursor: ew-resize; }
  .size { position: absolute; left: 50%; top: calc(100% + 14px); transform: translateX(-50%); white-space: nowrap; padding: 3px 12px;
    border-radius: 999px; background: var(--pr-l); color: #fff; font-size: 12px; font-weight: 700; pointer-events: none; }
  .guide { position: absolute; background: var(--live); pointer-events: none; }
  .guide.v { top: -30px; bottom: -30px; width: 1px; } .guide.h { left: -30px; right: -30px; height: 1px; }
  .hint { padding: 0 26px; }
  .samples { display: grid; grid-template-columns: repeat(3, 1fr); gap: 18px; }
  .sample { display: flex; flex-direction: column; gap: 8px; }
  .sv { border-radius: 8px; overflow: hidden; }
  .ph { display: flex; flex-direction: column; gap: 2px; }
  .ph b { font-size: 17px; }
  .xywh { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
  .num { display: flex; align-items: center; gap: 6px; background: var(--s2); border-radius: 8px; padding: 0 10px; font-size: 13px; }
  .num span { color: var(--dim); width: 14px; }
  .num input { flex: 1; min-width: 0; background: none; border: 0; height: 38px; padding: 0; }
  .num i { font-style: normal; color: var(--mu); }
  .prop { display: flex; align-items: center; justify-content: space-between; gap: 10px; padding: 0 0 0 10px; background: var(--s2);
    border-radius: 8px; font-size: 13px; color: var(--mu); }
  .prop select, .prop input { height: 38px; background: none; border: 0; text-align: right; font-weight: 700; color: var(--tx); width: auto; }
  .prop input { width: 60px; }
  .prop > span { display: flex; align-items: center; gap: 4px; padding-right: 10px; font-weight: 700; color: var(--tx); }
  .anim { display: grid; grid-template-columns: 1fr 100px; gap: 8px; }
  .anim select { height: 38px; }
  .danger-ghost { margin-top: 10px; background: none; color: var(--live); display: flex; align-items: center; gap: 6px; justify-content: center; }
  .models { margin-top: auto; display: flex; flex-direction: column; gap: 8px; padding: 14px; border-radius: 12px; background: var(--s2); }
  .models b { display: flex; align-items: center; gap: 8px; color: var(--tx); }
  .models :global(svg) { color: var(--warn); }
  .sm { height: 32px; font-size: 12px; align-self: flex-start; }
</style>
