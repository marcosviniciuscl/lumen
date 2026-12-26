<script lang="ts">
  // Tela "Ao vivo" (pranchas 16a a 16d). Sempre iguais: o cabeçalho (tipo,
  // título, informações, "Abrir na…" e "Tirar do ar") e a faixa "Projetar de
  // novo" embaixo; o painel da direita (OutputsPanel) fica ao lado. O centro
  // muda conforme o que está por cima no telão (onair.ts): Bíblia em lista,
  // música/texto/apresentação em cartões, vídeo com linha do tempo, imagem,
  // contagem, quiz, sorteio, câmera, nada no ar ou tela preta. Telão que segue as
  // cenas com uma cena sem a projeção no ar (só a câmera…): mostra a cena.
  import { onMount } from "svelte";
  import { live } from "../live.svelte";
  import { api, onBibles, onMedia, type BibleVersion, type MediaItem } from "../api";
  import { CAMERA_COLOR, INTERACTIVE_COLOR, KIND_COLOR, KIND_LABEL } from "../kinds";
  import { countdownLeft } from "../interactive";
  import { fmtTime } from "../media";
  import { onAir, onAirKey, sceneCover, verseRef, type OnAir } from "../onair";
  import { screens } from "../screens.svelte";
  import { recent } from "../recent.svelte";
  import { sound } from "../sound.svelte";
  import { hhmm, ticker } from "../time.svelte";
  import LiveBible from "./live/LiveBible.svelte";
  import LiveSlides from "./live/LiveSlides.svelte";
  import LiveVideo from "./live/LiveVideo.svelte";
  import LiveImage from "./live/LiveImage.svelte";
  import LiveInteractive from "./live/LiveInteractive.svelte";
  import LiveCamera from "./live/LiveCamera.svelte";
  import { browsers } from "../browsers.svelte";
  import { shortUrl, sourceKind, SOURCE_TAG } from "../sources";
  import LiveIdle from "./live/LiveIdle.svelte";
  import LiveHidden from "./live/LiveHidden.svelte";
  import LiveScene from "./live/LiveScene.svelte";
  import LiveRecent from "./live/LiveRecent.svelte";

  type Go = "bible" | "songs" | "media" | "scenes" | "interactive";
  type MediaTab = "videos" | "images" | "presentations";
  let {
    onsearch,
    onopen,
  }: {
    /** Abre a busca geral (Ctrl+K), já com o texto digitado. */
    onsearch: (text: string) => void;
    /** Abre outra tela: o item em Músicas, a aba da Mídia. */
    onopen: (view: Go, opt?: { item?: string; tab?: MediaTab }) => void;
  } = $props();

  const s = $derived(live.state);

  // Relógio para notar o fim do vídeo (que some do telão e mostra o de baixo).
  const clock = ticker(500);
  const cover = $derived(s ? sceneCover(s, screens.list, screens.open) : null);
  const o = $derived<OnAir>(s ? onAir(s, clock.now, !!live.general?.video_end_hold, cover) : { kind: "none" });
  const top = $derived(o.kind === "hidden" ? o.under : o);
  const key = $derived(onAirKey(o));

  let library = $state<MediaItem[]>([]);
  let versions = $state<BibleVersion[]>([]);
  onMount(() => {
    const media = () => api.listMedia("all", "").then((l) => (library = l)).catch(() => {});
    const bibles = () => api.bibleVersions().then((v) => (versions = v)).catch(() => {});
    media();
    bibles();
    screens.init();
    onMedia(media);
    onBibles(bibles);
    sound.init();
  });

  const since = (k: string | null) => {
    const t = k ? recent.get(k)?.since : 0;
    return t ? `no ar desde ${hhmm(t)}` : "";
  };
  const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;
  const camName = (id: string) => s?.cameras.find((c) => c.id === id)?.name ?? "Câmera";

  // Nome curto do que está no ar ("João 3:16"), para "Voltar para…".
  function nameOf(x: OnAir): string {
    if (!s) return "";
    switch (x.kind) {
      case "text": return x.item.kind === "bible" && s.live ? verseRef(x.item, s.live.slide) : x.item.title;
      case "video": case "image": return x.item?.title ?? s.live_media?.name ?? "";
      case "camera": return camName(x.id);
      case "interactive": return x.what === "countdown" ? "a contagem" : x.what === "quiz" ? "o quiz" : "o sorteio";
      case "scene": return `a cena ${x.scene.name}`;
      default: return "";
    }
  }

  type Head = { title: string; tag?: string; color?: string; info: string[]; open?: { label: string; run: () => void }; off?: () => void };
  const head = $derived.by<Head>(() => {
    if (!s) return { title: "", info: [] };
    if (o.kind === "hidden") {
      const title = { black: "Tela preta", logo: "Logo", background: "Só o papel de parede", clear: "Texto escondido" }[o.mode];
      const keyName = { black: "Preto (F4)", logo: "Logo (F3)", background: "Fundo (F2)", clear: "Limpar (F1)" }[o.mode];
      return { title, info: [keyName, top.kind === "none" ? "nada guardado" : "o que estava no ar continua guardado"] };
    }
    switch (o.kind) {
      case "scene": {
        const under = nameOf(o.under);
        return { title: o.scene.name, tag: "Cena", color: CAMERA_COLOR,
          info: ["a cena no ar não mostra a projeção", under ? `${under} continua guardado` : ""].filter(Boolean),
          open: { label: "Abrir em Cenas", run: () => onopen("scenes") } };
      }
      case "text": {
        const it = o.item;
        const base = { title: it.title, tag: KIND_LABEL[it.kind], color: KIND_COLOR[it.kind], off: () => live.send({ type: "clear_text" }) };
        const n = it.slides.length;
        if (it.kind === "bible") {
          const ab = it.source?.split("|")[1] ?? "";
          const v = versions.find((x) => x.abbrev.toUpperCase() === ab.toUpperCase());
          return { ...base, info: [v ? `${v.name} (${ab})` : ab, plural(n, "versículo", "versículos"), since(it.id)].filter(Boolean),
            open: { label: "Abrir na Bíblia", run: () => onopen("bible") } };
        }
        if (it.kind === "song") {
          const tone = it.song ? it.song.play_key || it.song.key : "";
          // O subtítulo é "artista · 10 slides": fica só o artista.
          const artist = it.subtitle.replace(/(?:^|\s*·\s*)\d+ slides?$/, "");
          return { ...base, info: [artist, tone && `Tom ${tone}`, plural(n, "slide", "slides"), since(it.id)].filter(Boolean),
            open: { label: "Abrir em Músicas", run: () => onopen("songs", { item: it.id }) } };
        }
        if (it.kind === "presentation") {
          const at = s.live?.item === it.id ? s.live.slide + 1 : 1;
          return { ...base, info: [`Página ${at} de ${n}`, since(it.id)].filter(Boolean),
            open: { label: "Abrir em Apresentações", run: () => onopen("media", { tab: "presentations" }) } };
        }
        return { ...base, info: [plural(n, "slide", "slides"), since(it.id)].filter(Boolean),
          open: { label: "Abrir o texto", run: () => onopen("songs", { item: it.id }) } };
      }
      case "video": case "image": {
        const m = s.live_media!;
        const lib = library.find((x) => x.file === m.file);
        const video = o.kind === "video";
        const dev = live.general?.audio_device;
        const devName = dev ? (sound.devices.find((d) => d.name === dev)?.description || dev) : "";
        const info = [
          video ? "Vídeo" : "Imagem",
          video && m.duration_ms ? fmtTime(m.duration_ms) : "",
          lib?.width ? `${lib.width}×${lib.height}` : "",
          video ? (devName ? `som em ${devName}` : "som no aparelho padrão") : "",
          since(key),
        ];
        return {
          title: o.item?.title ?? lib?.name ?? m.name ?? (video ? "Vídeo" : "Imagem"),
          tag: KIND_LABEL[o.kind], color: KIND_COLOR[o.kind], info: info.filter(Boolean),
          open: { label: "Abrir na Mídia", run: () => onopen("media", { tab: video ? "videos" : "images" }) },
          off: () => live.send({ type: "clear_media" }),
        };
      }
      case "camera": {
        const k = sourceKind(o.id);
        const web = browsers.byCamera(o.id);
        const what = { phone: "Câmera do celular", pc: "Câmera do computador", screen: "Tela deste computador", window: "Janela deste computador",
          browser: `Navegador · ${shortUrl(web?.state?.url || web?.url || "")}` }[k];
        return {
          title: camName(o.id), tag: SOURCE_TAG[k], color: CAMERA_COLOR,
          info: [what, web?.state?.title && web.state.title !== web.name ? web.state.title : ""].filter(Boolean),
          open: { label: "Abrir em Cenas", run: () => onopen("scenes") },
          off: () => live.send({ type: "hide_camera" }),
        };
      }
      case "interactive": {
        const it = s.interactive;
        const base = { tag: "Interativo", color: INTERACTIVE_COLOR, open: { label: "Abrir em Interativos", run: () => onopen("interactive") },
          off: () => live.send({ type: "interactive_show", what: null }) };
        if (o.what === "countdown" && it.countdown) {
          const c = it.countdown;
          const ends = c.paused_left_ms != null ? "pausada" : countdownLeft(c, clock.now) > 0 ? `termina às ${hhmm(c.ends_ms)}` : "terminou";
          return { ...base, title: "Contagem regressiva", info: [c.title, ends].filter(Boolean) };
        }
        if (o.what === "quiz" && it.quiz) {
          const q = it.quiz;
          const nv = Object.keys(q.votes).length;
          return { ...base, title: q.def.title || "Quiz bíblico",
            info: [`Pergunta ${q.index + 1} de ${q.def.questions.length}`, plural(nv, "voto pelo celular", "votos pelo celular")] };
        }
        const r = it.raffle;
        return { ...base, title: "Sorteio", info: r ? [plural(r.pool.length, "ainda concorre", "ainda concorrem"), plural(r.picked.length, "sorteado", "sorteados")] : [] };
      }
      default:
        return { title: "Nada no ar", info: [s.live_audio ? "só a música tocando" : "só o papel de parede", "o que projetar agora?"] };
    }
  });
</script>

{#if s}
<div class="lv">
  <header class="lv-head">
    <div class="lv-titles">
      <div class="lv-tline">
        <h1>{head.title}</h1>
        {#if head.tag}<span class="lv-tag" style:--c={head.color}>{head.tag}</span>{/if}
      </div>
      {#if head.info.length}<div class="lv-info">{head.info.join("  ·  ")}</div>{/if}
    </div>
    {#if head.open}<button class="lv-btn" onclick={head.open.run}>{head.open.label}</button>{/if}
    {#if head.off}<button class="lv-btn lv-off" onclick={head.off}>Tirar do ar</button>{/if}
  </header>

  <div class="lv-body">
    {#if o.kind === "hidden"}
      <LiveHidden mode={o.mode} back={nameOf(o.under)} />
    {:else if o.kind === "text" && o.item.kind === "bible"}
      <LiveBible item={o.item} />
    {:else if o.kind === "text"}
      <LiveSlides item={o.item} />
    {:else if o.kind === "video"}
      <LiveVideo item={o.item} />
    {:else if o.kind === "image"}
      <LiveImage />
    {:else if o.kind === "interactive"}
      <LiveInteractive what={o.what} />
    {:else if o.kind === "camera"}
      <LiveCamera id={o.id} />
    {:else if o.kind === "scene"}
      <LiveScene cover={o} back={nameOf(o.under)} />
    {:else}
      <LiveIdle {onsearch} ongo={(v) => onopen(v)} />
    {/if}
  </div>

  <LiveRecent exclude={key} onsearch={() => onsearch("")} />
</div>
{/if}

<style>
  .lv { height: 100%; padding: 20px 24px 24px; display: flex; flex-direction: column; gap: 16px; min-height: 0; }
  .lv-head { display: flex; align-items: flex-start; gap: 10px; flex-shrink: 0; }
  .lv-titles { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 6px; }
  .lv-tline { display: flex; align-items: center; gap: 14px; min-width: 0; }
  .lv-tline h1 { margin: 0; font-size: 24px; font-weight: 700; line-height: 1.2; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .lv-tag { flex-shrink: 0; height: 24px; padding: 0 14px; border-radius: 12px; display: inline-grid; place-items: center;
    font-size: 12px; font-weight: 600; color: var(--c); background: color-mix(in srgb, var(--c) 16%, transparent); }
  .lv-info { color: var(--mu); font-size: 13px; white-space: pre; overflow: hidden; text-overflow: ellipsis; }
  .lv-btn { height: 36px; min-width: 124px; padding: 0 18px; border-radius: 10px; font-size: 13px; font-weight: 500; flex-shrink: 0; }
  .lv-off { color: var(--live); font-weight: 600; }
  .lv-body { flex: 1; min-height: 0; display: flex; flex-direction: column; }
</style>
