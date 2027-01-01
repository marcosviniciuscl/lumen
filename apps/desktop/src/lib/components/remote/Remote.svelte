<script lang="ts">
  // Controle pelo navegador do celular, para iPhone (pedido do usuário; sem prancha no Penpot, segue o
  // desenho aprovado): http://<computador>:7070/controle. Mesmo código e mesmas funções do app Android.
  import { onMount } from "svelte";
  import { inNet } from "../../api";
  import { live } from "../../live.svelte";
  import { net, type Auth } from "../../net";
  import { roleLabel } from "../../settings";
  import RemoteLive from "./RemoteLive.svelte";
  import RemoteBible from "./RemoteBible.svelte";
  import RemoteMedia from "./RemoteMedia.svelte";
  import RemoteScenes from "./RemoteScenes.svelte";
  import RemotePair from "./RemotePair.svelte";

  type Tab = "live" | "bible" | "media" | "scenes";
  const KEY = "lumen-remote-tab";

  // Na demonstração (npm run dev) não há com quem falar: entra como administrador.
  let online = $state(!inNet);
  let auth = $state<Auth | null>(inNet ? null : { allowed: true, role: "admin" });
  let tab = $state<Tab>((localStorage.getItem(KEY) as Tab | null) ?? "live");

  onMount(() => {
    if (!inNet) return;
    net.on("status", (v) => (online = v));
    net.on("auth", (a) => (auth = a));
    net.on("error", (m) => live.toast(m, true));
    net.on("notice", (t) => live.toast(t));
    const back = () => document.visibilityState === "visible" && net.wake();
    document.addEventListener("visibilitychange", back);
    return () => document.removeEventListener("visibilitychange", back);
  });

  const s = $derived(live.state);
  const full = $derived(auth?.role === "admin" || auth?.role === "operator");
  const musician = $derived(auth?.role === "musician");
  const tabs = $derived<{ id: Tab; label: string }[]>([
    { id: "live", label: "Ao vivo" },
    { id: "bible", label: "Bíblia" },
    { id: "media", label: "Mídia" },
    ...(s?.scene_set.on ? [{ id: "scenes" as Tab, label: "Cenas" }] : []),
  ]);
  const shown = $derived(tabs.some((t) => t.id === tab) ? tab : "live");
  const title = $derived(full ? tabs.find((t) => t.id === shown)!.label : "Ao vivo");

  function go(t: Tab) {
    tab = t;
    localStorage.setItem(KEY, t);
  }
</script>

<div class="rm">
  {#if !s || !auth}
    <div class="rm-wait"><img src="/logo.svg" alt="" width="72" height="72" /><p>Procurando o Lumen…</p>
      <small>O celular precisa estar no mesmo Wi-Fi do computador.</small></div>
  {:else if !auth.allowed}
    <RemotePair {online} />
  {:else}
    <header class="rm-top">
      <h1>{title}</h1>
      <span class={["rm-link", { off: !online }]}><i></i>{online ? "Ligado ao Lumen" : "Reconectando…"}</span>
    </header>
    <main class="rm-main">
      {#if full}
        {#if shown === "live"}<RemoteLive {s} />
        {:else if shown === "bible"}<RemoteBible {s} />
        {:else if shown === "media"}<RemoteMedia {s} />
        {:else}<RemoteScenes {s} />{/if}
      {:else}
        <RemoteLive {s} buttons={musician ? "slides" : "none"} />
        <p class="rm-hint">Este celular está como {roleLabel(auth.role)}. O operador muda no computador, em Configurações › Controle remoto.</p>
      {/if}
    </main>
    {#if full}
      <nav class="rm-nav">
        {#each tabs as t (t.id)}<button class={{ on: t.id === shown }} aria-current={t.id === shown ? "page" : undefined} onclick={() => go(t.id)}>{t.label}</button>{/each}
      </nav>
    {/if}
  {/if}
  {#if live.error || live.info}<div class={["rm-toast", { bad: live.error }]} role="status">{live.error ?? live.info}</div>{/if}
</div>

<style>
  .rm { position: fixed; inset: 0; display: flex; flex-direction: column; background: var(--bg); font-size: 16px;
    padding: env(safe-area-inset-top) env(safe-area-inset-right) 0 env(safe-area-inset-left); touch-action: manipulation; }
  .rm-top { display: flex; align-items: center; justify-content: space-between; padding: 12px 16px; }
  h1 { margin: 0; font-size: 20px; }
  .rm-link { display: flex; align-items: center; gap: 7px; color: var(--mu); font-size: 14px; }
  .rm-link i { width: 10px; height: 10px; border-radius: 50%; background: var(--ok); }
  .rm-link.off i { background: var(--warn); }
  .rm-main { flex: 1; min-height: 0; overflow-y: auto; -webkit-overflow-scrolling: touch; padding: 0 16px;
    display: flex; flex-direction: column; gap: 12px; width: 100%; max-width: 640px; margin: 0 auto; }
  .rm-main > :global(*) { flex-shrink: 0; }
  .rm-main > :global(:last-child:not(.bar)) { margin-bottom: 20px; }
  /* Botões sempre à mão, com a lista rolando por trás. */
  .rm-main > :global(.bar) { position: sticky; bottom: 0; z-index: 2; margin: auto -16px 0; padding: 10px 16px 12px; background: var(--bg); border-top: 1px solid var(--bd); }
  .rm-nav { display: flex; border-top: 1px solid var(--bd); background: var(--s1); padding-bottom: env(safe-area-inset-bottom); }
  .rm-nav button { flex: 1; height: 54px; border-radius: 0; background: none; color: var(--mu); font-size: 14px; padding: 0; }
  .rm-nav .on { color: var(--pr-l); }
  .rm-wait { margin: auto; text-align: center; padding: 24px; }
  .rm-wait p { font-size: 18px; margin: 16px 0 6px; }
  .rm-wait small { color: var(--mu); font-size: 14px; }
  .rm-hint { color: var(--mu); font-size: 14px; margin: 0; }
  .rm-toast { position: absolute; left: 16px; right: 16px; bottom: calc(70px + env(safe-area-inset-bottom)); margin: 0 auto; max-width: 600px;
    background: var(--s3); border: 1px solid var(--bd); border-radius: 12px; padding: 12px 16px; font-size: 15px; box-shadow: 0 8px 30px #0008; }
  .rm-toast.bad { border-color: var(--live); }
  /* Peças que as quatro telas usam. */
  .rm-main :global(.rb) { height: 46px; border-radius: 12px; font-size: 16px; padding: 0 10px; width: 100%; min-width: 0; }
  .rm-main :global(.rr .rb) { flex: 1; }
  .rm-main :global(.rb.pri) { background: var(--pr); color: #fff; }
  .rm-main :global(.rb:disabled) { opacity: 0.45; }
  .rm-main :global(.rb:active) { filter: brightness(1.25); }
  .rm-main :global(.rr) { display: flex; gap: 10px; }
  .rm-main :global(.chips) { display: flex; gap: 8px; overflow-x: auto; scrollbar-width: none; margin: 0 -16px; padding: 0 16px; }
  .rm-main :global(.chips button) { flex-shrink: 0; height: 38px; border-radius: 19px; background: var(--s2); font-size: 15px; font-weight: 500; }
  .rm-main :global(.chips .on) { background: var(--pr); color: #fff; }
  .rm-main :global(.sub) { color: var(--mu); font-size: 14px; margin: 0; }
  .rm-main :global(.grid2) { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; }
  .rm-main :global(.tile) { position: relative; display: block; width: 100%; height: auto; aspect-ratio: 16 / 10; padding: 0; border-radius: 12px;
    overflow: hidden; background: var(--s2); outline: 3px solid transparent; outline-offset: -1px; }
  .rm-main :global(.tile.air) { outline-color: var(--live); }
  .rm-main :global(.tile.next) { outline-color: var(--ok); }
  .rm-main :global(.tile.pick) { outline-color: var(--pr); }
  .rm-main :global(.tile .nm) { position: absolute; left: 0; right: 0; bottom: 0; padding: 18px 10px 7px; text-align: left; font-size: 14px; font-weight: 500; color: #fff;
    overflow: hidden; text-overflow: ellipsis; background: linear-gradient(transparent, #000c); }
</style>
