// Menu do botão direito (ContextMenu.svelte): as opções do que está embaixo do mouse, no lugar do
// menu do navegador, que tem "Voltar" e "Recarregar". Os botões ⋮ abrem o mesmo menu.

export type MenuItem = {
  label: string;
  icon?: string;
  /** Tecla que faz o mesmo, só para mostrar. */
  key?: string;
  /** Ligado agora (marca a opção). */
  on?: boolean;
  danger?: boolean;
  run: () => void;
};
/** "-" separa grupos; o que for falso some (opção que não vale para este item). */
export type MenuEntry = MenuItem | "-" | false | null | undefined;
export type MenuAt = { x: number; y: number } | { button: DOMRect };

export class ContextMenuState {
  open = $state.raw<{ items: (MenuItem | "-")[]; at: MenuAt } | null>(null);

  show(entries: MenuEntry[], at: MenuAt) {
    const items: (MenuItem | "-")[] = [];
    for (const it of entries) if (it && (it !== "-" || (items.length && items[items.length - 1] !== "-"))) items.push(it);
    if (items[items.length - 1] === "-") items.pop();
    this.open = items.length ? { items, at } : null;
  }
  close() {
    this.open = null;
  }
}
/** O da janela. Dentro de um diálogo ele não recebe cliques: lá, crie outro e passe a `ContextMenu`. */
export const contextMenu = new ContextMenuState();

/** Campo de texto: fica o menu do sistema, com copiar e colar. */
const isText = (t: EventTarget | null) =>
  t instanceof HTMLElement && !!t.closest("textarea, [contenteditable], input:not([type=checkbox], [type=radio], [type=range], [type=button], [type=color])");

/** Use em `oncontextmenu`: abre as opções onde o mouse está. */
export function openMenu(e: MouseEvent, entries: MenuEntry[]) {
  if (isText(e.target)) return;
  e.preventDefault();
  e.stopPropagation();
  // Pela tecla de menu não há mouse: abre junto do que está com o foco.
  const byKey = !e.clientX && !e.clientY && e.currentTarget instanceof HTMLElement;
  contextMenu.show(entries, byKey ? { button: (e.currentTarget as HTMLElement).getBoundingClientRect() } : { x: e.clientX, y: e.clientY });
}

/** Use no clique de um botão ⋮: abre as opções junto dele. */
export function openMenuAt(e: MouseEvent, entries: MenuEntry[]) {
  e.stopPropagation();
  contextMenu.show(entries, { button: (e.currentTarget as HTMLElement).getBoundingClientRect() });
}

/** O menu do navegador não abre em lugar nenhum da janela, só nos campos de texto. */
export function noBrowserMenu() {
  window.addEventListener("contextmenu", (e) => {
    if (!isText(e.target)) e.preventDefault();
  });
}
