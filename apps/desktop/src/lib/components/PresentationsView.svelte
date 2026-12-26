<script lang="ts">
  // Mídia › Apresentações: PowerPoint e PDF guardados (importados aqui ou enviados pelo
  // celular). Projetar põe no telão; Próximo (→, botão, celular) passa os slides.
  import { onMount } from "svelte";
  import { live } from "../live.svelte";
  import { api, inTauri, onPresentations, type Presentation } from "../api";
  import { fmtSize, mediaUrl } from "../media";
  import { isPresentation, pickPresentation, presInbox } from "../presentations.svelte";
  import Icon from "./Icon.svelte";
  import ImportView from "./ImportView.svelte";
  import SlideView from "./SlideView.svelte";

  let { query = "" }: { query?: string } = $props();

  let list = $state<Presentation[]>([]);
  let loaded = $state(false);
  let request = $state<{ path: string } | null>(null);
  let importing = $state(false);
  let picked = $state<number | null>(null);
  let menuFor = $state<number | null>(null);
  let renaming = $state<{ id: number; title: string } | null>(null);

  async function load() {
    try {
      list = await api.listPresentations(query);
      loaded = true;
    } catch (e) {
      live.showError(String(e));
    }
  }
  $effect(() => {
    void query;
    const t = setTimeout(load, 120);
    return () => clearTimeout(t);
  });

  function open(path: string) {
    request = { path };
    importing = true;
  }

  /** Botão Importar da Mídia. */
  export async function importFile() {
    if (!inTauri) return live.showError("Importar PowerPoint e PDF funciona no programa instalado (não na demonstração).");
    const p = await pickPresentation();
    if (p) open(p);
  }

  onMount(() => {
    void onPresentations(load);
    // Arquivo solto numa outra aba da Mídia.
    if (presInbox.path) {
      open(presInbox.path);
      presInbox.path = null;
    }
    // Arrastar PowerPoint ou PDF para a janela.
    let stop: (() => void) | undefined;
    if (inTauri) {
      import("@tauri-apps/api/webview").then(async ({ getCurrentWebview }) => {
        stop = await getCurrentWebview().onDragDropEvent((e) => {
          if (e.payload.type !== "drop") return;
          const p = e.payload.paths.find(isPresentation);
          if (p) open(p);
          else if (e.payload.paths.length) live.showError("Aqui entram PowerPoint e PDF. Fotos, vídeos e músicas vão nas outras abas da Mídia.");
        });
      });
    }
    return () => stop?.();
  });

  // Apresentação no ar (o item do culto guarda "presentation:<id>").
  const liveSource = $derived.by(() => {
    const st = live.state;
    const c = st?.live;
    return c ? (st.service.items.find((i) => i.id === c.item)?.source ?? null) : null;
  });
  const onAir = (p: Presentation) => liveSource === `presentation:${p.id}`;

  const project = (p: Presentation) => live.send({ type: "show_presentation", id: p.id });

  async function addToService(p: Presentation) {
    menuFor = null;
    await live.send({ type: "add_presentation", title: p.title, slides: p.slides });
    live.showInfo(`“${p.title}” entrou no culto.`);
  }

  async function saveName() {
    if (!renaming) return;
    try {
      await api.renamePresentation(renaming.id, renaming.title);
      renaming = null;
      await load();
    } catch (e) {
      live.showError(String(e));
    }
  }

  async function remove(p: Presentation) {
    menuFor = null;
    if (!confirm(`Apagar “${p.title}” da Mídia? As imagens dos slides também são apagadas.`)) return;
    try {
      await api.deletePresentation(p.id);
      await load();
    } catch (e) {
      live.showError(String(e));
    }
  }

  function meta(p: Presentation) {
    const parts = [`${p.slides.length} slides`];
    if (p.size_bytes) parts.push(fmtSize(p.size_bytes));
    return parts.join(" · ");
  }

  function onKey(e: KeyboardEvent, p: Presentation) {
    if (e.key === "Enter") {
      e.preventDefault();
      e.stopPropagation();
      project(p);
    }
  }
</script>

<svelte:window onclick={() => (menuFor = null)} />

{#if importing}
  <ImportView {request} onclose={() => { importing = false; request = null; load(); }} />
{:else if loaded && !list.length}
  <div class="pempty">
    <div class="pbig"><Icon name="file" size={34} /></div>
    <h2>{query ? "Nada encontrado" : "Nenhuma apresentação ainda"}</h2>
    {#if !query}
      <p class="muted">
        PowerPoint (.pptx, .ppt, .odp) e PDF viram slides e ficam guardados aqui. Importe deste computador ou envie pelo
        celular (Mídia › Do celular › Apresentação).
      </p>
      <button class="primary" onclick={importFile}><Icon name="upload" size={16} /> Importar apresentação</button>
    {/if}
  </div>
{:else}
  <div class="pgrid scroll">
    {#each list as p (p.id)}
      <!-- Grupo, não botão: dentro de um botão, "Projetar" e "⋮" somem para a acessibilidade. -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
      <div
        class={["pcard", { sel: picked === p.id, cur: onAir(p) }]}
        role="group"
        aria-label={p.title}
        tabindex="0"
        onclick={() => (picked = p.id)}
        ondblclick={() => project(p)}
        onkeydown={(e) => onKey(e, p)}
      >
        <div class="pthumb">
          {#if p.slides[0]?.image}
            <img src={mediaUrl(p.slides[0].image)} alt="" loading="lazy" decoding="async" />
          {:else if p.slides[0]}
            <SlideView slide={p.slides[0]} wallpaper={live.state?.wallpaper ?? { type: "color", color: "#000" }} />
          {/if}
          {#if onAir(p)}<span class="pbadge">NO TELÃO</span>{/if}
          {#if p.from_phone}<span class="ptag"><Icon name="phone" size={10} /> Do celular</span>{/if}
        </div>
        <div class="pinfo">
          {#if renaming?.id === p.id}
            <!-- svelte-ignore a11y_autofocus -->
            <input class="prename" bind:value={renaming.title} autofocus
              onclick={(e) => e.stopPropagation()}
              onkeydown={(e) => { e.stopPropagation(); if (e.key === "Enter") saveName(); if (e.key === "Escape") renaming = null; }}
              onblur={saveName} />
          {:else}
            <strong title={p.title}>{p.title}</strong>
          {/if}
          <span class="muted">{meta(p)}</span>
        </div>
        <div class="pactions">
          <button class="primary sm" title="Projetar agora (Próximo passa os slides)" onclick={(e) => { e.stopPropagation(); project(p); }}>
            <Icon name="play" size={12} /> Projetar
          </button>
          <span class="spacer"></span>
          <div class="pmenu-wrap">
            <button class="ghost sm icon" title="Mais opções" aria-label="Mais opções" onclick={(e) => { e.stopPropagation(); menuFor = menuFor === p.id ? null : p.id; }}>
              <Icon name="more" size={16} />
            </button>
            {#if menuFor === p.id}
              <div class="pmenu" role="menu" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={() => {}}>
                <button role="menuitem" class="ghost" onclick={() => addToService(p)}><Icon name="plus" size={14} /> Adicionar ao culto</button>
                <button role="menuitem" class="ghost" onclick={() => { menuFor = null; renaming = { id: p.id, title: p.title }; }}><Icon name="edit" size={14} /> Renomear</button>
                <button role="menuitem" class="ghost danger" onclick={() => remove(p)}><Icon name="trash" size={14} /> Apagar</button>
              </div>
            {/if}
          </div>
        </div>
      </div>
    {/each}
  </div>
{/if}

<style>
  .pgrid { flex: 1; min-height: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 14px; align-content: start; padding: 2px; }
  .pcard { display: flex; flex-direction: column; border-radius: 12px; background: var(--s1); cursor: pointer;
    box-shadow: inset 0 0 0 1px var(--bd); outline: none; }
  .pcard:hover { box-shadow: inset 0 0 0 1px var(--dim); }
  .pcard.sel, .pcard:focus-visible { box-shadow: 0 0 0 2px var(--pr); }
  .pcard.cur { box-shadow: 0 0 0 2px var(--live); }
  .pthumb { position: relative; aspect-ratio: 16 / 9; border-radius: 12px 12px 0 0; overflow: hidden; background: #000; }
  .pthumb img { width: 100%; height: 100%; object-fit: contain; display: block; }
  .pbadge { position: absolute; left: 8px; top: 8px; padding: 2px 8px; border-radius: 6px; font-size: 10px; font-weight: 800;
    letter-spacing: .06em; background: var(--live); color: #fff; }
  .ptag { position: absolute; left: 8px; bottom: 8px; display: inline-flex; align-items: center; gap: 4px; padding: 2px 7px;
    border-radius: 6px; background: rgba(0, 0, 0, 0.72); color: #fff; font-size: 10px; font-weight: 700; }
  .pinfo { display: flex; flex-direction: column; gap: 2px; padding: 10px 12px 4px; min-width: 0; }
  .pinfo strong { font-size: 14px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .pinfo .muted { font-size: 12px; }
  .prename { height: 30px; font-size: 14px; }
  .pactions { display: flex; align-items: center; gap: 6px; padding: 6px 8px 10px 12px; }
  .spacer { flex: 1; }
  .sm { height: 30px; padding: 0 10px; font-size: 12px; }
  .icon { width: 30px; padding: 0; }
  .pmenu-wrap { position: relative; }
  .pmenu { position: absolute; right: 0; bottom: 34px; z-index: 5; min-width: 210px; display: flex; flex-direction: column;
    padding: 6px; border-radius: 12px; background: var(--s1); box-shadow: 0 12px 32px rgba(0, 0, 0, 0.35), inset 0 0 0 1px var(--bd); }
  .pmenu button { justify-content: flex-start; height: 34px; font-weight: 500; color: var(--tx); }
  .pmenu .danger { color: var(--live); }
  .pempty { flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 10px; text-align: center; }
  .pempty h2 { margin: 6px 0 0; font-size: 18px; }
  .pempty p { max-width: 460px; line-height: 1.6; margin: 0 0 8px; }
  .pbig { width: 72px; height: 72px; border-radius: 20px; display: grid; place-items: center; color: var(--pr-l);
    background: color-mix(in srgb, var(--pr) 14%, transparent); }
</style>
