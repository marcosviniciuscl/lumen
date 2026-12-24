<script lang="ts">
  // Sino do cabeçalho: abre o painel com as notificações (celulares que
  // conectam, telas, transmissão, quedas do programa, erros). Abrir marca
  // todas como lidas; as que eram novas ficam destacadas enquanto o painel
  // está aberto.
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  import { notices } from "../notices.svelte";

  let open = $state(false);
  let now = $state(Date.now());
  let fresh = $state<number[]>([]);
  let root: HTMLElement | undefined = $state();

  const ICONS: Record<string, string> = {
    phone: "phone",
    screen: "monitor",
    stream: "radio",
    media: "image",
    crash: "alert",
    error: "alert",
    launcher: "restart",
    update: "download",
  };

  onMount(() => {
    void notices.init();
    const tick = setInterval(() => (now = Date.now()), 30_000);
    const outside = (e: PointerEvent) => {
      if (open && root && !root.contains(e.target as Node)) open = false;
    };
    const esc = (e: KeyboardEvent) => {
      if (open && e.key === "Escape") open = false;
    };
    window.addEventListener("pointerdown", outside, true);
    window.addEventListener("keydown", esc);
    return () => {
      clearInterval(tick);
      window.removeEventListener("pointerdown", outside, true);
      window.removeEventListener("keydown", esc);
    };
  });

  // Chegou outra com o painel aberto: já foi vista.
  $effect(() => {
    if (open && notices.unread) seen();
  });

  function seen() {
    fresh = [...fresh, ...notices.list.filter((n) => !n.read).map((n) => n.id)];
    notices.markRead();
  }

  function toggle() {
    open = !open;
    if (open) {
      now = Date.now();
      fresh = [];
      seen();
    }
  }

  function when(ms: number) {
    const s = Math.max(0, Math.round((now - ms) / 1000));
    if (s < 60) return "agora";
    if (s < 3600) return `há ${Math.round(s / 60)} min`;
    const d = new Date(ms);
    const hm = d.toLocaleTimeString("pt-BR", { hour: "2-digit", minute: "2-digit" });
    const day = (t: number) => new Date(t).toDateString();
    if (day(ms) === day(now)) return hm;
    if (day(ms) === day(now - 86_400_000)) return `ontem ${hm}`;
    return `${d.toLocaleDateString("pt-BR", { day: "2-digit", month: "2-digit" })} ${hm}`;
  }
</script>

<!-- Fora da área de arrastar a janela (o cabeçalho é a barra da janela). -->
<div class="nb" bind:this={root} data-tauri-drag-region="false">
  <button class={["bellbtn", { on: open }]} title="Notificações" aria-label="Notificações" aria-expanded={open} onclick={toggle}>
    <Icon name="bell" size={18} />
    {#if notices.unread}<span class="dot">{notices.unread > 9 ? "9+" : notices.unread}</span>{/if}
  </button>
  {#if open}
    <div class="panel" role="dialog" aria-label="Notificações">
      <header>
        <strong>Notificações</strong>
        {#if notices.list.length}<button class="link" onclick={() => notices.clear()}>Limpar tudo</button>{/if}
      </header>
      {#if notices.list.length === 0}
        <div class="empty">
          <Icon name="bell" size={26} />
          <p>Nenhuma notificação</p>
          <small>Celulares que conectam, telas, transmissão e quedas do programa aparecem aqui.</small>
        </div>
      {:else}
        <ul>
          {#each [...notices.list].reverse() as n (n.id)}
            <li class={["note", n.level, { fresh: fresh.includes(n.id) }]}>
              <span class="ic"><Icon name={ICONS[n.kind] ?? "bell"} size={15} /></span>
              <div class="tx">
                <div class="t">{n.title}{#if n.count > 1}<span class="count">{n.count}×</span>{/if}</div>
                {#if n.body}<div class="b">{n.body}</div>{/if}
              </div>
              <time>{when(n.at_ms)}</time>
            </li>
          {/each}
        </ul>
      {/if}
    </div>
  {/if}
</div>

<style>
  .nb { position: relative; flex-shrink: 0; }
  .bellbtn {
    position: relative; width: 38px; height: 38px; padding: 0; border-radius: 10px;
    display: grid; place-items: center;
  }
  .bellbtn.on { background: var(--s3); }
  .dot {
    position: absolute; top: 3px; right: 2px; min-width: 17px; height: 17px; padding: 0 4px;
    border-radius: 999px; background: var(--live); color: #fff; font-size: 10.5px; font-weight: 700;
    display: grid; place-items: center; box-shadow: 0 0 0 2px var(--s1);
  }
  .panel {
    position: absolute; top: calc(100% + 10px); right: -6px; z-index: 60;
    width: 380px; max-height: min(560px, 75vh); display: flex; flex-direction: column;
    background: var(--s1); border: 1px solid var(--bd); border-radius: 14px;
    box-shadow: 0 18px 48px rgba(0, 0, 0, 0.45); overflow: hidden;
    animation: nb-in 0.16s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  @keyframes nb-in { from { opacity: 0; transform: translateY(-6px); } }
  header {
    display: flex; align-items: center; justify-content: space-between;
    padding: 14px 16px 10px; border-bottom: 1px solid var(--bd);
  }
  header strong { font-size: 15px; }
  .link { background: none; border: 0; padding: 4px 6px; height: auto; color: var(--pr); font-size: 12.5px; font-weight: 600; }
  .link:hover { text-decoration: underline; background: none; }
  ul { list-style: none; margin: 0; padding: 6px; overflow-y: auto; }
  .note {
    display: grid; grid-template-columns: 30px minmax(0, 1fr) auto; gap: 10px; align-items: start;
    padding: 10px; border-radius: 10px;
  }
  .note + .note { margin-top: 2px; }
  .note.fresh { background: color-mix(in srgb, var(--pr) 10%, transparent); }
  .ic {
    width: 30px; height: 30px; border-radius: 9px; display: grid; place-items: center;
    background: var(--s3); color: var(--mu);
  }
  .note.ok .ic { background: color-mix(in srgb, var(--ok, #2bd68a) 18%, transparent); color: var(--ok, #2bd68a); }
  .note.warn .ic { background: color-mix(in srgb, #f5a524 18%, transparent); color: #f5a524; }
  .note.error .ic { background: color-mix(in srgb, var(--live) 18%, transparent); color: var(--live); }
  .t { font-size: 13.5px; font-weight: 600; line-height: 1.35; overflow-wrap: anywhere; }
  .count {
    margin-left: 6px; padding: 1px 6px; border-radius: 999px; background: var(--s3); color: var(--mu);
    font-size: 11px; font-weight: 700; vertical-align: 1px;
  }
  .b { margin-top: 2px; font-size: 12.5px; color: var(--mu); line-height: 1.4; overflow-wrap: anywhere; }
  time { font-size: 11.5px; color: var(--dim); white-space: nowrap; padding-top: 2px; }
  .empty { display: grid; justify-items: center; gap: 6px; padding: 34px 28px 38px; text-align: center; color: var(--dim); }
  .empty p { margin: 6px 0 0; font-weight: 600; color: var(--mu); }
  .empty small { font-size: 12.5px; line-height: 1.45; }
</style>
