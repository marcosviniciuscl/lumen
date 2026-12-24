<script lang="ts">
  // Atualização automática no cabeçalho: só aparece quando há versão nova
  // (achada pelo launcher, src/bin/lumen-launcher/update.rs). Nada é baixado
  // sem a pessoa apertar Baixar; a versão nova entra ao abrir o Lumen de novo
  // ou em "Reiniciar agora", e volta sozinha para a de agora se não abrir.
  import { onMount } from "svelte";
  import { api } from "../api";
  import { launcher, mb } from "../launcher.svelte";
  import { live } from "../live.svelte";
  import Icon from "./Icon.svelte";

  let open = $state(false);
  let el: HTMLElement | undefined = $state();
  const u = $derived(launcher.info.update);
  const current = $derived(launcher.info.install.installed);
  const visible = $derived(
    u.state === "available" || u.state === "downloading" || u.state === "ready" || (u.state === "failed" && u.size > 0),
  );
  const pct = $derived(u.size > 0 ? Math.min(100, Math.round((u.done / u.size) * 100)) : 0);
  const label = $derived(
    u.state === "downloading" ? `Baixando ${pct}%` : u.state === "ready" ? "Atualização pronta" : u.state === "failed" ? "Atualização" : "Atualizar",
  );

  onMount(() => {
    launcher.init();
    const outside = (e: PointerEvent) => {
      if (open && el && !el.contains(e.target as Node)) open = false;
    };
    const esc = (e: KeyboardEvent) => {
      if (e.key === "Escape") open = false;
    };
    window.addEventListener("pointerdown", outside, true);
    window.addEventListener("keydown", esc);
    return () => {
      window.removeEventListener("pointerdown", outside, true);
      window.removeEventListener("keydown", esc);
    };
  });

  const run = (f: () => Promise<void>) => f().catch((e) => live.showError(String(e)));
</script>

{#if visible}
  <div class="up" bind:this={el} data-tauri-drag-region="false">
    <button class={["up-btn", u.state]} aria-expanded={open} onclick={() => (open = !open)} title="Versão nova do Lumen">
      <Icon name={u.state === "failed" ? "alert" : "download"} size={15} />
      <span>{label}</span>
      {#if u.state === "downloading"}<i class="up-bar" style:width={`${pct}%`}></i>{/if}
    </button>
    {#if open}
      <div class="up-panel" role="dialog" aria-label="Atualização do Lumen">
        <div class="up-head">
          <div class="up-title">Lumen {u.version}</div>
          {#if current}<div class="up-cur">você está na {current}</div>{/if}
        </div>
        {#if u.notes}<div class="up-notes">{u.notes}</div>{/if}

        {#if u.state === "available"}
          <p class="up-text">{mb(u.size)} para baixar. O Lumen continua funcionando enquanto baixa.</p>
          <div class="up-actions">
            <button class="ghost" onclick={() => run(async () => { await api.launcherSkip(); open = false; })}>Pular esta versão</button>
            <span class="up-sp"></span>
            <button class="ghost" onclick={() => (open = false)}>Depois</button>
            <button class="primary" onclick={() => run(api.launcherDownload)}>Baixar</button>
          </div>
        {:else if u.state === "downloading"}
          <div class="up-track"><i style:width={`${pct}%`}></i></div>
          <p class="up-text">{mb(u.done)} de {mb(u.size)}. Pode continuar usando o Lumen.</p>
          <div class="up-actions"><span class="up-sp"></span><button class="ghost" onclick={() => (open = false)}>Esconder</button></div>
        {:else if u.state === "ready"}
          <p class="up-text">
            Baixada e conferida. O Lumen fecha e abre de novo já na versão nova (leva alguns segundos; os telões fecham
            nesse tempo). Se ela não abrir, ele volta sozinho para a {current || "de agora"}.
          </p>
          <div class="up-actions">
            <button class="ghost" onclick={() => (open = false)}>Na próxima vez que abrir</button>
            <span class="up-sp"></span>
            <button class="primary" onclick={() => run(api.launcherRestart)}>Reiniciar agora</button>
          </div>
        {:else}
          <p class="up-text up-err">{u.message || "Não deu para baixar."}</p>
          <div class="up-actions">
            <button class="ghost" onclick={() => (open = false)}>Depois</button>
            <span class="up-sp"></span>
            <button class="primary" onclick={() => run(api.launcherDownload)}>Tentar de novo</button>
          </div>
        {/if}
      </div>
    {/if}
  </div>
{/if}

<style>
  .up { position: relative; flex-shrink: 0; }
  .up-btn {
    position: relative; overflow: hidden; height: 38px; padding: 0 14px; gap: 7px;
    background: color-mix(in srgb, var(--pr) 18%, transparent); color: var(--tx);
    border: 1px solid color-mix(in srgb, var(--pr) 45%, transparent); font-weight: 600;
  }
  .up-btn:hover { background: color-mix(in srgb, var(--pr) 28%, transparent); }
  .up-btn.ready { background: var(--pr); border-color: var(--pr); color: #fff; }
  .up-btn.failed { background: transparent; border-color: var(--live); color: var(--live); }
  .up-bar { position: absolute; left: 0; bottom: 0; height: 3px; background: var(--pr); transition: width 0.3s; }
  .up-panel {
    position: absolute; top: calc(100% + 8px); right: 0; z-index: 60; width: 380px; padding: 18px;
    background: var(--s1); border: 1px solid var(--bd); border-radius: 14px; box-shadow: 0 18px 48px rgba(0, 0, 0, 0.45);
  }
  .up-head { display: flex; align-items: baseline; justify-content: space-between; gap: 10px; }
  .up-title { font-size: 17px; font-weight: 700; }
  .up-cur { font-size: 12px; color: var(--dim); }
  .up-notes {
    margin-top: 10px; max-height: 180px; overflow: auto; padding: 10px 12px; border-radius: 10px;
    background: var(--s2); color: var(--mu); font-size: 13px; line-height: 1.5; white-space: pre-wrap;
  }
  .up-text { margin: 12px 0 0; color: var(--mu); font-size: 13px; line-height: 1.5; }
  .up-err { color: var(--live); }
  .up-track { margin-top: 14px; height: 6px; border-radius: 6px; background: var(--s3); overflow: hidden; }
  .up-track i { display: block; height: 100%; background: linear-gradient(90deg, var(--pr), #ffc66b); transition: width 0.3s; }
  .up-actions { display: flex; align-items: center; gap: 8px; margin-top: 16px; }
  .up-actions button { height: 36px; padding: 0 14px; }
  .up-sp { flex: 1; }
</style>
