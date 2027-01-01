<script lang="ts">
  // Mídia no celular: enviar do aparelho (vai copiado para o computador) e projetar o que já está lá.
  import { onMount } from "svelte";
  import { api, type LiveState, type MediaFilter, type MediaItem } from "../../api";
  import { live } from "../../live.svelte";
  import { fmtSize, fmtTime, mediaUrl } from "../../media";
  import { net } from "../../net";
  import { stopMedia } from "../../stop";
  import StopStrip from "./StopStrip.svelte";

  let { s }: { s: LiveState } = $props();

  // Foto só em JPEG e PNG: assim o iPhone converte as dele (HEIC) antes de mandar.
  const KINDS = [
    { id: "videos", label: "Vídeos", accept: "video/*" },
    { id: "images", label: "Imagens", accept: "image/jpeg,image/png" },
    { id: "audios", label: "Músicas", accept: "audio/*,.mp3,.m4a,.wav" },
  ] as const;
  let kind = $state.raw<(typeof KINDS)[number]>(KINDS[0]);
  let list = $state<MediaItem[]>([]);
  let loaded = $state(false);
  let picked = $state<number | null>(null);
  let input: HTMLInputElement | undefined = $state();

  async function load() {
    const f: MediaFilter = kind.id;
    try {
      const l = await api.listMedia(f, "");
      if (f === kind.id) [list, loaded] = [l, true];
    } catch {
      // Sem conexão: tenta de novo na próxima volta.
    }
  }
  onMount(() => {
    void load();
    // O que outros mandam e as miniaturas novas aparecem sozinhos.
    const t = setInterval(load, 8000);
    return () => clearInterval(t);
  });
  function choose(k: (typeof KINDS)[number]) {
    kind = k;
    picked = null;
    [list, loaded] = [[], false];
    void load();
  }

  let files = $state.raw<File[]>([]);
  let sending = $state<{ name: string; percent: number } | null>(null);
  let request: XMLHttpRequest | null = null;

  function send(file: File): Promise<MediaItem> {
    return new Promise((ok, fail) => {
      const x = new XMLHttpRequest();
      request = x;
      sending = { name: file.name, percent: 0 };
      x.open("POST", `/upload?token=${encodeURIComponent(net.token)}&name=${encodeURIComponent(file.name)}`);
      x.upload.onprogress = (e) => e.lengthComputable && (sending = { name: file.name, percent: Math.floor((e.loaded / e.total) * 100) });
      x.onload = () => {
        let r: { error?: string } = {};
        try {
          r = JSON.parse(x.responseText);
        } catch {
          // Resposta que não é do Lumen: cai no erro comum.
        }
        if (x.status === 200) ok(r as MediaItem);
        else fail(new Error(r.error ?? "O computador não aceitou o arquivo."));
      };
      x.onerror = () => fail(new Error("O envio parou: confira o Wi-Fi e deixe esta página aberta até terminar."));
      x.onabort = () => fail(new Error("Envio cancelado."));
      x.send(file);
    });
  }

  async function upload(project: boolean) {
    const all = files;
    files = [];
    try {
      for (const f of all) {
        const m = await send(f);
        // Por aqui vale a aprovação do computador, se ela estiver ligada (como no app).
        if (project && f === all[0]) await live.send({ type: "set_media_layer", media_id: m.id, sound: true });
      }
      if (!project) live.toast(all.length > 1 ? `${all.length} arquivos enviados.` : "Enviado. Está no computador.");
    } catch (e) {
      live.toast((e as Error).message, true);
    } finally {
      sending = null;
      request = null;
      void load();
    }
  }

  async function project() {
    const m = list.find((x) => x.id === picked);
    if (!m) return;
    picked = null;
    const same = () => s.service.items.find((i) => i.source === String(m.id) && ["video", "image", "audio"].includes(i.kind));
    await live.send({ type: "add_media", media_id: m.id, adhoc: true });
    for (let i = 0; i < 40 && !same(); i++) await new Promise((r) => setTimeout(r, 100));
    const it = same();
    if (it) await live.send({ type: "go_live", item: it.id, slide: 0 });
  }

  const onAir = (m: MediaItem) => m.file === s.live_media?.file || m.file === s.live_audio?.file;
  const pic = (m: MediaItem) => mediaUrl(m.thumb ?? (m.kind === "image" ? m.file : null));
</script>

<StopStrip stop={stopMedia(s)} />
<div class="chips">
  {#each KINDS as k}<button class={{ on: k.id === kind.id }} onclick={() => choose(k)}>{k.label}</button>{/each}
</div>
<input bind:this={input} type="file" multiple accept={kind.accept} hidden
  onchange={(e) => { files = [...(e.currentTarget.files ?? [])]; e.currentTarget.value = ""; }} />
{#if sending}
  <div class="up"><p><span>{sending.name}</span><b>{sending.percent}%</b></p><progress max="100" value={sending.percent}></progress>
    <div class="rr"><p class="sub">Deixe esta página aberta.</p><button onclick={() => request?.abort()}>Cancelar</button></div></div>
{:else if files.length}
  <div class="up">
    <p><span>{files.length > 1 ? `${files.length} arquivos` : files[0].name}</span><b>{fmtSize(files.reduce((n, f) => n + f.size, 0))}</b></p>
    <div class="rr"><button class="rb" onclick={() => upload(false)}>Só enviar</button><button class="rb pri" onclick={() => upload(true)}>Projetar</button></div>
    <button class="no" onclick={() => (files = [])}>Cancelar</button>
  </div>
{:else}
  <button class="rb pri" onclick={() => input?.click()}>+ Enviar do celular</button>
{/if}
<p class="sub">No computador</p>
<div class="grid2">
  {#each list as m (m.id)}
    <button class={["tile", { air: onAir(m), pick: m.id === picked }]} aria-pressed={m.id === picked} onclick={() => (picked = m.id === picked ? null : m.id)}>
      {#if pic(m)}<img src={pic(m)} alt="" loading="lazy" />{/if}
      {#if m.duration_ms}<small>{fmtTime(m.duration_ms)}</small>{/if}
      <span class="nm">{m.name}</span>
    </button>
  {/each}
</div>
{#if loaded && !list.length}<p class="sub">Nada por aqui ainda.</p>{/if}
{#if picked !== null}
  <div class="bar"><button class="rb pri" onclick={project}>Projetar</button></div>
{/if}

<style>
  img { width: 100%; height: 100%; object-fit: cover; display: block; }
  small { position: absolute; top: 6px; right: 6px; background: #000a; color: #fff; border-radius: 5px; padding: 2px 6px; font-size: 12px; }
  .up { border: 1px solid var(--bd); border-radius: 14px; background: var(--s1); padding: 12px; display: grid; gap: 10px; }
  .up p { margin: 0; display: flex; gap: 10px; flex: 1; align-self: center; }
  .up span { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  progress { width: 100%; height: 8px; appearance: none; border: 0; border-radius: 4px; overflow: hidden; background: var(--s3); }
  progress::-webkit-progress-bar { background: var(--s3); }
  progress::-webkit-progress-value { background: var(--pr); }
  .no { background: none; color: var(--mu); }
</style>
