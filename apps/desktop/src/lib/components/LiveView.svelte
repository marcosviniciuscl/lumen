<script lang="ts">
  // Tela "Ao vivo" (a primeira do programa): o que está no telão agora, com
  // Anterior/Próximo, os modos (Limpar, Fundo, Logo, Preto), o player e os
  // slides do item no ar. Com nada (ou só mídia) no ar: busca e os itens
  // projetados por último. Faz o papel do painel da direita, que some aqui.
  // Não há prancha no Penpot: segue o design system (00) e o Ao vivo do
  // celular (11b).
  import { live } from "../live.svelte";
  import { onMount } from "svelte";
  import { api, onMedia, type MediaItem, type OutputMode, type ServiceItem } from "../api";
  import { KIND_COLOR, KIND_LABEL } from "../kinds";
  import { recent } from "../recent.svelte";
  import { screens } from "../screens.svelte";
  import { sound } from "../sound.svelte";
  import Icon from "./Icon.svelte";
  import SlideView from "./SlideView.svelte";
  import Player from "./Player.svelte";
  import LiveTools from "./LiveTools.svelte";

  /** Texto digitado na busca grande: abre a busca geral (Ctrl+K) com ele. */
  let { onsearch }: { onsearch: (text: string) => void } = $props();

  const s = $derived(live.state);

  // Mesmo critério do painel da direita: sem libmpv e sem telão aberto, o som
  // do vídeo sai do monitor.
  onMount(() => screens.init());
  const monitorSound = $derived(!sound.available && !screens.open.includes("main"));

  let library = $state<MediaItem[]>([]);
  const loadLibrary = () => api.listMedia("all", "").then((l) => (library = l)).catch(() => {});
  onMount(() => {
    loadLibrary();
    onMedia(loadLibrary);
  });
  const nameOf = (file: string) => library.find((m) => m.file === file)?.name ?? "";

  const liveItem = $derived(live.item(s?.live?.item));
  const slideNo = $derived(s?.live?.slide ?? 0);
  // Item de texto no ar (música, Bíblia, texto, apresentação): mostra os slides.
  const textItem = $derived(liveItem && !liveItem.media && liveItem.slides.length ? liveItem : null);
  const nextItem = $derived(live.item(s?.preview?.item));

  const SHOWING: Record<string, string> = { countdown: "Contagem regressiva", quiz: "Quiz bíblico", raffle: "Sorteio" };
  const modeLabel: Record<string, string> = { clear: "Texto oculto", background: "Só papel de parede", logo: "Logo", black: "Tela preta" };
  const modes: { mode: OutputMode; label: string; key: string }[] = [
    { mode: "clear", label: "Limpar", key: "F1" },
    { mode: "background", label: "Fundo", key: "F2" },
    { mode: "logo", label: "Logo", key: "F3" },
    { mode: "black", label: "Preto", key: "F4" },
  ];

  // "João 3" + "3:16" → "João 3:16"; a versão vem do source ("João 3|ARC").
  function itemLine(it: ServiceItem, i: number) {
    const sl = it.slides[i];
    if (it.kind === "bible" && sl) {
      const version = it.source?.split("|")[1];
      return [`${it.title.replace(/\s+\d+$/, "")} ${sl.label}`, version].filter(Boolean).join(" · ");
    }
    const pos = it.slides.length > 1 ? `${i + 1}/${it.slides.length}` : "";
    return [it.title, it.kind === "presentation" ? "" : sl?.label, pos].filter(Boolean).join(" · ");
  }

  // O que está no telão, de cima para baixo.
  const onAir = $derived.by(() => {
    if (!s) return [];
    const out: string[] = [];
    if (s.interactive.showing) out.push(SHOWING[s.interactive.showing] ?? "Interativo");
    if (liveItem && s.live) out.push(itemLine(liveItem, slideNo));
    if (s.live_camera) out.push(`Câmera: ${s.cameras.find((c) => c.id === s.live_camera)?.name ?? "câmera"}`);
    if (s.live_media && s.live_media_item !== s.live?.item) {
      const name = live.item(s.live_media_item)?.title ?? (s.live_media.name || nameOf(s.live_media.file));
      const kind = s.live_media.kind === "video" ? (s.live_media.looped && !s.live_media_item ? "Fundo em vídeo" : "Vídeo") : "Imagem";
      out.push(name ? `${kind}: ${name}` : kind);
    }
    if (s.live_audio) out.push(`Música: ${live.item(s.live_audio_item)?.title ?? (s.live_audio.name || nameOf(s.live_audio.file) || "tocando")}`);
    return out;
  });
  const anything = $derived(!!s && (!!s.live || !!s.live_media || !!s.live_camera || !!s.interactive.showing));

  const nextText = $derived(s?.preview_slide?.text?.split("\n").filter((l) => l.trim()).join(" / ") ?? "");
  const nextLine = $derived(
    nextItem && s?.preview ? (nextItem.id !== liveItem?.id ? itemLine(nextItem, s.preview.slide) : (nextItem.slides[s.preview.slide]?.label ?? "")) : "",
  );

  function clickSlide(e: MouseEvent, i: number) {
    if (!textItem) return;
    // Clique: ao vivo. Ctrl/Cmd + clique: só prévia.
    live.send({ type: e.ctrlKey || e.metaKey ? "preview" : "go_live", item: textItem.id, slide: i });
  }
  const isPrev = (i: number) => !!textItem && s?.preview?.item === textItem.id && s.preview.slide === i;

  // O slide no ar fica sempre à vista na lista.
  function follow(el: HTMLElement) {
    el.scrollIntoView({ block: "nearest", behavior: "smooth" });
  }

  // Projetados por último (com o slide em que pararam), depois o resto do culto.
  const recents = $derived.by(() => {
    const items = s?.service.items ?? [];
    const seen = new Set<string>();
    const out: ServiceItem[] = [];
    for (const e of recent.list) {
      const it = items.find((x) => x.id === e.id);
      if (it && !seen.has(it.id)) {
        seen.add(it.id);
        out.push(it);
      }
    }
    for (const it of [...items].reverse()) if (!seen.has(it.id)) out.push(it);
    return out.slice(0, 8);
  });
  function resume(it: ServiceItem) {
    const slide = Math.min(recent.slideOf(it.id), Math.max(0, it.slides.length - 1));
    live.send({ type: "go_live", item: it.id, slide });
  }
  function stoppedAt(it: ServiceItem) {
    const i = recent.slideOf(it.id);
    if (it.kind === "bible") return it.slides[i] ? `parou em ${it.slides[i].label}` : "";
    if (it.kind === "song" && it.slides.length > 1) return it.slides[i] ? `parou em ${it.slides[i].label}` : "";
    return it.subtitle;
  }

  let query = $state("");
  function typed() {
    if (!query) return;
    onsearch(query);
    query = "";
  }
</script>

{#if s}
<div class="lv scroll">
  <div class="lv-top">
    <div class="lv-main">
      <div class="lv-head">
        <span class={["lv-dot", { off: !anything }]}></span>
        <span class={["lv-what", { off: !anything }]}>{anything ? "AO VIVO" : "NADA NO AR"}</span>
        {#if s.mode !== "normal"}<span class="lv-mode-tag">{modeLabel[s.mode]}</span>{/if}
        <span class="lv-grow"></span>
        {#if s.live || s.live_media || s.live_camera}
          <button class="ghost lv-off" title="Tira texto e mídia: volta ao papel de parede" onclick={() => live.send({ type: "clear_live" })}>
            <Icon name="x" size={14} /> Tirar tudo
          </button>
        {/if}
      </div>
      <h1 class="lv-title">{onAir.length ? onAir[0] : "Só o papel de parede"}</h1>
      {#if onAir.length > 1}<div class="lv-also">{onAir.slice(1).join(" · ")}</div>{/if}

      <div class="lv-monitor">
        <SlideView interactive={s.interactive} stack={s.stack} audible={monitorSound} slide={s.live_slide} wallpaper={s.wallpaper} mode={s.mode} alert={s.alert}
          animate={s.transition === "fade" && live.perf.transitions} durationMs={s.transition_ms}
          effects={live.perf.text_effects} logoText={live.general?.church_name}
          media={s.live_media} camera={s.live_camera} playback={s.playback}
          motion={live.perf.live_thumbnails || monitorSound} videoBackground={live.perf.video_backgrounds} />
      </div>

      <div class="lv-nav">
        <button class="lv-prev" onclick={() => live.send({ type: "prev" })}><Icon name="chevronLeft" size={22} /> Anterior</button>
        <button class="primary lv-next" onclick={() => live.send({ type: "next" })}>
          <span class="lv-next-t">Próximo <Icon name="chevronRight" size={22} /></span>
          <small>→ · Espaço · celular</small>
        </button>
      </div>
      <div class="lv-modes">
        {#each modes as m}
          <button class={["lv-mode", { on: s.mode === m.mode }]} onclick={() => live.send({ type: "toggle_mode", mode: m.mode })}>
            {m.label}<small>{m.key}</small>
          </button>
        {/each}
      </div>
      {#if s.live_media?.kind === "video" || s.live_audio}<div class="lv-player"><Player {nameOf} /></div>{/if}
    </div>

    <div class="lv-side">
      <div class="lv-side-in">
        <span class="label lv-next-l">Próximo</span>
        <div class="lv-prevmon">
          <SlideView slide={s.preview_slide} wallpaper={s.wallpaper} effects={live.perf.text_effects}
            media={s.preview_media ?? (s.preview_slide?.text && (!s.live_media_item || s.live_media?.looped) ? s.live_media : null)} playback={s.playback} />
        </div>
        <div class="lv-nexttxt">
          <span class={{ dim: !nextText }}>{nextText || "—"}</span>
          {#if nextLine}<small>{nextLine}</small>{/if}
        </div>
        <LiveTools />
      </div>
    </div>
  </div>

  {#if textItem}
    <div class="lv-slides">
      <div class="lv-slides-head">
        <span class="lv-bar" style:background={KIND_COLOR[textItem.kind]}></span>
        <strong>{textItem.title}</strong>
        <span class="muted">{KIND_LABEL[textItem.kind]} · {textItem.slides.length} {textItem.slides.length === 1 ? "slide" : "slides"}</span>
      </div>
      <div class="lv-gridwrap scroll">
      <div class="lv-grid">
        {#each textItem.slides as slide, i}
          {#if i === slideNo}
            <button class="lv-card on" onclick={(e) => clickSlide(e, i)} {@attach follow}>
              <span class="lv-card-h"><b>{slide.label || i + 1}</b><span class="lv-badge">AO VIVO</span></span>
              {#if textItem.kind === "presentation"}
                <span class="lv-thumb"><SlideView {slide} wallpaper={s.wallpaper} effects={false} /></span>
              {:else}
                <span class="lv-card-t">{slide.text || "(slide vazio)"}</span>
              {/if}
            </button>
          {:else}
            <button class={["lv-card", { prev: isPrev(i) }]} onclick={(e) => clickSlide(e, i)}>
              <span class="lv-card-h"><b>{slide.label || i + 1}</b>{#if isPrev(i)}<span class="lv-badge pv">PRÓXIMO</span>{:else}<span class="lv-n">{i + 1}</span>{/if}</span>
              {#if textItem.kind === "presentation"}
                <span class="lv-thumb"><SlideView {slide} wallpaper={s.wallpaper} effects={false} /></span>
              {:else}
                <span class="lv-card-t">{slide.text || "(slide vazio)"}</span>
              {/if}
            </button>
          {/if}
        {/each}
      </div>
      <p class="lv-hint">Clique para projetar · Ctrl + clique deixa na prévia · ← → passam os slides</p>
      </div>
    </div>
  {:else}
    <div class="lv-start">
      <label class="lv-search">
        <Icon name="search" size={20} />
        <input bind:value={query} oninput={typed} placeholder="Digite um versículo (jo 3 16) ou o nome de uma música…" />
        <kbd>Ctrl K</kbd>
      </label>
      {#if recents.length}
        <span class="label">Projetados por último</span>
        <div class="lv-recent">
          {#each recents as it (it.id)}
            <button class="lv-ritem" onclick={() => resume(it)} title="Projetar de novo">
              <span class="lv-bar" style:background={KIND_COLOR[it.kind]}></span>
              <span class="lv-rtxt">
                <strong>{it.title}</strong>
                <small>{KIND_LABEL[it.kind]}{stoppedAt(it) ? ` · ${stoppedAt(it)}` : ""}</small>
              </span>
              <Icon name="play" size={14} />
            </button>
          {/each}
        </div>
      {:else}
        <p class="muted lv-empty">Nada projetado ainda. Use a busca acima, ou abra a Bíblia e as Músicas no menu ao lado.</p>
      {/if}
    </div>
  {/if}
</div>
{/if}

<style>
  .lv { height: 100%; padding: 18px 24px 16px; display: flex; flex-direction: column; gap: 18px; }
  .lv > * { flex-shrink: 0; }
  /* Os slides rolam sozinhos: seguir o slide no ar não tira o monitor da tela. */
  .lv > .lv-slides { flex: 1 1 0; min-height: 200px; display: flex; flex-direction: column; }
  .lv-gridwrap { flex: 1; min-height: 0; padding: 2px 4px 2px 2px; }
  /* O monitor não passa de 42% da altura da janela; a coluna da direita
     acompanha a altura da esquerda e rola sozinha. */
  .lv-top { display: grid; grid-template-columns: min(58%, calc(42vh * 16 / 9)) minmax(0, 1fr); gap: 24px; }
  .lv-main { display: flex; flex-direction: column; gap: 10px; min-width: 0; }
  .lv-side { position: relative; min-width: 260px; }
  .lv-side-in { position: absolute; inset: 0; overflow-y: auto; display: flex; flex-direction: column; gap: 10px; padding-right: 4px; }

  .lv-head { display: flex; align-items: center; gap: 8px; min-height: 26px; }
  .lv-dot { width: 9px; height: 9px; border-radius: 50%; background: var(--live); }
  .lv-dot.off { background: var(--dim); }
  .lv-what { color: var(--live); font-size: 12px; font-weight: 800; letter-spacing: .06em; }
  .lv-what.off { color: var(--dim); }
  .lv-mode-tag { background: color-mix(in srgb, var(--live) 18%, transparent); color: var(--live); font-size: 11px; font-weight: 700; padding: 3px 8px; border-radius: 999px; }
  .lv-grow { flex: 1; }
  .lv-off { height: 26px; padding: 0 8px; font-size: 12px; gap: 4px; }
  .lv-title { margin: 0; font-size: 22px; line-height: 1.2; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .lv-also { margin-top: -6px; color: var(--mu); font-size: 13px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .lv-monitor { border-radius: 14px; overflow: hidden; box-shadow: 0 0 0 2px var(--live); }

  .lv-nav { display: grid; grid-template-columns: 1fr 1.8fr; gap: 10px; margin-top: 4px; }
  .lv-nav button { height: 64px; border-radius: 14px; font-size: 16px; }
  .lv-prev { color: var(--mu); }
  .lv-next { flex-direction: column; gap: 2px; }
  .lv-next-t { display: flex; align-items: center; gap: 4px; font-size: 18px; font-weight: 800; }
  .lv-next small { font-size: 11px; font-weight: 500; opacity: .75; }
  .lv-modes { display: grid; grid-template-columns: repeat(4, 1fr); gap: 8px; }
  .lv-mode { height: 40px; gap: 6px; }
  .lv-mode small { color: var(--dim); font-size: 10px; }
  .lv-mode.on { background: var(--live); color: #fff; }
  .lv-mode.on small { color: #fff; }

  .lv-next-l { color: var(--pr-l); }
  .lv-prevmon { width: 48%; border-radius: 10px; overflow: hidden; box-shadow: 0 0 0 2px var(--pr); flex-shrink: 0; }
  .lv-nexttxt { display: flex; flex-direction: column; gap: 2px; padding: 10px 12px; border-radius: 12px; background: var(--s1); flex-shrink: 0; }
  .lv-nexttxt span { font-size: 14px; font-weight: 500; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  .lv-nexttxt span.dim { color: var(--dim); }
  .lv-nexttxt small { color: var(--mu); font-size: 12px; }

  .lv-slides-head { display: flex; align-items: center; gap: 10px; margin-bottom: 12px; }
  .lv-slides-head strong { font-size: 16px; }
  .lv-bar { width: 4px; align-self: stretch; min-height: 18px; border-radius: 4px; flex-shrink: 0; }
  .lv-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(210px, 1fr)); gap: 10px; }
  .lv-card {
    display: flex; flex-direction: column; align-items: stretch; justify-content: flex-start; gap: 6px; height: auto;
    padding: 10px 12px 12px; text-align: left; white-space: normal; font-weight: 400;
    background: var(--s1); border: 2px solid transparent; border-radius: 12px; color: var(--tx);
  }
  .lv-card:hover { border-color: var(--s3); }
  .lv-card.on { border-color: var(--live); background: color-mix(in srgb, var(--live) 9%, var(--s1)); }
  .lv-card.prev { border-color: var(--pr); }
  .lv-card-h { display: flex; align-items: center; gap: 6px; font-size: 12px; color: var(--mu); }
  .lv-card-h b { flex: 1; font-weight: 700; }
  .lv-card.on .lv-card-h b { color: var(--live); }
  .lv-n { color: var(--dim); }
  .lv-badge { font-size: 9px; font-weight: 800; color: #fff; padding: 2px 7px; border-radius: 999px; background: var(--live); }
  .lv-badge.pv { background: var(--pr); }
  .lv-card-t { font-size: 13px; line-height: 1.4; white-space: pre-line;
    display: -webkit-box; -webkit-line-clamp: 4; line-clamp: 4; -webkit-box-orient: vertical; overflow: hidden; }
  .lv-thumb { display: block; border-radius: 8px; overflow: hidden; }
  .lv-hint { color: var(--dim); font-size: 12px; margin: 12px 0 0; }

  .lv-start { display: flex; flex-direction: column; gap: 12px; }
  .lv-search { display: flex; align-items: center; gap: 12px; height: 56px; padding: 0 16px; border-radius: 14px;
    background: var(--s1); border: 2px solid var(--pr); color: var(--mu); max-width: 760px; }
  .lv-search input { flex: 1; min-width: 0; height: 100%; border: 0; background: transparent; font-size: 16px; padding: 0; box-shadow: none; outline: none; }
  .lv-search kbd { background: var(--s3); color: var(--mu); border-radius: 6px; padding: 2px 7px; font: 600 11px inherit; }
  .lv-recent { display: grid; grid-template-columns: repeat(auto-fill, minmax(250px, 1fr)); gap: 10px; }
  .lv-ritem { display: flex; align-items: center; justify-content: flex-start; gap: 12px; height: auto; padding: 12px 14px;
    background: var(--s1); border-radius: 12px; text-align: left; white-space: normal; }
  .lv-ritem:hover { background: var(--s2); }
  .lv-ritem :global(svg) { color: var(--mu); flex-shrink: 0; }
  .lv-rtxt { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .lv-rtxt strong { font-size: 14px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .lv-rtxt small { color: var(--mu); font-size: 12px; font-weight: 500; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .lv-empty { margin: 4px 0 0; }

  /* Janela bem estreita: o lado direito vai para baixo do monitor (que
     continua do tamanho de antes, para os botões ficarem à vista). */
  @media (max-width: 860px) {
    .lv-top { grid-template-columns: minmax(0, min(100%, calc(42vh * 16 / 9))); }
    .lv-side { min-width: 0; }
    .lv-side-in { position: static; overflow: visible; }
  }
</style>
