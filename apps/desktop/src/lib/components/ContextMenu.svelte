<script lang="ts">
  // Menu do botão direito e dos botões ⋮ (context.svelte.ts). Sem prancha: segue o menu ⋮ da Mídia.
  // Um véu transparente embaixo dele segura o clique de fora: fechar o menu nunca projeta por
  // engano o que está atrás.
  import { contextMenu, type ContextMenuState, type MenuItem } from "../context.svelte";
  import { ownKeys } from "../controls.svelte";
  import Icon from "./Icon.svelte";

  let { menu = contextMenu }: { menu?: ContextMenuState } = $props();

  const m = $derived(menu.open);
  let veil = $state<HTMLDivElement>();
  let box = $state<HTMLDivElement>();
  let pos = $state({ left: 0, top: 0 });
  let before: HTMLElement | null = null;

  $effect(() => {
    if (!m || !veil || !box) return;
    const el = document.activeElement;
    before = el instanceof HTMLElement && el !== document.body ? el : null;
    // Popover: por cima de tudo, como a lista do Select.
    veil.showPopover?.();
    const { offsetWidth: w, offsetHeight: h } = box;
    const [right, bottom] = [innerWidth - 8, innerHeight - 8];
    let left: number, top: number;
    if ("button" in m.at) {
      const r = m.at.button;
      left = r.right - w;
      top = r.bottom + 4 + h > bottom ? r.top - 4 - h : r.bottom + 4;
    } else {
      left = m.at.x;
      top = m.at.y + h > bottom ? m.at.y - h : m.at.y;
    }
    pos = { left: Math.max(8, Math.min(left, right - w)), top: Math.max(8, Math.min(top, bottom - h)) };
    box.focus();
    const resize = () => close();
    window.addEventListener("resize", resize);
    window.addEventListener("blur", resize);
    // As setas são do menu, não do Próximo.
    const release = ownKeys(() => true);
    return () => {
      window.removeEventListener("resize", resize);
      window.removeEventListener("blur", resize);
      release();
    };
  });

  function close(back = false) {
    menu.close();
    // Com o mouse o foco não volta: num botão, o Espaço apertaria ele em vez do atalho.
    if (back) before?.focus();
    else before?.blur();
    before = null;
  }
  function pick(it: MenuItem) {
    close();
    it.run();
  }
  function outside(e: MouseEvent) {
    if (e.target !== veil) return;
    e.preventDefault();
    e.stopPropagation();
    close();
    if (e.type !== "contextmenu") return;
    // Botão direito em outro lugar: abre as opções de lá.
    const { clientX, clientY } = e;
    requestAnimationFrame(() =>
      document.elementFromPoint(clientX, clientY)?.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX, clientY })),
    );
  }
  function onkeydown(e: KeyboardEvent) {
    e.stopPropagation();
    const list = [...(box?.querySelectorAll<HTMLElement>("button") ?? [])];
    const i = list.indexOf(document.activeElement as HTMLElement);
    const to =
      e.key === "ArrowDown" ? (i + 1) % list.length
      : e.key === "ArrowUp" ? (i <= 0 ? list.length : i) - 1
      : e.key === "Home" ? 0
      : e.key === "End" ? list.length - 1
      : -1;
    if (to >= 0) list[to].focus();
    else if (e.key === "Escape" || e.key === "Tab") close(true);
    // Enter e Espaço apertam a opção marcada.
    else if (e.key === "Enter" || e.key === " ") return;
    e.preventDefault();
  }
</script>

{#if m}
  {#key m}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="ctx-veil" popover="manual" bind:this={veil} onclick={outside} oncontextmenu={outside}>
      <div class="ctx" role="menu" tabindex="-1" bind:this={box} style:left={`${pos.left}px`} style:top={`${pos.top}px`} {onkeydown}
        oncontextmenu={(e) => e.preventDefault()}>
        {#each m.items as it}
          {#if it === "-"}
            <div class="ctx-sep" role="separator"></div>
          {:else}
            <button role={it.on === undefined ? "menuitem" : "menuitemcheckbox"} aria-checked={it.on} class={["ghost", { danger: it.danger, on: it.on }]}
              onclick={() => pick(it)} onpointerenter={(e) => e.currentTarget.focus()}>
              {#if it.icon}<Icon name={it.icon} size={14} />{/if}
              <span>{it.label}</span>
              {#if it.key}<kbd>{it.key}</kbd>{/if}
            </button>
          {/if}
        {/each}
      </div>
    </div>
  {/key}
{/if}

<style>
  .ctx-veil { position: fixed; inset: 0; z-index: 1000; width: auto; height: auto; margin: 0; padding: 0; border: 0; background: none; color: inherit; overflow: hidden; }
  .ctx {
    position: absolute; min-width: 210px; max-width: 340px; max-height: calc(100vh - 16px); overflow-y: auto; display: flex; flex-direction: column;
    padding: 6px; border-radius: 12px; background: var(--s1); outline: none;
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.35), inset 0 0 0 1px var(--bd); animation: ctx-in 0.1s ease-out;
  }
  .ctx button { flex-shrink: 0; justify-content: flex-start; gap: 8px; height: 34px; font-weight: 500; color: var(--tx); outline: none; }
  .ctx button:focus { background: var(--s2); }
  .ctx button span { flex: 1; text-align: left; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .ctx .danger { color: var(--live); }
  .ctx .on, .ctx .on:focus { background: var(--live); color: #fff; }
  .ctx kbd { background: var(--s3); color: var(--mu); border-radius: 6px; padding: 2px 7px; font: 600 11px inherit; }
  .ctx .on kbd { background: rgba(255, 255, 255, 0.2); color: #fff; }
  .ctx-sep { flex-shrink: 0; height: 1px; margin: 6px 8px; background: var(--bd); }
  @keyframes ctx-in { from { opacity: 0; transform: translateY(-3px); } }
</style>
