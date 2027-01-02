<script lang="ts">
  // Backup e sincronização: cópia do banco (músicas, cultos, configurações)
  // e, se quiser, da mídia. Numa pasta do Google Drive, OneDrive ou Dropbox
  // a cópia vai junto para a nuvem.
  import { confirmed } from "../../confirm";
  import { onMount } from "svelte";
  import { api, inTauri, type BackupInfo } from "../../api";
  import { live } from "../../live.svelte";
  import { DEFAULT_BACKUP } from "../../settings";
  import Icon from "../Icon.svelte";
  import Card from "./Card.svelte";
  import PageHead from "./PageHead.svelte";
  import Row from "./Row.svelte";
  import Select from "../Select.svelte";

  const g = $derived(live.general!);
  const b = $derived(g.backup);
  let info = $state<BackupInfo | null>(null);
  let busy = $state(false);
  let done = $state<string | null>(null);
  const load = () => api.backupInfo().then((i) => (info = i)).catch(() => {});
  onMount(load);

  async function pickFolder(): Promise<string | null> {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const r = await open({ directory: true, title: "Escolha a pasta das cópias" });
    return typeof r === "string" ? r : null;
  }

  async function chooseDir() {
    const d = await pickFolder().catch(() => null);
    if (d) {
      g.backup = { ...b, dir: d };
      setTimeout(load, 600);
    }
  }

  async function backupNow(ask: boolean) {
    busy = true;
    done = null;
    try {
      const dir = ask ? await pickFolder() : null;
      if (ask && !dir) return;
      const path = await api.backupNow(dir, b.include_media);
      done = `Cópia salva em ${path}`;
      await load();
    } catch (e) {
      live.showError(String(e));
    } finally {
      busy = false;
    }
  }

  async function restore() {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const path = await open({ title: "Escolha a cópia do Lumen", filters: [{ name: "Cópia do Lumen", extensions: ["db"] }] });
    if (typeof path !== "string") return;
    if (!(await confirmed("Voltar tudo para esta cópia? Músicas, cultos e configurações de agora serão trocados pelos da cópia. " +
      "O Lumen reinicia sozinho. (O banco de agora fica guardado como lumen.db.antes.)"))) return;
    try {
      await api.restoreBackup(path);
    } catch (e) {
      live.showError(String(e));
    }
  }

  const when = (ms: number) => (ms ? new Date(ms).toLocaleString("pt-BR", { dateStyle: "short", timeStyle: "short" }) : "nunca");
  const size = (n: number) => (n > 1e6 ? `${(n / 1e6).toFixed(1).replace(".", ",")} MB` : `${Math.max(1, Math.round(n / 1e3))} KB`);
</script>

<PageHead title="Backup e sincronização"
  sub="Uma cópia de músicas, cultos e configurações. Numa pasta do Google Drive, OneDrive ou Dropbox, ela também vai para a nuvem." />

{#if !inTauri}
  <p class="muted">Disponível no programa instalado.</p>
{:else}
<div class="grid">
  <Card title="Cópia automática" onrestore={() => (g.backup = { ...DEFAULT_BACKUP })}>
    <Row label="Cópia automática" hint="Uma cópia por dia, ao abrir o Lumen." changed={b.auto}>
      <input type="checkbox" class="switch" checked={b.auto} onchange={(e) => (g.backup = { ...b, auto: e.currentTarget.checked })} />
    </Row>
    <Row label="Pasta das cópias" hint={info?.dir ?? "…"} changed={!!b.dir}>
      {#if b.dir}<button class="ghost" onclick={() => { g.backup = { ...b, dir: null }; setTimeout(load, 600); }}>Usar a padrão</button>{/if}
      <button onclick={chooseDir}><Icon name="folder" size={15} /> Escolher</button>
    </Row>
    <Row label="Guardar as últimas" hint="As mais antigas são apagadas." changed={b.keep !== DEFAULT_BACKUP.keep}>
      <Select value={b.keep} onchange={(v) => (g.backup = { ...b, keep: v })} options={[3, 5, 10, 30, 90].map((n) => ({ value: n, label: `${n} cópias` }))} />
    </Row>
    <Row label="Levar também fotos, vídeos e músicas" hint="Copiados para a pasta “media” ao lado. Só os novos são copiados de novo."
      changed={b.include_media}>
      <input type="checkbox" class="switch" checked={b.include_media} onchange={(e) => (g.backup = { ...b, include_media: e.currentTarget.checked })} />
    </Row>
    <p class="muted small">Última cópia: <b>{when(info?.last_ms ?? 0)}</b></p>
  </Card>

  <div class="col">
    <Card title="Fazer cópia agora">
      <div id="cfg-fazer-copia-agora" class="btns">
        <button class="primary" disabled={busy} onclick={() => backupNow(false)}>{busy ? "Copiando…" : "Copiar para a pasta das cópias"}</button>
        <button disabled={busy} onclick={() => backupNow(true)}>Escolher outra pasta…</button>
      </div>
      {#if done}<p class="ok small">{done}</p>{/if}
      {#if info?.files.length}
        <span class="label files-t">Cópias na pasta</span>
        <ul class="files">
          {#each info.files.slice(0, 8) as [name, bytes]}<li><span>{name}</span><small>{size(bytes)}</small></li>{/each}
        </ul>
      {/if}
    </Card>

    <Card title="Restaurar uma cópia">
      <p id="cfg-restaurar-uma-copia" class="muted small">Volta músicas, cultos e configurações para como estavam na cópia. A mídia da pasta “media” ao
        lado volta junto. O Lumen reinicia sozinho.</p>
      <div class="btns"><button onclick={restore}><Icon name="restart" size={15} /> Restaurar de uma cópia…</button></div>
    </Card>
  </div>
</div>
{/if}

<style>
  .grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(440px, 1fr)); gap: 22px; align-items: start; }
  .col { display: flex; flex-direction: column; gap: 22px; }
  .btns { display: flex; gap: 10px; flex-wrap: wrap; padding-top: 6px; }
  .small { font-size: 12px; line-height: 1.5; margin: 10px 0 2px; }
  .ok { color: var(--ok); overflow-wrap: anywhere; }
  .files-t { display: block; margin: 18px 0 8px; }
  .files { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 4px; font-size: 13px; }
  .files li { display: flex; justify-content: space-between; gap: 12px; padding: 6px 10px; border-radius: 8px; background: var(--bg); }
  .files small { color: var(--mu); }
</style>
