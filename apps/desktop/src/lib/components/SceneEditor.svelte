<script lang="ts">
  // Editor de cena (prancha 15): camadas arrastáveis num quadro 1920×1080,
  // layouts rápidos, vagas de câmera, automação e propriedades da camada.
  import { api, inNet, type OutputConfig, type Slide, type WaitingSource } from "../api";
  import { live } from "../live.svelte";
  import { ownKeys } from "../controls.svelte";
  import { SOURCE_DETAIL, sourceKind } from "../sources";
  import { mediaUrl } from "../media";
  import {
    NO_CROP, SLOTS, coversAll, hasCrop, isBackdrop, isBehind, layer, layerTitle, putPhoto, slotLabel, sourceBox, templates, triggerLabel, withPhotos,
    type Crop, type Enter, type Fit, type Layer, type LayerKind, type SceneDef, type Strength, type Trigger,
  } from "../scenes";
  import Icon from "./Icon.svelte";
  import { openMenu, type MenuEntry } from "../context.svelte";
  import PhotoPicker from "./PhotoPicker.svelte";
  import SceneRender from "./SceneRender.svelte";
  import Select from "./Select.svelte";

  let { scene, isNew, output, onclose }: { scene: SceneDef; isNew: boolean; output: OutputConfig | null; onclose: () => void } =
    $props();

  const s = $derived(live.state!);
  // Fontes guardadas que ainda não voltaram: mostram o nome na camada.
  let waiting = $state<WaitingSource[]>([]);
  $effect(() => {
    void s.cameras.map((c) => c.id).join();
    if (!inNet) api.waitingSources().then((w) => (waiting = w)).catch(() => {});
  });
  const named = $derived([...s.cameras, ...waiting.map((w) => ({ id: w.camera, name: w.name }))]);
  // svelte-ignore state_referenced_locally
  let draft = $state<SceneDef>(JSON.parse(JSON.stringify(scene)));
  // svelte-ignore state_referenced_locally
  const saved = JSON.stringify(scene);
  const dirty = $derived(isNew || JSON.stringify(draft) !== saved);
  // svelte-ignore state_referenced_locally
  let selected = $state<string | null>(scene.layers.find((l) => l.type === "camera")?.id ?? scene.layers[scene.layers.length - 1]?.id ?? null);
  const sel = $derived(draft.layers.find((l) => l.id === selected) ?? null);
  // Ctrl + clique junta mais camadas à seleção, como no OBS. `selected` é a principal: tem as
  // alças e aparece no painel da direita. Mover, setas, Delete e Ctrl+R/F/S/D valem para todas.
  let also = $state<string[]>([]);
  const inGroup = (id: string) => id === selected || also.includes(id);
  const group = $derived(draft.layers.filter((l) => inGroup(l.id)));
  function choose(id: string | null, add = false) {
    if (!add || id === null || !selected) {
      selected = id;
      also = [];
    } else if (id === selected) {
      selected = also[0] ?? null;
      also = also.slice(1);
    } else if (also.includes(id)) also = also.filter((x) => x !== id);
    else also = [...also, id];
  }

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
  // A câmera principal dos layouts rápidos é a que a cena já usa (fonte ou vaga).
  const cam0 = (): LayerKind => {
    const c = draft.layers.find((l) => l.type === "camera");
    return c?.type === "camera" ? (c.source ? { type: "camera", slot: c.slot, source: c.source } : cam(c.slot)) : cam(0);
  };
  const proj: LayerKind = { type: "projection" };
  const bg = () => layer("fundo", { type: "background" }, 0, 0, 100, 100);
  const quick: { id: string; label: string; make: () => Layer[] }[] = [
    { id: "full", label: "Tela cheia", make: () => [layer("camera", cam0(), 0, 0, 100, 100)] },
    { id: "side", label: "Lado a lado", make: () => [bg(), layer("camera", cam0(), 2, 26.5, 47, 47, { radius: 16, shadow: "soft" }), layer("projecao", proj, 51, 26.5, 47, 47, { radius: 16, shadow: "soft" })] },
    { id: "6040", label: "60 / 40", make: () => [bg(), layer("projecao", proj, 2, 20, 60, 60, { radius: 16, shadow: "soft" }), layer("camera", cam0(), 64, 32, 34, 34, { radius: 16, shadow: "soft" })] },
    { id: "corner", label: "Canto", make: () => [layer("projecao", proj, 0, 0, 100, 100), layer("camera", cam0(), 71, 69, 26, 26, { radius: 14, shadow: "strong" })] },
    { id: "lower", label: "Terço inferior", make: () => [layer("camera", cam0(), 0, 0, 100, 100), layer("legenda", { type: "caption" }, 6, 76, 88, 17)] },
    { id: "three", label: "Três câmeras", make: () => [bg(), layer("camera", cam(0), 2, 18, 64, 64, { radius: 14 }), layer("camera-2", cam(1), 68, 18, 30, 30, { radius: 14 }), layer("camera-3", cam(2), 68, 52, 30, 30, { radius: 14 })] },
  ];
  function applyQuick(q: (typeof quick)[number]) {
    change(() => {
      const keep = draft.layers.filter((l) => l.type === "name" || l.type === "logo");
      // As imagens da cena continuam, atrás ou na frente como estavam.
      draft.layers = [...withPhotos(q.make(), draft.layers), ...keep];
      choose(draft.layers.find((l) => l.type === "camera")?.id ?? draft.layers[0]?.id ?? null);
    });
  }

  // ---- Camadas ----
  let addOpen = $state(false);
  type Addable = { label: string; kind: LayerKind; box: [number, number, number, number]; group?: string };
  // Qualquer fonte ligada (celular, webcam, tela, janela, página), as vagas e o resto.
  const addable = $derived<Addable[]>([
    ...s.cameras.map((c): Addable => ({ label: c.name, kind: { type: "camera", slot: 0, source: c.id }, box: [60, 55, 36, 36], group: "Fontes" })),
    ...Array.from({ length: SLOTS }, (_, i): Addable => ({ label: `${slotLabel(i)} (vaga)`, kind: cam(i), box: [60, 55, 36, 36], group: "Vagas" })),
    { label: "Projeção", kind: proj, box: [0, 0, 100, 100], group: "Outras camadas" },
    { label: "Legenda (letra/versículo)", kind: { type: "caption" }, box: [6, 76, 88, 17] },
    { label: "Nome do pregador", kind: { type: "name" }, box: [4, 80, 34, 9] },
    { label: "Logo", kind: { type: "logo" }, box: [0, 0, 100, 100] },
    { label: "Logo no canto", kind: { type: "logo" }, box: [88, 4, 9, 16] },
    { label: "Imagem", kind: { type: "photo", file: "" }, box: [0, 0, 100, 100], group: "Outras camadas" },
    { label: "Fundo escuro", kind: { type: "background" }, box: [0, 0, 100, 100], group: "Outras camadas" },
  ]);
  const gname = (i: number) => addable[i]?.group ?? "Outras camadas";
  const groupOf = (i: number) => (i === 0 || gname(i) !== gname(i - 1) ? gname(i) : null);
  const newId = (type: string) => `${type}-${Math.random().toString(36).slice(2, 6)}`;
  function addLayer(a: Addable) {
    addOpen = false;
    if (a.kind.type === "photo") {
      picking = { swap: null };
      return;
    }
    change(() => {
      const id = newId(a.kind.type);
      const l = layer(id, a.kind, ...a.box, a.kind.type === "name" ? { enter: "slide_left" } : {});
      // Fundo vai para baixo de tudo; o resto por cima.
      if (a.kind.type === "background") draft.layers.unshift(l);
      else draft.layers.push(l);
      choose(id);
    });
  }
  // ---- Imagem ----
  /** Escolhendo a imagem: `swap` é a camada que muda (nulo = entra uma nova). */
  let picking = $state<{ swap: string | null } | null>(null);
  const pickingFile = $derived.by(() => {
    const l = draft.layers.find((x) => x.id === picking?.swap);
    return l?.type === "photo" ? l.file : null;
  });
  function pickPhoto(file: string) {
    const old = draft.layers.find((l) => l.id === picking?.swap);
    if (old?.type === "photo") {
      change(() => Object.assign(old, { file, zoom: 100, pan_x: 50, pan_y: 50, turn: 0 }));
      return;
    }
    if (old) {
      // Fundo escuro: a imagem fica no lugar dele.
      const l = layer(newId("imagem"), { type: "photo", file }, old.x, old.y, old.w, old.h);
      change(() => (draft.layers = draft.layers.map((x) => (x.id === old.id ? l : x))));
      choose(l.id);
      return;
    }
    // Nova: por cima, no meio, na proporção da imagem (até metade da tela).
    const img = new Image();
    const put = () => {
      const ratio = (img.naturalWidth || 16) / (img.naturalHeight || 9) / (16 / 9);
      const [w, h] = (ratio > 1 ? [50, 50 / ratio] : [50 * ratio, 50]).map((v) => Math.round(v * 10) / 10);
      const l = layer(newId("imagem"), { type: "photo", file }, (100 - w) / 2, (100 - h) / 2, w, h);
      change(() => draft.layers.push(l));
      choose(l.id);
    };
    img.onload = img.onerror = put;
    img.src = mediaUrl(file);
  }
  /** A imagem na tela inteira, atrás de tudo, no lugar do fundo escuro. */
  function asBackdrop() {
    const l = sel;
    if (l?.type !== "photo") return;
    change(() => {
      Object.assign(l, { x: 0, y: 0, w: 100, h: 100, radius: 0, border: "none", shadow: "none", fit: "fill", crop: { ...NO_CROP } });
      draft.layers = [l, ...draft.layers.filter((x) => x.id !== l.id && x.type !== "background")];
    });
  }
  type PhotoNumber = "zoom" | "pan_x" | "pan_y" | "dark";
  const photoNumbers: { k: PhotoNumber; label: string; min: number; max: number; def: number; unit: string }[] = [
    { k: "zoom", label: "Ampliar", min: 100, max: 400, def: 100, unit: "%" },
    { k: "pan_x", label: "Para o lado", min: 0, max: 100, def: 50, unit: "" },
    { k: "pan_y", label: "Para cima ou para baixo", min: 0, max: 100, def: 50, unit: "" },
    { k: "dark", label: "Escurecer", min: 0, max: 90, def: 0, unit: "%" },
  ];
  /** Ajuste da imagem sem guardar no Desfazer a cada passo (`remember` vem ao pegar o controle). */
  function setPhoto(v: Partial<Record<PhotoNumber | "turn", number>>) {
    if (sel?.type === "photo") Object.assign(sel, v);
  }
  const photoTouched = $derived(
    sel?.type === "photo" && ((sel.turn ?? 0) !== 0 || sel.mirror || sel.fit !== "fill" || photoNumbers.some((n) => ((sel as Record<string, unknown>)[n.k] ?? n.def) !== n.def)),
  );
  /** A mesma imagem, no mesmo lugar e com os mesmos ajustes, nas outras cenas em que ela apareceria. */
  function photoEverywhere() {
    if (sel?.type !== "photo") return;
    const p = sel, behind = isBehind(draft.layers, p);
    const others = s.scene_set.scenes.filter((sc) => sc.id !== draft.id);
    const targets = behind ? others.filter((sc) => !coversAll(sc)) : others;
    for (const sc of targets) {
      const copy: SceneDef = JSON.parse(JSON.stringify(sc));
      copy.layers = putPhoto(copy.layers, JSON.parse(JSON.stringify(p)), behind);
      live.send({ type: "save_scene", scene: copy });
    }
    const n = targets.length;
    live.showInfo(
      n ? `Imagem posta em mais ${n} cena${n > 1 ? "s" : ""}.${n < others.length ? " Nas outras, a câmera ou a projeção cobre a tela inteira." : ""}${dirty ? " Falta salvar esta." : ""}`
      : others.length ? "Nas outras cenas, a câmera ou a projeção cobre a tela inteira: a imagem não apareceria."
      : "Não há outras cenas.",
    );
  }

  function removeLayer(...ids: string[]) {
    change(() => {
      draft.layers = draft.layers.filter((l) => !ids.includes(l.id));
      also = also.filter((x) => !ids.includes(x));
      if (selected && ids.includes(selected)) choose(also[0] ?? null);
    });
  }
  const subtitle = (l: Layer) => {
    switch (l.type) {
      case "camera": {
        if (l.source) {
          const off = s.cameras.some((c) => c.id === l.source) ? "" : waiting.some((w) => w.camera === l.source) ? " · esperando voltar" : " · desligada";
          return `${SOURCE_DETAIL[sourceKind(l.source)]}${off}`;
        }
        const id = s.scene_set.slots[l.slot];
        return `vaga → ${s.cameras.find((c) => c.id === id)?.name ?? "sem câmera"}`;
      }
      case "projection": return "saída do Lumen";
      case "caption": return "letra ou versículo no ar";
      case "name": return "texto automático";
      case "logo": return "logo da igreja";
      case "background": return "degradê escuro";
      case "photo": return isBackdrop(draft.layers, l) ? "fundo da cena" : "imagem da Mídia";
    }
  };
  const srcIcon = (id: string) => ({ phone: "phone", pc: "video", screen: "monitor", window: "monitor", browser: "globe" })[sourceKind(id)];
  // Fonte da camada de câmera: qualquer fonte ligada ou uma vaga.
  function sourceOptions(l: Layer) {
    if (l.type !== "camera") return [];
    const opts = s.cameras.map((c) => ({ value: `src:${c.id}`, label: c.name }));
    if (l.source && !s.cameras.some((c) => c.id === l.source)) opts.push({ value: `src:${l.source}`, label: `${layerTitle(l, named)} (desligada)` });
    for (let i = 0; i < SLOTS; i++) {
      const now = s.cameras.find((c) => c.id === s.scene_set.slots[i])?.name;
      opts.push({ value: `slot:${i}`, label: `Vaga: ${slotLabel(i)}${now ? ` (agora: ${now})` : ""}` });
    }
    return opts;
  }
  function setSource(v: string) {
    change(() => {
      for (const l of group) {
        if (l.type !== "camera") continue;
        if (v.startsWith("src:")) l.source = v.slice(4);
        else {
          delete l.source;
          l.slot = Number(v.slice(5));
        }
      }
    });
  }
  const kindIcon: Record<LayerKind["type"], string> = {
    camera: "video", projection: "monitor", caption: "type", name: "type", logo: "star", background: "layers", photo: "image",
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

  // ---- Botão direito na camada (na lista e no quadro) ----
  function sendTo(l: Layer, front: boolean) {
    change(() => {
      const rest = draft.layers.filter((x) => x.id !== l.id);
      // "Para trás" para em cima do fundo: atrás dele a camada sumiria.
      const base = (x: Layer) => x.type === "background" || isBackdrop(draft.layers, x);
      let back = 0;
      if (!base(l)) while (back < rest.length && base(rest[back])) back++;
      rest.splice(front ? rest.length : back, 0, l);
      draft.layers = rest;
    });
  }
  const layerOptions = (l: Layer): MenuEntry[] => [
    { label: "Trazer para frente", icon: "layers", run: () => sendTo(l, true) },
    { label: "Enviar para trás", icon: "layers", run: () => sendTo(l, false) },
    { label: l.visible ? "Esconder" : "Mostrar", icon: l.visible ? "eyeOff" : "eye", run: () => change(() => (l.visible = !l.visible)) },
    "-",
    { label: "Remover camada", icon: "trash", danger: true, run: () => removeLayer(l.id) },
  ];
  function layerMenu(e: MouseEvent, l: Layer) {
    choose(l.id);
    openMenu(e, layerOptions(l));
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
  // Mouse como no OBS: arrastar move (com encaixe nas guias); as alças
  // redimensionam e os cantos mantêm a proporção. Shift: estica livre.
  // Alt: corta a fonte por aquele lado (o conteúdo não muda de escala).
  // Ctrl: sem encaixe enquanto segura.
  let altHeld = $state(false);
  const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));
  function startDrag(e: PointerEvent, l: Layer, handle: string | null) {
    e.preventDefault();
    e.stopPropagation();
    // Botão direito abre as opções da camada, não arrasta.
    if (e.button === 2) return;
    // Ctrl + clique (sem arrastar) junta ou tira da seleção; arrastando, move sem encaixe.
    const ctrl = (e.ctrlKey || e.metaKey) && !handle;
    const addedNow = ctrl && !inGroup(l.id);
    if (addedNow) choose(l.id, true);
    else if (!ctrl && !inGroup(l.id)) choose(l.id);
    else if (handle) choose(l.id);
    if (!canvas) return;
    remember();
    const r = canvas.getBoundingClientRect();
    const start = { x: e.clientX, y: e.clientY, l: { ...l, crop: { ...(l.crop ?? NO_CROP) } } };
    const src = sourceBox(start.l);
    // As outras camadas selecionadas andam junto (só ao mover).
    const mates = handle ? [] : group.filter((o) => o.id !== l.id).map((o) => ({ id: o.id, x: o.x, y: o.y }));
    let moved = false;
    const others = draft.layers.filter((o) => o.id !== l.id && o.visible && !mates.some((m) => m.id === o.id));
    const tx = [0, 50, 100, ...others.flatMap((o) => [o.x, o.x + o.w, o.x + o.w / 2])];
    const ty = [0, 50, 100, ...others.flatMap((o) => [o.y, o.y + o.h, o.y + o.h / 2])];
    const ratio = start.l.w / start.l.h;
    const move = (ev: PointerEvent) => {
      const dx = ((ev.clientX - start.x) / r.width) * 100;
      const dy = ((ev.clientY - start.y) / r.height) * 100;
      if (!moved && Math.hypot(ev.clientX - start.x, ev.clientY - start.y) < 3) return;
      moved = true;
      const L = draft.layers.find((x) => x.id === l.id);
      if (!L) return;
      let { x, y, w, h } = start.l;
      const crop = { ...start.l.crop };
      const free = ev.ctrlKey || ev.metaKey;
      let gx: number | null = null;
      let gy: number | null = null;
      // Encaixa a borda que se mexe numa guia (a não ser com Ctrl).
      const edge = (pos: number, d: number, targets: number[], axis: "x" | "y") => {
        if (free) return d;
        const [s, g] = snap([pos + d], targets);
        if (g !== null) axis === "x" ? (gx = g) : (gy = g);
        return d + s;
      };
      if (!handle) {
        x += dx; y += dy;
        if (!free) {
          const [sx, g1] = snap([x, x + w / 2, x + w], tx);
          const [sy, g2] = snap([y, y + h / 2, y + h], ty);
          x += sx; y += sy; gx = g1; gy = g2;
        }
      } else if (ev.altKey) {
        // Corte: a borda anda e o que passa dela some. Para fora devolve o cortado.
        if (handle.includes("e")) {
          const d = clamp(edge(x + w, dx, tx, "x"), -(w - 3), (crop.right * src.w) / 100);
          w += d; crop.right -= (d / src.w) * 100;
        }
        if (handle.includes("w")) {
          const d = clamp(edge(x, dx, tx, "x"), -(crop.left * src.w) / 100, w - 3);
          x += d; w -= d; crop.left += (d / src.w) * 100;
        }
        if (handle.includes("s")) {
          const d = clamp(edge(y + h, dy, ty, "y"), -(h - 3), (crop.bottom * src.h) / 100);
          h += d; crop.bottom -= (d / src.h) * 100;
        }
        if (handle.includes("n")) {
          const d = clamp(edge(y, dy, ty, "y"), -(crop.top * src.h) / 100, h - 3);
          y += d; h -= d; crop.top += (d / src.h) * 100;
        }
      } else {
        const corner = handle.length === 2;
        // Canto sem Shift mantém a proporção: a guia não manda nele.
        const snapOk = !corner || ev.shiftKey;
        if (handle.includes("e")) w += snapOk ? edge(x + w, dx, tx, "x") : dx;
        if (handle.includes("s")) h += snapOk ? edge(y + h, dy, ty, "y") : dy;
        if (handle.includes("w")) { const d = snapOk ? edge(x, dx, tx, "x") : dx; x += d; w -= d; }
        if (handle.includes("n")) { const d = snapOk ? edge(y, dy, ty, "y") : dy; y += d; h -= d; }
        if (corner && !ev.shiftKey) {
          const nh = w / ratio;
          if (handle.includes("n")) y += h - nh;
          h = nh;
        }
        w = Math.max(3, w); h = Math.max(3, h);
      }
      guides = { x: gx, y: gy };
      const round = (v: number) => Math.round(v * 10) / 10;
      const rc = (v: number) => Math.max(0, Math.round(v * 10) / 10);
      Object.assign(L, { x: round(x), y: round(y), w: round(w), h: round(h) });
      for (const m of mates) {
        const M = draft.layers.find((o) => o.id === m.id);
        if (M) Object.assign(M, { x: round(m.x + x - start.l.x), y: round(m.y + y - start.l.y) });
      }
      if (handle && ev.altKey) L.crop = { left: rc(crop.left), top: rc(crop.top), right: rc(crop.right), bottom: rc(crop.bottom) };
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      guides = { x: null, y: null };
      // Clique sem arrastar: Ctrl tira da seleção a que já estava; sem Ctrl, fica só esta.
      if (!moved && !handle) {
        if (ctrl && !addedNow) choose(l.id, true);
        else if (!ctrl && group.length > 1) choose(l.id);
      }
      // Clique sem mexer não conta como mudança.
      if (history[history.length - 1] === JSON.stringify(draft)) history = history.slice(0, -1);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  }

  // Menu Transformar do OBS: Ctrl+R tira o corte (volta a fonte inteira),
  // Ctrl+F cabe na tela, Ctrl+S estica na tela, Ctrl+D centraliza.
  function transform(key: string): boolean {
    if (key.length !== 1 || !"rfsd".includes(key) || !group.length) return false;
    const round = (v: number) => Math.round(v * 10) / 10;
    const ls = key === "r" ? group.filter((l) => hasCrop(l.crop)) : group;
    if (!ls.length) return true;
    change(() => {
      for (const l of ls) {
        if (key === "r") {
          const b = sourceBox(l);
          Object.assign(l, { x: round(b.x), y: round(b.y), w: round(b.w), h: round(b.h), crop: { ...NO_CROP } });
        } else if (key === "f") {
          const px = (l.w * 19.2) / (l.h * 10.8);
          const [w, h] = px > 16 / 9 ? [100, (100 * (16 / 9)) / px] : [(100 * px) / (16 / 9), 100];
          Object.assign(l, { w: round(w), h: round(h), x: round(50 - w / 2), y: round(50 - h / 2) });
        } else if (key === "s") Object.assign(l, { x: 0, y: 0, w: 100, h: 100 });
        else Object.assign(l, { x: round(50 - l.w / 2), y: round(50 - l.h / 2) });
      }
    });
    return true;
  }
  // Corte digitado no painel: a fonte fica no lugar e a caixa acompanha.
  function setCrop(k: keyof Crop, v: number) {
    const l = sel;
    if (!l) return;
    const b = sourceBox(l);
    const c = { ...(l.crop ?? NO_CROP), [k]: v };
    if (c.left + c.right > 95 || c.top + c.bottom > 95) return;
    const round = (n: number) => Math.round(n * 10) / 10;
    change(() =>
      Object.assign(l, {
        crop: c,
        x: round(b.x + (b.w * c.left) / 100),
        y: round(b.y + (b.h * c.top) / 100),
        w: round(b.w * (1 - (c.left + c.right) / 100)),
        h: round(b.h * (1 - (c.top + c.bottom) / 100)),
      }),
    );
  }
  function onKey(e: KeyboardEvent) {
    // Escolhendo a imagem: as teclas são da janelinha.
    if (picking) return;
    if (e.key === "Alt") altHeld = true;
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") {
      e.preventDefault();
      undo();
      return;
    }
    const t = e.target as HTMLElement | null;
    if (t?.closest?.("input, textarea, select, [role=combobox]")) return;
    if ((e.ctrlKey || e.metaKey) && !e.shiftKey && !e.altKey && transform(e.key.toLowerCase())) {
      e.preventDefault();
      e.stopPropagation();
      return;
    }
    if (group.length && (e.key === "Delete" || e.key === "Backspace")) {
      e.preventDefault();
      removeLayer(...group.map((l) => l.id));
    } else if (group.length && e.key.startsWith("Arrow")) {
      e.preventDefault();
      e.stopPropagation();
      const step = e.shiftKey ? 5 : 0.5;
      change(() => {
        for (const l of group) {
          if (e.key === "ArrowLeft") l.x -= step;
          if (e.key === "ArrowRight") l.x += step;
          if (e.key === "ArrowUp") l.y -= step;
          if (e.key === "ArrowDown") l.y += step;
        }
      });
    }
  }
  // As setas, Delete, e Enter/Espaço num botão do editor são do editor: não
  // passam slide nem mandam a prévia ao ar (os atalhos do operador ficam quietos).
  $effect(() =>
    ownKeys((e) => {
      const t = e.target as HTMLElement | null;
      if (e.ctrlKey || e.metaKey || e.altKey) return false;
      if (e.key.startsWith("Arrow") || e.key === "Delete" || e.key === "Backspace") return true;
      return (e.key === "Enter" || e.key === " ") && !!t?.closest?.("button, a, [tabindex]");
    }),
  );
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

<svelte:window onkeydown={onKey} onkeyup={(e) => e.key === "Alt" && (altHeld = false)} onblur={() => (altHeld = false)} />

{#if picking}
  <PhotoPicker value={pickingFile} onpick={pickPhoto} onclose={() => (picking = null)} />
{/if}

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
          {#each addable as a, i}
            {#if groupOf(i)}<span class="mg">{groupOf(i)}</span>{/if}
            <button onclick={() => addLayer(a)}><Icon name={a.kind.type === "camera" && a.kind.source ? srcIcon(a.kind.source) : kindIcon[a.kind.type]} size={15} /> {a.label}</button>
          {/each}
          {#if !s.cameras.length}<span class="mg muted">Nenhuma fonte ligada: ligue em Cenas › Fontes.</span>{/if}
        </div>
      {/if}
      <div class="layers">
        {#each listed as l (l.id)}
          <div
            class={["ly", { on: inGroup(l.id), hidden: !l.visible }]}
            role="button" tabindex="0" draggable="true"
            ondragstart={() => (dragLayer = l.id)}
            ondragover={(e) => e.preventDefault()}
            ondrop={() => dropLayer(l.id)}
            onclick={(e) => choose(l.id, e.ctrlKey || e.metaKey)}
            oncontextmenu={(e) => layerMenu(e, l)}
            onkeydown={(e) => e.key === "Enter" && choose(l.id)}>
            <span class="grip"><Icon name="grip" size={14} /></span>
            <span class={["ic", l.type]}>
              {#if l.type === "photo"}<img src={mediaUrl(l.file)} alt="" decoding="async" draggable="false" />{:else}<Icon name={kindIcon[l.type]} size={16} />{/if}
            </span>
            <span class="tx"><b>{layerTitle(l, named)}</b><small>{subtitle(l)}</small></span>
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
          <Select value={id ?? ""} onchange={(v) => live.send({ type: "set_camera_slot", slot: i, camera: v || null })}
            options={[{ value: "", label: "Nenhuma" }, ...s.cameras.map((c) => ({ value: c.id, label: c.name })),
              ...(id && !s.cameras.some((c) => c.id === id) ? [{ value: id, label: "Desconectada" }] : [])]} />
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
        <div class={["canvas", { alt: altHeld }]} bind:this={canvas} role="presentation"
          onpointerdown={(e) => !(e.ctrlKey || e.metaKey) && choose(null)}>
          <SceneRender scene={draft} cfg={output} placeholders motion={live.perf.live_thumbnails} />
          {#each draft.layers as l (l.id)}
            {#if l.visible}
              <div
                class={["box", { on: selected === l.id, grp: also.includes(l.id), cut: hasCrop(l.crop) }]}
                role="presentation"
                style:left={`${l.x}%`} style:top={`${l.y}%`} style:width={`${l.w}%`} style:height={`${l.h}%`}
                oncontextmenu={(e) => layerMenu(e, l)}
                onpointerdown={(e) => startDrag(e, l, null)}>
                {#if selected === l.id}
                  {#each ["nw", "n", "ne", "e", "se", "s", "sw", "w"] as h}
                    <span class={["hd", h]} role="presentation" onpointerdown={(e) => startDrag(e, l, h)}></span>
                  {/each}
                  <span class="size">{Math.round(l.w * 19.2)} × {Math.round(l.h * 10.8)}{centered(l) ? " · centralizado" : ""}{hasCrop(l.crop) ? " · cortada" : ""}</span>
                {/if}
              </div>
            {/if}
          {/each}
          {#if guides.x !== null}<span class="guide v" style:left={`${guides.x}%`}></span>{/if}
          {#if guides.y !== null}<span class="guide h" style:top={`${guides.y}%`}></span>{/if}
        </div>
      </div>
      <p class="muted small hint">
        Arraste para mover · cantos redimensionam sem deformar · <b>Shift</b> estica livre · <b>Alt</b> + borda corta a fonte ·
        <b>Ctrl</b> desliga as guias · <b>Ctrl + clique</b> seleciona mais de uma · setas ajustam fino · <b>Ctrl+R</b> tira o corte · <b>Ctrl+F</b> cabe na tela ·
        <b>Ctrl+S</b> estica na tela · <b>Ctrl+D</b> centraliza
      </p>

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
          <b>{layerTitle(sel, named)}</b>
          <span class="muted small">{sel.type === "camera" ? "Camada de vídeo" : sel.type === "projection" ? "Saída do Lumen" : sel.type === "photo" ? (isBackdrop(draft.layers, sel) ? "Fundo da cena" : "Imagem da Mídia") : "Camada de texto e imagem"}</span>
        </div>
        {#if sel.type === "camera"}
          <label class="field">Fonte
            <Select value={sel.source ? `src:${sel.source}` : `slot:${sel.slot}`} onchange={setSource} options={sourceOptions(sel)} />
          </label>
          <p class="muted small">{sel.source ? "Esta camada mostra sempre esta fonte." : "A vaga mostra a câmera escolhida para ela; trocar a câmera da vaga muda todas as cenas que a usam."}</p>
        {/if}
        {#if sel.type === "background"}
          <button class="sm" onclick={() => (picking = { swap: sel?.id ?? null })}><Icon name="image" size={14} /> Usar uma imagem no lugar</button>
        {/if}
        {#if sel.type === "photo"}
          <div class="photo-top">
            <img src={mediaUrl(sel.file)} alt="" />
            <button class="sm" onclick={() => (picking = { swap: sel?.id ?? null })}>Trocar imagem</button>
          </div>
          <div class="seg wide">
            {#each fits.filter(([f]) => f !== "crop") as [f, lbl]}<button class={{ on: (sel.fit === "fit") === (f === "fit") }} onclick={() => setSel("fit", f)}>{lbl}</button>{/each}
          </div>
          {#each photoNumbers as n (n.k)}
            <label class="slide">
              <span>{n.label}<b>{Math.round(sel[n.k] ?? n.def)}{n.unit}</b></span>
              <input type="range" min={n.min} max={n.max} step="1" value={sel[n.k] ?? n.def}
                onpointerdown={remember} onkeydown={(e) => e.key.startsWith("Arrow") && !e.repeat && remember()}
                oninput={(e) => setPhoto({ [n.k]: Number(e.currentTarget.value) })} />
            </label>
          {/each}
          <div class="photo-btns">
            <button class="sm" onclick={() => change(() => setPhoto({ turn: (((sel as { turn?: number }).turn ?? 0) + 1) % 4 }))}><Icon name="restart" size={14} /> Girar</button>
            <button class={["sm", { "sm-on": sel.mirror }]} aria-pressed={sel.mirror} onclick={() => setSel("mirror", !sel?.mirror)}>Espelhar</button>
            <button class="sm" disabled={!photoTouched}
              onclick={() => change(() => { setPhoto({ zoom: 100, pan_x: 50, pan_y: 50, turn: 0, dark: 0 }); if (sel) Object.assign(sel, { mirror: false, fit: "fill" }); })}>Voltar ao normal</button>
          </div>
          <p class="muted small">No quadro, arraste para mover e puxe os cantos para mudar o tamanho. Na lista de camadas, arraste para pôr na frente ou atrás.</p>
          <button class="sm photo-all" disabled={isBackdrop(draft.layers, sel)} onclick={asBackdrop}><Icon name="image" size={14} /> Usar como fundo</button>
          <button class="sm photo-all" onclick={photoEverywhere}><Icon name="layers" size={14} /> Usar em todas as cenas</button>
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
        <span class="label">Corte da fonte <small class="muted">· Alt + arrastar a borda</small></span>
        <div class="xywh">
          {#each [["left", "E"], ["top", "C"], ["right", "D"], ["bottom", "B"]] as [k, lbl]}
            <label class="num" title={{ left: "Esquerda", top: "Cima", right: "Direita", bottom: "Baixo" }[k]}><span>{lbl}</span>
              <input type="number" step="0.5" min="0" max="95" value={sel.crop?.[k as keyof Crop] ?? 0}
                onchange={(e) => setCrop(k as keyof Crop, num(e.currentTarget.value, 0, 95))} /><i>%</i>
            </label>
          {/each}
        </div>
        {#if hasCrop(sel.crop)}<button class="ghost sm uncrop" onclick={() => transform("r")}>Tirar o corte (Ctrl+R)</button>{/if}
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
          <Select value={sel.border} onchange={(v) => setSel("border", v)} options={strengths.map(([v, lbl]) => ({ value: v, label: lbl }))} />
        </label>
        <label class="prop">Sombra
          <Select value={sel.shadow} onchange={(v) => setSel("shadow", v)} options={strengths.map(([v, lbl]) => ({ value: v, label: lbl }))} />
        </label>
        {#if sel.type === "camera"}
          <span class="label">Efeitos</span>
          <label class="auto"><span>Espelhar</span>
            <input type="checkbox" class="switch" checked={sel.mirror} onchange={() => setSel("mirror", !sel.mirror)} />
          </label>
        {/if}
        <span class="label">Animação de entrada</span>
        <div class="anim">
          <Select value={sel.enter} onchange={(v) => setSel("enter", v)} options={enters.map(([v, lbl]) => ({ value: v, label: lbl }))} />
          <Select value={String(sel.enter_ms)} disabled={sel.enter === "none"} onchange={(v) => setSel("enter_ms", Number(v))}
            options={[200, 400, 600, 800, 1200].map((ms) => ({ value: String(ms), label: `${ms} ms` }))} />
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
  .menu .mg { font-size: 11px; text-transform: uppercase; letter-spacing: .06em; color: var(--mu); padding: 8px 10px 2px; }
  .layers { display: flex; flex-direction: column; gap: 6px; }
  .ly { display: flex; align-items: center; gap: 10px; padding: 8px; border-radius: 10px; border: 2px solid transparent; cursor: pointer; }
  .ly:hover { background: var(--s2); }
  .ly.on { border-color: var(--pr); background: var(--s2); }
  .ly.hidden .tx, .ly.hidden .ic { opacity: 0.4; }
  .grip { color: var(--dim); cursor: grab; display: flex; }
  .ic { width: 32px; height: 32px; border-radius: 8px; display: grid; place-items: center; background: var(--s3); color: var(--mu); flex: none; }
  .ic img { width: 100%; height: 100%; object-fit: cover; border-radius: inherit; }
  .ic.camera { color: var(--warn); } .ic.projection { color: var(--pr-l); }
  .tx { display: flex; flex-direction: column; min-width: 0; flex: 1; }
  .tx b { font-size: 13px; } .tx small { font-size: 11px; color: var(--mu); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .eye { background: none; color: var(--mu); width: 30px; height: 30px; padding: 0; display: grid; place-items: center; }
  .field { display: flex; flex-direction: column; gap: 6px; font-size: 13px; font-weight: 600; }
  .field :global(.ui-select), .field input { height: 38px; }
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
  .box.grp { outline: 2px dashed var(--pr-l); }
  /* Corte em verde, como no OBS (Alt segurado ou camada já cortada). */
  .box.on.cut, .canvas.alt .box.on { outline-color: #3ecf8e; }
  .canvas.alt .box.on .hd { border-color: #3ecf8e; background: #3ecf8e; }
  .hd { position: absolute; width: 10px; height: 10px; background: #fff; border: 1px solid var(--pr); border-radius: 2px; transform: translate(-50%, -50%); }
  .hd.nw { left: 0; top: 0; cursor: nwse-resize; } .hd.n { left: 50%; top: 0; cursor: ns-resize; } .hd.ne { left: 100%; top: 0; cursor: nesw-resize; }
  .hd.e { left: 100%; top: 50%; cursor: ew-resize; } .hd.se { left: 100%; top: 100%; cursor: nwse-resize; } .hd.s { left: 50%; top: 100%; cursor: ns-resize; }
  .hd.sw { left: 0; top: 100%; cursor: nesw-resize; } .hd.w { left: 0; top: 50%; cursor: ew-resize; }
  .size { position: absolute; left: 50%; top: calc(100% + 14px); transform: translateX(-50%); white-space: nowrap; padding: 3px 12px;
    border-radius: 999px; background: var(--pr-l); color: #fff; font-size: 12px; font-weight: 700; pointer-events: none; }
  .guide { position: absolute; background: var(--live); pointer-events: none; }
  .guide.v { top: -30px; bottom: -30px; width: 1px; } .guide.h { left: -30px; right: -30px; height: 1px; }
  .hint { padding: 0 26px; }
  .uncrop { align-self: flex-start; }
  .samples { display: grid; grid-template-columns: repeat(3, 1fr); gap: 18px; }
  .sample { display: flex; flex-direction: column; gap: 8px; }
  .sv { border-radius: 8px; overflow: hidden; }
  .ph { display: flex; flex-direction: column; gap: 2px; }
  .ph b { font-size: 17px; }
  .xywh { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 8px; }
  .num { display: flex; align-items: center; gap: 6px; background: var(--s2); border-radius: 8px; padding: 0 10px; font-size: 13px; }
  .num span { color: var(--dim); width: 14px; }
  .num input { flex: 1; min-width: 0; width: 100%; background: none; border: 0; height: 38px; padding: 0; }
  .num i { font-style: normal; color: var(--mu); }
  .prop { display: flex; align-items: center; justify-content: space-between; gap: 10px; padding: 0 0 0 10px; background: var(--s2);
    border-radius: 8px; font-size: 13px; color: var(--mu); }
  .prop :global(.ui-select), .prop input { height: 38px; background: none; border: 0; text-align: right; font-weight: 700; color: var(--tx); width: auto; }
  .prop input { width: 60px; }
  .prop > span { display: flex; align-items: center; gap: 4px; padding-right: 10px; font-weight: 700; color: var(--tx); }
  .photo-top { display: flex; align-items: center; gap: 10px; }
  .photo-top img { width: 112px; aspect-ratio: 16 / 9; object-fit: cover; border-radius: 8px; background: #000; }
  .slide { display: flex; flex-direction: column; gap: 4px; font-size: 13px; color: var(--mu); }
  .slide span { display: flex; justify-content: space-between; }
  .slide b { color: var(--tx); font-variant-numeric: tabular-nums; }
  .slide input { width: 100%; accent-color: var(--pr); }
  .photo-btns { display: flex; flex-wrap: wrap; gap: 6px; }
  .photo-btns .sm, .photo-all { display: inline-flex; align-items: center; gap: 6px; }
  .sm-on { background: var(--pr); color: #fff; }
  .anim { display: grid; grid-template-columns: 1fr 118px; gap: 8px; }
  .anim :global(.ui-select) { height: 38px; padding: 0 8px 0 10px; }
  .danger-ghost { margin-top: 10px; background: none; color: var(--live); display: flex; align-items: center; gap: 6px; justify-content: center; }
  .models { margin-top: auto; display: flex; flex-direction: column; gap: 8px; padding: 14px; border-radius: 12px; background: var(--s2); }
  .models b { display: flex; align-items: center; gap: 8px; color: var(--tx); }
  .models :global(svg) { color: var(--warn); }
  .sm { height: 32px; font-size: 12px; align-self: flex-start; }
</style>
