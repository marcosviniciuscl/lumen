<script lang="ts">
  // Música, texto ou apresentação no ar (pranchas 16b e 16d): os slides em
  // cartões, como em Músicas. Clique projeta; Ctrl + clique só deixa na prévia.
  import { live } from "../../live.svelte";
  import type { ServiceItem } from "../../api";
  import { openMenu, type MenuEntry } from "../../context.svelte";
  import SlideView from "../SlideView.svelte";

  let { item, onedit }: { item: ServiceItem; onedit: (item: string) => void } = $props();

  const s = $derived(live.state!);
  const liveSlide = $derived(s.live?.item === item.id ? s.live.slide : -1);
  const nextSlide = $derived(s.preview?.item === item.id ? s.preview.slide : -1);
  const n = $derived(item.slides.length);

  function click(e: MouseEvent, i: number) {
    (e.currentTarget as HTMLElement).blur();
    live.send({ type: e.ctrlKey || e.metaKey ? "preview" : "go_live", item: item.id, slide: i });
  }

  const options = (i: number): MenuEntry[] => [
    { label: "Projetar", icon: "play", run: () => live.send({ type: "go_live", item: item.id, slide: i }) },
    { label: "Deixar na prévia", icon: "eye", run: () => live.send({ type: "preview", item: item.id, slide: i }) },
    item.kind === "song" && !!item.source && { label: "Editar letra", icon: "edit", run: () => onedit(item.id) },
  ];

  // O cartão no ar fica sempre à vista.
  let gridEl: HTMLElement | undefined = $state();
  $effect(() => {
    void liveSlide;
    requestAnimationFrame(() => gridEl?.querySelector(".ls-card.on")?.scrollIntoView({ block: "nearest", behavior: "smooth" }));
  });
</script>

<div class="ls scroll">
  <div class={["ls-grid", item.kind]} bind:this={gridEl}>
    {#each item.slides as slide, i}
      <button class={["ls-card", { on: i === liveSlide, nx: i === nextSlide }]} onclick={(e) => click(e, i)} oncontextmenu={(e) => openMenu(e, options(i))}>
        <span class="ls-thumb">
          {#if item.kind === "presentation" || live.perf.live_thumbnails}
            <SlideView {slide} wallpaper={s.wallpaper} effects={live.perf.text_effects} media={item.media ?? null} />
          {:else}
            <span class="ls-simple">{slide.text || "(slide vazio)"}</span>
          {/if}
          {#if i === liveSlide}<span class="ls-badge">Ao vivo</span>{:else if i === nextSlide}<span class="ls-badge nx">Próximo</span>{/if}
        </span>
        <span class="ls-meta">
          {#if item.kind === "song"}
            <span>{slide.label || `Slide ${i + 1}`}</span><span class="ls-n">{i + 1}</span>
          {:else if item.kind === "presentation"}
            <span>Página {i + 1}</span>
          {:else}
            <span>{i + 1} de {n}</span>
          {/if}
        </span>
      </button>
    {/each}
  </div>
</div>

<style>
  .ls { flex: 1; min-height: 0; padding: 2px; }
  .ls-grid { display: grid; gap: 16px; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); }
  .ls-grid.presentation { grid-template-columns: repeat(auto-fill, minmax(170px, 1fr)); gap: 12px; }
  .ls-grid.text { grid-template-columns: repeat(auto-fill, minmax(300px, 1fr)); }
  .ls-card {
    display: flex; flex-direction: column; align-items: stretch; gap: 0; height: auto; padding: 4px; text-align: left;
    background: var(--s2); border: 2px solid transparent; border-radius: 12px; font-weight: 400;
  }
  .ls-card:hover { border-color: var(--s3); }
  .ls-card.on { border-color: var(--live); }
  .ls-card.nx { border-color: var(--pr); }
  .ls-thumb { position: relative; display: block; border-radius: 8px; overflow: hidden; }
  .ls-simple {
    aspect-ratio: 16 / 9; display: grid; place-items: center; padding: 10px 14px; text-align: center;
    background: #15161c; color: var(--tx); font-size: 12px; font-weight: 600; line-height: 1.35; white-space: pre-line; overflow: hidden;
  }
  .ls-badge { position: absolute; top: 8px; left: 8px; padding: 3px 8px; border-radius: 999px; font-size: 9px; font-weight: 800;
    text-transform: uppercase; color: #fff; background: var(--live); }
  .ls-badge.nx { background: var(--pr); }
  .ls-meta { display: flex; justify-content: space-between; padding: 8px 8px 4px; font-size: 13px; font-weight: 500; color: var(--mu); }
  .ls-card.on .ls-meta { color: var(--live); }
  .ls-card.nx .ls-meta { color: var(--pr-l); }
  .ls-n { color: var(--dim); font-size: 11px; }
</style>
