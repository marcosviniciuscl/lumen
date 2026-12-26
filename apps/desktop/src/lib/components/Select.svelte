<script lang="ts" module>
  export type SelectOption<T extends string | number = string | number> = {
    value: T;
    label: string;
    /** Título de grupo: as opções com o mesmo grupo ficam juntas, sob ele. */
    group?: string;
    disabled?: boolean;
  };
</script>

<script lang="ts" generics="T extends string | number">
  // Lista de escolha no tema do Lumen (o <select> do sistema destoa do tema escuro).
  // Teclado como no select comum: setas, Enter, Esc, Home/End e letras para pular.
  // A lista abre por cima de tudo (popover), inclusive de diálogos.
  import { tick } from "svelte";
  import Icon from "./Icon.svelte";

  let {
    value = $bindable(),
    options,
    onchange,
    disabled = false,
    title,
    label,
    placeholder = "Escolher",
    class: klass = "",
  }: {
    value: T;
    options: SelectOption<T>[];
    onchange?: (v: T) => void;
    disabled?: boolean;
    title?: string;
    /** Nome para leitores de tela quando não há <label> em volta. */
    label?: string;
    placeholder?: string;
    class?: string;
  } = $props();

  const uid = "sel-" + Math.random().toString(36).slice(2, 9);
  const hasPopover = typeof HTMLElement !== "undefined" && "showPopover" in HTMLElement.prototype;
  let open = $state(false);
  let active = $state(-1);
  let btn = $state<HTMLButtonElement>();
  let list = $state<HTMLDivElement>();
  let pos = $state({ left: 0, top: 0 as number | null, bottom: null as number | null, width: 0, maxH: 320 });

  const same = (a: unknown, b: unknown) => String(a) === String(b);
  const current = $derived(options.find((o) => same(o.value, value)) ?? null);
  // Grupos na ordem em que aparecem; opções sem grupo vêm primeiro.
  const rows = $derived.by(() => {
    const out: ({ head: string } | { i: number; o: SelectOption<T> })[] = [];
    let last: string | undefined;
    options.forEach((o, i) => {
      if (o.group && o.group !== last) out.push({ head: o.group });
      last = o.group;
      out.push({ i, o });
    });
    return out;
  });

  function place() {
    if (!btn) return;
    const r = btn.getBoundingClientRect();
    const below = innerHeight - r.bottom - 10;
    const above = r.top - 10;
    const up = below < 180 && above > below;
    pos = {
      left: r.left,
      top: up ? null : r.bottom + 4,
      bottom: up ? innerHeight - r.top + 4 : null,
      width: r.width,
      maxH: Math.max(120, Math.min(320, up ? above : below)),
    };
  }
  async function show() {
    if (disabled || open) return;
    place();
    open = true;
    const cur = options.findIndex((o) => same(o.value, value));
    active = cur >= 0 ? cur : step(-1, 1);
    await tick();
    if (!list) return;
    if (hasPopover) list.showPopover?.();
    // Não deixa a lista passar da borda direita da janela.
    const w = list.offsetWidth;
    if (pos.left + w > innerWidth - 8) pos = { ...pos, left: Math.max(8, innerWidth - 8 - w) };
    reveal();
  }
  function hide(focus = true) {
    if (!open) return;
    if (hasPopover && list?.matches(":popover-open")) list.hidePopover();
    open = false;
    if (focus) btn?.focus();
  }
  function pick(i: number) {
    const o = options[i];
    if (!o || o.disabled) return;
    hide();
    if (same(o.value, value)) return;
    value = o.value;
    onchange?.(o.value);
  }
  // Próxima opção habilitada a partir de `from` (±1), sem dar a volta.
  function step(from: number, dir: 1 | -1) {
    for (let i = from + dir; i >= 0 && i < options.length; i += dir) if (!options[i].disabled) return i;
    return from;
  }
  function reveal() {
    list?.querySelector(`#${uid}-${active}`)?.scrollIntoView({ block: "nearest" });
  }
  function move(i: number) {
    active = i;
    tick().then(reveal);
  }

  // Letras pulam para a opção que começa com elas (sem acento, sem maiúscula).
  let typed = "";
  let typedAt = 0;
  const plain = (s: string) => s.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
  function typeahead(ch: string) {
    const now = Date.now();
    typed = now - typedAt > 700 ? ch : typed + ch;
    typedAt = now;
    const q = plain(typed);
    const n = options.length;
    const from = typed.length === 1 ? active + 1 : active;
    for (let k = 0; k < n; k++) {
      const i = (((from + k) % n) + n) % n;
      if (!options[i].disabled && plain(options[i].label).startsWith(q)) return i;
    }
    return -1;
  }

  function onkeydown(e: KeyboardEvent) {
    if (disabled) return;
    const k = e.key;
    let handled = true;
    if (!open) {
      if (k === "ArrowDown" || k === "ArrowUp" || k === "Enter" || k === " ") show();
      else if (k.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) {
        show().then(() => {
          const i = typeahead(k);
          if (i >= 0) move(i);
        });
      } else handled = false;
    } else if (k === "Escape") hide();
    else if (k === "Tab") {
      hide(false);
      handled = false;
    } else if (k === "ArrowDown") move(step(active, 1));
    else if (k === "ArrowUp") move(step(active, -1));
    else if (k === "Home") move(step(-1, 1));
    else if (k === "End") move(step(options.length, -1));
    else if (k === "PageDown") move(Array.from({ length: 8 }).reduce<number>((i) => step(i, 1), active));
    else if (k === "PageUp") move(Array.from({ length: 8 }).reduce<number>((i) => step(i, -1), active));
    else if (k === "Enter" || (k === " " && Date.now() - typedAt > 700)) pick(active);
    else if (k.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) {
      const i = typeahead(k);
      if (i >= 0) move(i);
    } else handled = false;
    // As teclas da lista não chegam aos atalhos do programa (setas passam slide, Esc limpa o telão).
    if (handled) {
      e.preventDefault();
      e.stopPropagation();
    }
  }

  // Clique fora fecha; rolar a página ou mudar a janela reposiciona.
  $effect(() => {
    if (!open) return;
    const down = (e: PointerEvent) => {
      const t = e.target as Node;
      if (btn?.contains(t) || list?.contains(t)) return;
      hide(false);
    };
    const scroll = (e: Event) => {
      if (e.target !== list) place();
    };
    const resize = () => hide(false);
    window.addEventListener("pointerdown", down, true);
    window.addEventListener("scroll", scroll, true);
    window.addEventListener("resize", resize);
    return () => {
      window.removeEventListener("pointerdown", down, true);
      window.removeEventListener("scroll", scroll, true);
      window.removeEventListener("resize", resize);
    };
  });
</script>

<button
  type="button"
  bind:this={btn}
  class={["ui-select", klass, { open, empty: !current }]}
  role="combobox"
  aria-haspopup="listbox"
  aria-expanded={open}
  aria-controls={`${uid}-list`}
  aria-activedescendant={open && active >= 0 ? `${uid}-${active}` : undefined}
  aria-label={label ?? title}
  {title}
  {disabled}
  onclick={() => (open ? hide() : show())}
  {onkeydown}>
  <span class="ui-select-value">{current?.label ?? placeholder}</span>
  <span class="ui-select-chev"><Icon name="chevronDown" size={16} /></span>
</button>

{#if open}
  <div
    bind:this={list}
    id={`${uid}-list`}
    class={["sel-list", "scroll", { fallback: !hasPopover }]}
    popover={hasPopover ? "manual" : undefined}
    role="listbox"
    tabindex="-1"
    aria-label={label ?? title}
    style:left={`${pos.left}px`}
    style:top={pos.top === null ? "auto" : `${pos.top}px`}
    style:bottom={pos.bottom === null ? "auto" : `${pos.bottom}px`}
    style:min-width={`${pos.width}px`}
    style:max-height={`${pos.maxH}px`}
    onpointerdown={(e) => e.preventDefault()}>
    {#each rows as r}
      {#if "head" in r}
        <div class="sel-group" role="presentation">{r.head}</div>
      {:else}
        <div
          id={`${uid}-${r.i}`}
          class={["sel-opt", { on: r.i === active, cur: same(r.o.value, value), off: r.o.disabled }]}
          role="option"
          tabindex="-1"
          aria-selected={same(r.o.value, value)}
          aria-disabled={r.o.disabled || undefined}
          onpointermove={() => !r.o.disabled && (active = r.i)}
          onclick={() => pick(r.i)}
          onkeydown={() => {}}>
          <span class="sel-label">{r.o.label}</span>
          {#if same(r.o.value, value)}<span class="sel-check"><Icon name="check" size={15} /></span>{/if}
        </div>
      {/if}
    {/each}
  </div>
{/if}

<style>
  .sel-list {
    position: fixed;
    inset: auto;
    margin: 0;
    z-index: 1000;
    box-sizing: border-box;
    max-width: min(440px, calc(100vw - 16px));
    padding: 5px;
    overflow-y: auto;
    border: 1px solid var(--bd);
    border-radius: 12px;
    background: var(--s1);
    color: var(--tx);
    box-shadow: 0 18px 44px rgba(0, 0, 0, 0.45), 0 2px 8px rgba(0, 0, 0, 0.3);
    font-size: 14px;
    animation: sel-in 0.12s ease-out;
  }
  @keyframes sel-in {
    from { opacity: 0; transform: translateY(-3px); }
  }
  .sel-group {
    padding: 9px 10px 4px;
    font-size: 10.5px;
    font-weight: 700;
    letter-spacing: 0.1em;
    text-transform: uppercase;
    color: var(--dim);
  }
  .sel-opt {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 34px;
    padding: 0 10px;
    border-radius: 8px;
    cursor: pointer;
    white-space: nowrap;
    color: var(--tx);
  }
  .sel-opt.on { background: var(--s3); }
  .sel-opt.cur { font-weight: 600; }
  .sel-opt.off { opacity: 0.45; cursor: default; }
  .sel-label { flex: 1; overflow: hidden; text-overflow: ellipsis; }
  .sel-check { display: flex; color: var(--pr-l); }
</style>
