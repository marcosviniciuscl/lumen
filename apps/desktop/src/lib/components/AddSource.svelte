<script lang="ts" module>
  // Tipos de fonte do botão "Adicionar fonte" (como o "+" do OBS): escolhe o
  // tipo e esta janela abre para configurar.
  export type AddKind = "phone" | "camera" | "screen" | "window" | "browser";
  export const ADD_KINDS: { kind: AddKind; icon: string; label: string; hint: string; pc: boolean }[] = [
    { kind: "phone", icon: "phone", label: "Celular", hint: "câmera do app Lumen", pc: false },
    { kind: "camera", icon: "camera", label: "Webcam ou placa de captura", hint: "filmadora pelo HDMI-USB", pc: true },
    { kind: "screen", icon: "monitor", label: "Tela inteira", hint: "um monitor deste computador", pc: true },
    { kind: "window", icon: "layers", label: "Janela", hint: "um programa aberto", pc: true },
    { kind: "browser", icon: "globe", label: "Navegador", hint: "página da internet, live do YouTube", pc: true },
  ];
</script>

<script lang="ts">
  import { confirmed } from "../confirm";
  import { onDestroy, untrack } from "svelte";
  import { api, type BrowserInfo, type LocalCamera, type ScreenSource } from "../api";
  import { live } from "../live.svelte";
  import { browsers } from "../browsers.svelte";
  import { shortUrl, sourceKind } from "../sources";
  import Icon from "./Icon.svelte";

  let { kind, onclose }: { kind: AddKind; onclose: () => void } = $props();
  const info = $derived(ADD_KINDS.find((k) => k.kind === kind)!);

  let dialog: HTMLDialogElement | undefined = $state();
  $effect(() => {
    if (dialog && !dialog.open) dialog.showModal();
  });
  const close = () => {
    dialog?.close();
    onclose();
  };

  let busy = $state(false);
  let name = $state("");
  let picked = $state<string | null>(null);

  // ---- Webcam ----
  let locals = $state<LocalCamera[] | null>(null);
  const loadLocals = () =>
    api
      .localCameras()
      .then((l) => {
        locals = l;
        // Tiraram o cabo da escolhida.
        if (picked && !l.some((c) => c.device === picked)) picked = null;
        // Uma câmera só (e ainda desligada): já vem escolhida.
        const free = l.filter((c) => !c.on);
        if (l.length === 1 && free.length === 1 && !picked) choose(free[0].device);
      })
      .catch(() => (locals = []));

  // ---- Tela e janela (com miniaturas) ----
  let found = $state<ScreenSource[] | null>(null);
  let note = $state<string | null>(null);
  let thumbs = $state<Record<string, string | null>>({});
  let loadId = 0;
  async function loadScreens() {
    const my = ++loadId;
    found = null;
    const r = await api.screenSources().catch((e) => ({ list: [], note: String(e) }));
    if (my !== loadId) return;
    note = r.note;
    found = r.list.filter((x) => x.kind === kind);
    if (found.length === 1 && !found[0].on) choose(found[0].key);
    // Uma miniatura de cada vez (não pesa o computador).
    for (const f of found) {
      if (my !== loadId) return;
      const url = await api.screenThumb(f.key);
      if (my !== loadId) {
        if (url) URL.revokeObjectURL(url);
        return;
      }
      thumbs[f.key] = url;
    }
  }
  onDestroy(() => {
    loadId++;
    for (const u of Object.values(thumbs)) if (u) URL.revokeObjectURL(u);
  });

  // ---- Navegador ----
  let url = $state("");
  const saved = $derived((browsers.list?.sources ?? []).filter((b) => !b.on));

  const phones = $derived((live.state?.cameras ?? []).filter((c) => sourceKind(c.id) === "phone"));

  // Webcam ligada com esta janela aberta aparece sozinha.
  function watchLocals() {
    let on = true, t: ReturnType<typeof setTimeout> | undefined;
    const next = async () => {
      await loadLocals();
      if (on) t = setTimeout(next, 2000);
    };
    void next();
    return () => {
      on = false;
      clearTimeout(t);
    };
  }

  $effect(() => {
    if (kind === "camera") return untrack(watchLocals);
    else if (kind === "screen" || kind === "window") loadScreens();
    else if (kind === "browser") void browsers.load();
  });

  // Nome sugerido pela fonte escolhida. O que a pessoa digitou fica (antes, escolher a câmera
  // depois de digitar apagava o nome).
  let suggested = "";
  function choose(key: string) {
    picked = key;
    let n: string | null = null;
    if (kind === "camera") n = locals?.find((c) => c.device === key)?.name ?? "";
    else {
      const f = found?.find((x) => x.key === key);
      if (f) n = kind === "window" ? `Janela: ${f.name}` : f.name;
    }
    if (n === null) return;
    if (!name.trim() || name === suggested) name = n;
    suggested = n;
  }

  const ready = $derived(kind === "browser" ? !!url.trim() : kind === "phone" ? true : !!picked);

  async function add() {
    if (kind === "phone") return close();
    if (!ready || busy) return;
    busy = true;
    try {
      if (kind === "camera") await api.setLocalCamera(picked!, name.trim() || picked!, true);
      else if (kind === "screen" || kind === "window") await api.setScreenSource(picked!, name.trim() || picked!, true);
      else {
        const info = await api.browserSave({ id: "", name, url, muted: false, volume: 100 });
        await api.browserSetOn(info.id, true);
      }
      live.showInfo("Fonte adicionada. Ponha numa cena em Editar cena › Adicionar.");
      close();
    } catch (e) {
      live.showError(String(e));
    } finally {
      busy = false;
    }
  }
  async function turnOnSaved(b: BrowserInfo) {
    busy = true;
    try {
      await api.browserSetOn(b.id, true);
      close();
    } catch (e) {
      live.showError(String(e));
    } finally {
      busy = false;
    }
  }
  async function removeSaved(b: BrowserInfo) {
    if (!(await confirmed(`Remover a página “${b.name}”?`))) return;
    await api.browserRemove(b.id).catch((e) => live.showError(String(e)));
  }
</script>

<dialog class="as" bind:this={dialog} oncancel={(e) => { e.preventDefault(); close(); }}>
  <form method="dialog" class="as-in" onsubmit={(e) => { e.preventDefault(); void add(); }}>
    <header>
      <span class="as-ic"><Icon name={info.icon} size={18} /></span>
      <div class="grow"><h2>{info.label}</h2><span class="muted small">{info.hint}</span></div>
      <button type="button" class="ghost as-x" onclick={close} aria-label="Fechar"><Icon name="x" /></button>
    </header>

    <div class="as-body">
      {#if kind === "phone"}
        <p>No celular, abra o app <b>Lumen</b> e toque em <b>Câmera do celular</b> (aba Mais). Ele aparece em Fontes sozinho; ponha-o numa cena em Editar cena › Adicionar.</p>
        {#if phones.length}
          <span class="label">Conectados agora</span>
          {#each phones as c (c.id)}<div class="row"><Icon name="phone" size={16} /> {c.name}</div>{/each}
        {:else}
          <p class="muted small">Nenhum celular mandando câmera agora.</p>
        {/if}
      {:else if kind === "camera"}
        {#if locals === null}
          <p class="muted">Procurando…</p>
        {:else if !locals.length}
          <p class="muted">Nenhuma webcam ou placa de captura encontrada. Ligue o cabo: ela aparece aqui sozinha.</p>
        {:else}
          <div class="list">
            {#each locals as c (c.device)}
              <button type="button" class={["row pick", { on: picked === c.device }]} disabled={c.on} onclick={() => choose(c.device)}>
                <Icon name="camera" size={16} />
                <span class="grow ell">{c.name} <span class="muted small">{c.path === "test" ? "" : c.path}</span></span>
                {#if c.on}<span class="tag">já adicionada</span>{/if}
              </button>
            {/each}
          </div>
        {/if}
        <p class="muted small">Feche outros programas que estejam usando a câmera.</p>
      {:else if kind === "screen" || kind === "window"}
        {#if note}
          <p>{note}</p>
        {:else if found === null}
          <p class="muted">Procurando…</p>
        {:else if !found.length}
          <p class="muted">{kind === "window" ? "Nenhuma janela aberta." : "Nenhuma tela encontrada."}</p>
        {:else}
          <div class="grid">
            {#each found as f (f.key)}
              <button type="button" class={["tile", { on: picked === f.key }]} disabled={f.on} onclick={() => choose(f.key)} ondblclick={() => { choose(f.key); void add(); }}>
                <span class="th">
                  {#if thumbs[f.key]}<img src={thumbs[f.key]} alt="" />{:else}<Icon name={kind === "screen" ? "monitor" : "layers"} size={26} />{/if}
                  {#if f.on}<span class="tag">já adicionada</span>{/if}
                </span>
                <b class="ell">{f.name}</b>
                <span class="muted small ell">{f.detail || " "}</span>
              </button>
            {/each}
          </div>
        {/if}
        {#if kind === "window"}<p class="muted small">A janela pode ficar atrás de outras, mas não minimizada. O mouse não aparece.</p>{/if}
      {:else if kind === "browser"}
        {#if browsers.list && !browsers.list.available}
          <p>{browsers.list.note}</p>
        {:else}
          <p class="muted small">Uma página da internet dentro do Lumen, sem janela e sem mouse na frente. O som só toca quando ela está no ar.</p>
          <label class="field">Endereço
            <input bind:value={url} placeholder="Ex.: youtube.com/@igreja/live" spellcheck="false" />
          </label>
          {#if saved.length}
            <span class="label">Páginas salvas</span>
            <div class="list">
              {#each saved as b (b.id)}
                <div class="row">
                  <Icon name="globe" size={16} />
                  <span class="grow ell">{b.name} <span class="muted small">{shortUrl(b.url)}</span></span>
                  <button type="button" class="sm ghost" title="Remover" aria-label="Remover" onclick={() => removeSaved(b)}><Icon name="trash" size={14} /></button>
                  <button type="button" class="sm" disabled={busy} onclick={() => turnOnSaved(b)}>Ligar</button>
                </div>
              {/each}
            </div>
          {/if}
        {/if}
      {/if}

      {#if kind !== "phone" && !(kind === "browser" && browsers.list && !browsers.list.available) && !note}
        <label class="field">Nome da fonte
          <input bind:value={name} placeholder={kind === "browser" ? "Ex.: Live da sede" : "Como aparece nas cenas"} />
        </label>
      {/if}
    </div>

    <footer>
      {#if kind === "camera"}<button type="button" class="ghost sm" onclick={loadLocals}><Icon name="restart" size={13} /> Atualizar</button>{/if}
      {#if kind === "screen" || kind === "window"}<button type="button" class="ghost sm" onclick={loadScreens}><Icon name="restart" size={13} /> Atualizar</button>{/if}
      <span class="grow"></span>
      {#if kind === "phone"}
        <button class="primary">Entendi</button>
      {:else}
        <button type="button" onclick={close}>Cancelar</button>
        {#if !ready && kind !== "browser"}<span class="as-hint">{kind === "camera" ? "Clique numa câmera" : "Clique numa tela ou janela"}</span>{/if}
        <button class="primary" disabled={!ready || busy}>{busy ? "Abrindo…" : "Adicionar"}</button>
      {/if}
    </footer>
  </form>
</dialog>

<style>
  .as-hint { font-size: 12px; color: var(--mu); align-self: center; }
  .as { width: min(760px, 94vw); max-height: 88vh; padding: 0; background: var(--s1); color: var(--tx); border: 1px solid var(--bd); border-radius: 16px; }
  .as::backdrop { background: rgba(0, 0, 0, 0.6); }
  .as-in { display: flex; flex-direction: column; max-height: 88vh; }
  header { display: flex; align-items: center; gap: 12px; padding: 18px 20px 10px; }
  header h2 { margin: 0; font-size: 18px; }
  .as-ic { width: 38px; height: 38px; display: grid; place-items: center; border-radius: 10px; background: var(--s2); color: var(--pr-l); flex: none; }
  .as-x { width: 36px; padding: 0; }
  .as-body { display: flex; flex-direction: column; gap: 10px; padding: 6px 20px 14px; overflow-y: auto; min-height: 120px; }
  .as-body p { margin: 0; }
  footer { display: flex; align-items: center; gap: 10px; padding: 12px 20px 18px; border-top: 1px solid var(--bd); }
  .grow { flex: 1; }
  .small { font-size: 12px; }
  .label { font-size: 12px; font-weight: 800; letter-spacing: 0.14em; color: var(--mu); text-transform: uppercase; margin-top: 4px; }
  .field { display: flex; flex-direction: column; gap: 6px; font-size: 13px; color: var(--mu); }
  .field input { height: 38px; }
  .list { display: flex; flex-direction: column; gap: 6px; max-height: 300px; overflow-y: auto; }
  .row { display: flex; align-items: center; gap: 10px; padding: 8px 10px; background: var(--s2); border-radius: 10px; min-height: 40px; text-align: left; }
  .pick { border: 2px solid transparent; }
  .pick.on, .tile.on { border-color: var(--pr); }
  .pick:disabled, .tile:disabled { opacity: 0.55; cursor: default; }
  .ell { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); gap: 10px; }
  .tile { display: flex; flex-direction: column; align-items: stretch; justify-content: flex-start; gap: 4px; padding: 6px 6px 8px; border-radius: 12px; background: var(--s2); border: 2px solid transparent;
    text-align: left; height: auto; min-width: 0; }
  .tile b { font-size: 13px; }
  .th { position: relative; aspect-ratio: 16 / 9; border-radius: 8px; overflow: hidden; background: #000; display: grid; place-items: center; color: var(--dim); }
  .th img { width: 100%; height: 100%; object-fit: contain; }
  .tag { font-size: 11px; padding: 2px 8px; border-radius: 999px; background: var(--s3); color: var(--mu); white-space: nowrap; }
  .th .tag { position: absolute; left: 6px; top: 6px; }
  .sm { height: 32px; padding: 0 12px; font-size: 12px; display: inline-flex; align-items: center; gap: 6px; }
</style>
