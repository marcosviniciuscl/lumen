<script lang="ts">
  // Retorno técnico (tela 06): ao vivo, próximo, fila do culto, sistema,
  // tempos, estatísticas e recado para o pregador. Quadro de 1920×1080.
  import { live } from "../live.svelte";
  import { api, inTauri, timerElapsed, type SystemStats } from "../api";
  import { screens } from "../screens.svelte";
  import { clockDur, hhmm, ticker } from "../time.svelte";
  import Fit from "./Fit.svelte";
  import SlideView from "./SlideView.svelte";

  // `mini`: miniatura na tela "Telas e saídas" (sem consultar o sistema).
  let { mini = false }: { mini?: boolean } = $props();

  const clock = ticker(1000);
  const s = $derived(live.state);
  const item = $derived(live.item(s?.live?.item));
  const mediaItem = $derived(live.item(s?.live_media_item));

  let sys = $state<SystemStats | null>(null);
  $effect(() => {
    if (mini) return;
    const load = () => api.systemStats().then((x) => (sys = x)).catch(() => {});
    load();
    const t = setInterval(load, 2000);
    return () => clearInterval(t);
  });
  $effect(() => screens.init());

  const started = $derived(s?.stage.service_started_ms ?? null);
  const total = $derived(started ? clock.now - started : 0);
  const preach = $derived(s ? timerElapsed(s.stage.preach, clock.now) : 0);
  const worship = $derived(
    s ? s.stage.stats.worship_ms + (s.stage.stats.worship_since ? clock.now - s.stage.stats.worship_since : 0) : 0,
  );
  const date = new Date().toLocaleDateString("pt-BR", { day: "2-digit", month: "2-digit" });

  const liveLabel = $derived.by(() => {
    if (s?.live && item) return `${item.title} · ${s.live_slide?.label ?? ""} · ${s.live.slide + 1}/${item.slides.length}`;
    if (s?.live_camera) return `Câmera · ${s.cameras.find((c) => c.id === s.live_camera)?.name ?? "celular"}`;
    if (s?.live_media) return mediaItem?.title ?? (s.live_media.kind === "video" ? "Vídeo" : "Imagem");
    return "Papel de parede";
  });

  const kindColor: Record<string, string> = {
    song: "#9b8cff", bible: "#ffb547", text: "#8a91a8", image: "#2bd68a", video: "#ff5a6a", audio: "#4fc3f7",
  };
  const liveIdx = $derived(s?.service.items.findIndex((i) => i.id === s.live?.item || i.id === s.live_media_item) ?? -1);

  const quick = ["5 min para encerrar", "Repetir o coro", "Microfone com chiado", "Estender a oração", "Chamar ofertório"];
  let text = $state("");
  function send(t: string) {
    if (!t.trim()) return;
    live.send({ type: "stage_message", text: t });
    text = "";
  }

  const gauge = (v: number, max = 100) => `${Math.max(2, Math.min(100, (v / max) * 100))}%`;
</script>

<Fit>
  <div class="tv">
    <header>
      <div>
        <div class="cap">RETORNO TÉCNICO</div>
        <div class="title">{s?.service.name ?? "Culto"} · {date}</div>
      </div>
      <span class="grow"></span>
      <div class="clockbox">
        <div class="clock">{hhmm(clock.now)}</div>
        <div class="sub">{started ? `no ar há ${clockDur(total)}` : "culto não começou"}</div>
      </div>
    </header>

    <section class="card live">
      <div class="ch"><span class="red">AO VIVO</span><span class="dim">{liveLabel}</span></div>
      <div class="mon">
        {#if s}
          <SlideView interactive={s.interactive} stack={s.stack} slide={s.live_slide} wallpaper={s.wallpaper} mode={s.mode} alert={s.alert}
            effects={live.perf.text_effects} media={s.live_media} camera={s.live_camera} playback={s.playback}
            motion={!mini && live.perf.live_thumbnails} videoBackground={live.perf.video_backgrounds} />
        {/if}
      </div>
    </section>

    <section class="card next">
      <div class="ch"><span class="purple">PRÓXIMO</span></div>
      <div class="mon">
        {#if s}<SlideView slide={s.preview_slide} wallpaper={s.wallpaper} effects={live.perf.text_effects} media={s.preview_media} />{/if}
      </div>
    </section>

    <section class="card queue">
      <div class="cap">FILA DO CULTO</div>
      <div class="items">
        {#each s?.service.items ?? [] as it, i (it.id)}
          <div class={["qi", { now: i === liveIdx, done: liveIdx >= 0 && i < liveIdx }]}>
            <span class="bar" style:background={kindColor[it.kind]}></span>
            <span class="qt">{it.title}</span>
            {#if i === liveIdx}<span class="red small">agora</span>{/if}
          </div>
        {:else}
          <div class="dim">Ordem do culto vazia</div>
        {/each}
      </div>
    </section>

    <section class="card sys">
      <div class="cap">SISTEMA</div>
      <div class="gauges">
        <div class="g"><span>CPU</span><b class={{ hot: (sys?.cpu ?? 0) > 80 }}>{sys ? `${Math.round(sys.cpu)}%` : "—"}</b>
          <i><em style:width={gauge(sys?.cpu ?? 0)}></em></i></div>
        <div class="g"><span>RAM do Lumen</span><b>{sys ? `${sys.app_ram_mb} MB` : "—"}</b>
          <i><em style:width={gauge(sys?.ram_used_pct ?? 0)}></em></i></div>
        <div class="g"><span>Disco livre</span><b class={{ hot: !!sys && sys.disk_free_gb < 5 }}>{sys ? `${Math.round(sys.disk_free_gb)} GB` : "—"}</b>
          <i><em style:width={gauge(sys?.disk_free_pct ?? 0)}></em></i></div>
        <div class="g"><span>Temp. CPU</span>
          <b class={{ warm: (sys?.cpu_temp_c ?? 0) > 70, hot: (sys?.cpu_temp_c ?? 0) > 85 }}>{sys?.cpu_temp_c != null ? `${Math.round(sys.cpu_temp_c)}°C` : "—"}</b>
          <i><em class="warmbar" style:width={gauge(sys?.cpu_temp_c ?? 0, 100)}></em></i></div>
      </div>
      <div class="cap mt">TELAS</div>
      <div class="outs">
        {#each screens.list as o (o.id)}
          <div class="out"><span class={["dot", { on: screens.open.includes(o.id) }]}></span>{o.name}
            <span class="grow"></span><span class="dim small">{o.monitor ?? "janela"}</span></div>
        {/each}
      </div>
    </section>

    <section class="card t1">
      <div class="cap">PREGAÇÃO</div>
      <div class="big orange">{clockDur(preach)}</div>
      <div class="dim">{s?.stage.preach.goal_ms ? `meta ${clockDur(s.stage.preach.goal_ms)}` : "sem meta"}{s?.stage.preach.running ? "" : " · parado"}</div>
    </section>
    <section class="card t2">
      <div class="cap">LOUVOR</div>
      <div class="big purple">{clockDur(worship)}</div>
      <div class="dim">{s?.stage.stats.songs ?? 0} músicas</div>
    </section>
    <section class="card t3">
      <div class="cap">CULTO TOTAL</div>
      <div class="big">{clockDur(total)}</div>
      <div class="dim">{started ? `início ${hhmm(started)}` : "começa no 1º slide"}</div>
    </section>
    <section class="card stats">
      <div class="cap">ESTATÍSTICAS DO CULTO</div>
      <div class="nums">
        <div><b>{s?.stage.stats.slides ?? 0}</b><span>slides exibidos</span></div>
        <div><b>{s?.stage.stats.songs ?? 0}</b><span>músicas</span></div>
        <div><b>{s?.stage.stats.verses ?? 0}</b><span>versículos</span></div>
        <div><b>{s?.stage.stats.videos ?? 0}</b><span>vídeos</span></div>
        <div><b>{s?.stage.stats.alerts ?? 0}</b><span>avisos</span></div>
      </div>
    </section>

    <section class="card msg">
      <div class="cap">MENSAGEM PARA O PREGADOR / LOUVOR
        {#if s?.stage.message}<span class="cur">na tela: “{s.stage.message.text}”
          <button class="clr" onclick={() => live.send({ type: "clear_stage_message" })}>Apagar</button></span>{/if}
      </div>
      <div class="qk">
        {#each quick as q}<button onclick={() => send(q)}>{q}</button>{/each}
      </div>
      <div class="row">
        <input bind:value={text} placeholder="Digite uma mensagem…" onkeydown={(e) => e.key === "Enter" && send(text)} />
        <button class="primary" onclick={() => send(text)}>Enviar ao pregador</button>
      </div>
    </section>
    {#if !inTauri && !mini}<div class="demo">Modo demonstração: números do sistema simulados.</div>{/if}
  </div>
</Fit>

<style>
  .tv { position: absolute; inset: 0; background: #0b0c10; color: #fff; font-family: inherit; }
  header { position: absolute; left: 40px; right: 40px; top: 28px; height: 80px; display: flex; align-items: flex-start; }
  .grow { flex: 1; }
  .cap { color: #6b7083; font-size: 15px; font-weight: 800; letter-spacing: 0.14em; }
  .title { font-size: 28px; font-weight: 700; margin-top: 6px; }
  .clockbox { text-align: left; }
  .clock { font-size: 60px; font-weight: 800; line-height: 1; font-variant-numeric: tabular-nums; }
  .sub { color: #8a91a8; font-size: 15px; margin-top: 6px; }
  .card { position: absolute; background: #14151b; border-radius: 22px; padding: 20px; box-sizing: border-box; }
  .ch { display: flex; gap: 30px; align-items: center; font-size: 15px; margin-bottom: 14px; }
  .red { color: #ff5a6a; font-weight: 800; letter-spacing: 0.12em; }
  .purple { color: #9b8cff; font-weight: 800; letter-spacing: 0.12em; }
  .orange { color: #ffb547; }
  .dim { color: #8a91a8; font-size: 15px; }
  .small { font-size: 14px; }
  .live { left: 40px; top: 120px; width: 900px; height: 560px; }
  .live .mon { width: 860px; border-radius: 14px; overflow: hidden; }
  .next { left: 960px; top: 120px; width: 440px; height: 250px; }
  .next .mon { width: 320px; margin: 0 auto; border-radius: 10px; overflow: hidden; }
  .queue { left: 960px; top: 390px; width: 440px; height: 290px; }
  .items { margin-top: 14px; display: flex; flex-direction: column; gap: 8px; overflow: hidden; max-height: 230px; }
  .qi { display: flex; align-items: center; gap: 14px; font-size: 18px; color: #b9bdcc; }
  .qi.now { color: #fff; font-weight: 700; }
  .qi.done { opacity: 0.45; }
  .qi .bar { width: 4px; height: 24px; border-radius: 2px; flex: none; }
  .qt { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sys { left: 1420px; top: 120px; width: 460px; height: 560px; }
  .gauges { margin-top: 14px; display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  .g { background: #1c1d25; border-radius: 12px; padding: 14px; display: flex; flex-direction: column; gap: 6px; }
  .g span { color: #8a91a8; font-size: 13px; }
  .g b { color: #2bd68a; font-size: 30px; }
  .g b.warm { color: #ffb547; }
  .g b.hot { color: #ff5a6a; }
  .g i { height: 4px; background: #2a2c36; border-radius: 2px; overflow: hidden; }
  .g em { display: block; height: 100%; background: #2bd68a; }
  .g em.warmbar { background: #ffb547; }
  .mt { margin-top: 22px; }
  .outs { margin-top: 12px; display: flex; flex-direction: column; gap: 10px; font-size: 16px; max-height: 120px; overflow: hidden; }
  .out { display: flex; align-items: center; gap: 10px; }
  .dot { width: 10px; height: 10px; border-radius: 50%; background: #4a4d5a; }
  .dot.on { background: #2bd68a; }
  .t1, .t2, .t3 { top: 700px; width: 284px; height: 150px; }
  .t1 { left: 40px; }
  .t2 { left: 340px; }
  .t3 { left: 640px; }
  .big { font-size: 56px; font-weight: 800; margin: 10px 0 8px; font-variant-numeric: tabular-nums; }
  .big.purple { letter-spacing: 0; }
  .stats { left: 960px; top: 700px; width: 920px; height: 150px; }
  .nums { display: flex; margin-top: 14px; }
  .nums div { flex: 1; display: flex; flex-direction: column; }
  .nums b { font-size: 48px; }
  .nums span { color: #8a91a8; font-size: 15px; }
  .msg { left: 40px; top: 870px; width: 1840px; height: 170px; }
  .cur { margin-left: 24px; color: #ffb547; letter-spacing: 0; font-weight: 600; }
  .clr { margin-left: 10px; height: 26px; padding: 0 10px; font-size: 13px; }
  .qk { display: flex; gap: 12px; margin-top: 14px; }
  .qk button { width: 218px; height: 46px; font-size: 16px; font-weight: 600; background: #1c1d25; border: 0; color: #fff; border-radius: 10px; }
  .row { display: flex; gap: 16px; margin-top: 12px; }
  .row input { flex: 1; height: 44px; font-size: 16px; background: #0b0c10; border: 0; border-radius: 10px; padding: 0 16px; color: #fff; }
  .row .primary { width: 224px; height: 44px; font-size: 16px; }
  .demo { position: absolute; right: 40px; bottom: 6px; color: #5d6273; font-size: 12px; }
</style>
