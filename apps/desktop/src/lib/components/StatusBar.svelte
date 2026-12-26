<script lang="ts">
  // Barra de status embaixo da janela do operador: telões, som, celulares, transmissão, link do
  // quiz, processador, bateria e hora. Ícone e pouco texto; a cor só aparece quando algo pede
  // atenção, e o balão (title) dá os detalhes. Os números vêm do `status_info` a cada 3 s, só
  // com a janela à vista. Não tem prancha no Penpot: segue as cores do design system (00).
  import { onMount } from "svelte";
  import { api, inTauri, type Playback, type StatusInfo } from "../api";
  import { live } from "../live.svelte";
  import { sound } from "../sound.svelte";
  import { quizLink } from "../quizlink.svelte";
  import { obs } from "../obs.svelte";
  import type { PageId } from "../settings";
  import Icon from "./Icon.svelte";

  let { onscreens, onsettings, onstream, oninteractive }: {
    onscreens: () => void;
    onsettings: (page: PageId) => void;
    onstream: () => void;
    oninteractive: () => void;
  } = $props();

  let info = $state<StatusInfo | null>(null);
  let now = $state(Date.now());

  onMount(() => {
    quizLink.load();
    sound.init();
    const load = () => {
      if (document.visibilityState === "visible") api.statusInfo().then((x) => (info = x)).catch(() => {});
    };
    load();
    const poll = setInterval(load, 3000);
    const tick = setInterval(() => (now = Date.now()), 1000);
    return () => {
      clearInterval(poll);
      clearInterval(tick);
    };
  });

  const st = $derived(live.state);

  // Telões: os deste computador abertos e as telas pela rede conectadas.
  const outs = $derived(info?.screens ?? []);
  const showing = $derived(outs.filter((s) => (s.network ? s.connected > 0 : s.open)).length);
  const waiting = $derived(outs.some((s) => s.waiting));
  const screensTitle = $derived(
    outs.length
      ? outs
          .map((s) => {
            const how = s.network
              ? s.connected ? "conectada pela rede" : "não conectada"
              : s.waiting ? "esperando o projetor" : s.open ? "aberto" : "fechado";
            return `${s.name || s.id}: ${how}`;
          })
          .join("\n") + "\n\nClique para abrir Telas e saídas"
      : "Nenhum telão configurado. Clique para abrir Telas e saídas",
  );

  // Som: o aparelho por onde sai e o mudo da mídia no ar.
  const video = $derived(st?.live_media?.kind === "video" ? st.live_media : null);
  const music = $derived(st?.live_audio ?? null);
  const muted = $derived(!!st && ((!!video && st.playback.muted) || (!!music && st.audio_playback.muted)));
  const device = $derived.by(() => {
    const d = live.general?.audio_device;
    if (!d) return "Padrão do sistema";
    return sound.devices.find((x) => x.name === d)?.description || d;
  });
  const level = (p: Playback) => (p.muted ? "mudo" : `volume ${p.volume}%`);
  const soundTitle = $derived.by(() => {
    const lines = [`O som sai por: ${device}`];
    if (st && video) lines.push(`Vídeo: ${level(st.playback)}`);
    if (st && music) lines.push(`Música: ${level(st.audio_playback)}`);
    lines.push("", video || music ? "Clique para ligar ou desligar o mudo" : "Clique para escolher o aparelho de som");
    return lines.join("\n");
  });
  function soundClick() {
    if (!st) return;
    if (video) live.send({ type: "media_mute", muted: !st.playback.muted, audio: false });
    else if (music) live.send({ type: "media_mute", muted: !st.audio_playback.muted, audio: true });
    else onsettings("media");
  }
  // Sem libmpv o vídeo do telão vai pela versão web e o som pela interface.
  const noMpv = $derived(inTauri && sound.checked && !sound.available);

  // Celulares (controle remoto) conectados.
  const phones = $derived(info?.phones ?? []);
  const phonesTitle = $derived(
    [
      ...(phones.length ? phones.map((p) => `${p.name || "Celular"} (${p.role})`) : ["Nenhum celular conectado"]),
      "",
      info?.base_url ? `Para conectar: ${info.base_url}` : "O controle pelo celular está desligado",
      "Clique para abrir o Controle remoto",
    ].join("\n"),
  );

  // Transmissão: a do Lumen (com o tempo) ou a do OBS.
  const streamSince = $derived(info?.stream_since_ms ?? null);
  function clock(ms: number) {
    const s = Math.max(0, Math.floor(ms / 1000));
    const h = Math.floor(s / 3600);
    const m = String(Math.floor((s % 3600) / 60)).padStart(h ? 2 : 1, "0");
    const ss = String(s % 60).padStart(2, "0");
    return h ? `${h}:${m}:${ss}` : `${m}:${ss}`;
  }

  // Link público do quiz.
  const tunnel = $derived(quizLink.tunnel.state);

  // Computador.
  const sys = $derived(info?.system ?? null);
  const cpu = $derived(sys ? Math.round(sys.cpu) : null);
  const cpuTitle = $derived(
    sys
      ? [
          `Processador: ${Math.round(sys.cpu)}% em uso`,
          `Memória usada pelo Lumen: ${sys.app_ram_mb} MB (computador: ${Math.round(sys.ram_used_pct)}%)`,
          ...(sys.cpu_temp_c != null ? [`Temperatura: ${Math.round(sys.cpu_temp_c)} °C`] : []),
          `Disco livre: ${sys.disk_free_gb.toFixed(0)} GB`,
        ].join("\n")
      : "",
  );
  const diskLow = $derived(!!sys && (sys.disk_free_gb < 5 || sys.disk_free_pct < 5));
  const bat = $derived(sys?.battery ?? null);
  const time = $derived(new Date(now).toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" }));
</script>

<footer class="sbar">
  <button class={["sb-it", { "sb-ok": showing > 0 && !waiting, "sb-warn": waiting }]} title={screensTitle} onclick={onscreens}>
    <Icon name="monitor" size={15} />
    {showing}{outs.length > 1 ? ` de ${outs.length}` : ""}
  </button>
  <button class={["sb-it", "sb-sound", { "sb-bad": muted }]} title={soundTitle} onclick={soundClick}>
    <Icon name={muted ? "volumeOff" : "volume"} size={15} />
    <span class="sb-txt">{muted ? "Mudo" : device}</span>
  </button>
  {#if noMpv}
    <span class="sb-it sb-warn" title="A biblioteca de vídeo (libmpv) não veio junto: o telão usa a versão web e o som sai pela interface.">
      <Icon name="alert" size={15} /> Sem libmpv
    </span>
  {/if}
  <button class="sb-it" title={phonesTitle} onclick={() => onsettings("remote")}>
    <Icon name="phone" size={15} />
    {phones.length}
  </button>
  {#if streamSince != null || obs.streaming}
    <button class="sb-it sb-bad" title={streamSince != null ? "Transmitindo pelo Lumen" : "O OBS está transmitindo"} onclick={onstream}>
      <Icon name="radio" size={15} />
      {streamSince != null ? clock(now - streamSince) : "OBS"}
    </button>
  {/if}
  {#if tunnel === "on" || tunnel === "starting"}
    <button class={["sb-it", { "sb-ok": tunnel === "on" }]} title={tunnel === "on" ? `Link público do quiz ligado: ${quizLink.tunnel.url ?? ""}` : "Criando o link público do quiz…"} onclick={oninteractive}>
      <Icon name="globe" size={15} />
      {tunnel === "on" ? "Link" : "Link…"}
    </button>
  {/if}

  <span class="sb-grow"></span>

  {#if diskLow && sys}
    <span class="sb-it sb-warn" title="Pouco espaço no disco onde ficam os dados do Lumen.">
      <Icon name="alert" size={15} /> Disco: {sys.disk_free_gb.toFixed(1)} GB
    </span>
  {/if}
  {#if cpu != null}
    <span class={["sb-it", { "sb-warn": cpu > 70 && cpu <= 90, "sb-bad": cpu > 90 }]} title={cpuTitle}>
      <Icon name="cpu" size={15} />
      {cpu}%
    </span>
  {/if}
  {#if bat}
    <span class={["sb-it", { "sb-warn": !bat.plugged && bat.pct > 20, "sb-bad": !bat.plugged && bat.pct <= 20 }]}
      title={bat.plugged ? `Bateria: ${bat.pct}%, na tomada` : `Bateria: ${bat.pct}%, fora da tomada`}>
      <svg class="sb-bat" viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
        <rect x="2" y="7" width="17" height="10" rx="2" />
        <path d="M22 11v2" />
        <rect x="4.5" y="9.5" width={(12 * bat.pct) / 100} height="5" rx="0.5" fill="currentColor" stroke="none" />
      </svg>
      {#if bat.plugged}<Icon name="zap" size={12} />{/if}
      {bat.pct}%
    </span>
  {/if}
  <span class="sb-it" title="Hora deste computador">
    <Icon name="clock" size={15} />
    {time}
  </span>
</footer>

<style>
  .sbar {
    grid-area: status;
    display: flex;
    align-items: center;
    gap: 2px;
    height: 28px;
    padding: 0 8px;
    background: var(--s1);
    border-top: 1px solid var(--bd);
    color: var(--mu);
    font-size: 12px;
    min-width: 0;
    overflow: hidden;
  }
  .sb-it {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 22px;
    padding: 0 8px;
    border-radius: 6px;
    background: transparent;
    color: inherit;
    font-size: 12px;
    font-weight: 500;
    white-space: nowrap;
    flex-shrink: 0;
  }
  button.sb-it:hover { background: var(--s3); color: var(--tx); }
  .sb-sound { flex-shrink: 1; min-width: 0; }
  .sb-txt { overflow: hidden; text-overflow: ellipsis; max-width: 220px; }
  .sb-grow { flex: 1; }
  .sb-ok { color: var(--ok, #2bd68a); }
  .sb-warn { color: var(--warn); }
  .sb-bad { color: var(--live); }
  .sb-bat { flex-shrink: 0; }
</style>
