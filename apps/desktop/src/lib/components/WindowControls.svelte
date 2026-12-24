<script lang="ts" module>
  import { getCurrentWindow, type Window } from "@tauri-apps/api/window";
  // Área de arrastar (data-tauri-drag-region), como a barra de título do
  // sistema: arrastar move a janela e dois cliques maximizam. O script do Tauri
  // começa a mover já no primeiro clique; no Linux o sistema então segura o
  // mouse e a página não vê o segundo clique. Aqui só move quando o mouse anda
  // com o botão apertado, e o script do Tauri não roda (captura).
  const CLICKABLE = new Set(["A", "BUTTON", "INPUT", "SELECT", "TEXTAREA", "LABEL", "SUMMARY"]);
  let installed = false;

  function onDragRegion(path: EventTarget[]) {
    for (const el of path) {
      if (!(el instanceof HTMLElement)) continue;
      const attr = el.getAttribute("data-tauri-drag-region");
      if (attr === null && (CLICKABLE.has(el.tagName) || el.getAttribute("role") === "button")) return false;
      if (attr === null) continue;
      if (attr === "false") return false;
      return attr === "deep" || el === path[0];
    }
    return false;
  }

  function installDragRegion(win: Window) {
    if (installed) return;
    installed = true;
    let last = { t: 0, x: 0, y: 0 };
    let press: { x: number; y: number } | null = null;
    window.addEventListener(
      "mousedown",
      (e) => {
        if (e.button !== 0 || !onDragRegion(e.composedPath())) return;
        e.preventDefault();
        e.stopImmediatePropagation();
        const near = Math.abs(e.screenX - last.x) < 6 && Math.abs(e.screenY - last.y) < 6;
        if (e.timeStamp - last.t < 450 && near) {
          last = { t: 0, x: 0, y: 0 };
          press = null;
          void win.toggleMaximize();
        } else {
          last = { t: e.timeStamp, x: e.screenX, y: e.screenY };
          press = { x: e.screenX, y: e.screenY };
        }
      },
      true,
    );
    window.addEventListener("mousemove", (e) => {
      if (!press || !(e.buttons & 1)) return (press = null);
      if (Math.abs(e.screenX - press.x) + Math.abs(e.screenY - press.y) < 4) return;
      press = null;
      last = { t: 0, x: 0, y: 0 };
      void win.startDragging();
    });
    window.addEventListener("mouseup", () => (press = null));
  }
</script>

<script lang="ts">
  import { onMount } from "svelte";
  import { inTauri } from "../api";
  import Icon from "./Icon.svelte";

  // Minimizar, maximizar e fechar: a janela do operador não tem a moldura do
  // sistema (tauri.conf.json, "decorations": false). Quem usa marca a área de
  // arrastar com data-tauri-drag-region="deep".
  let maximized = $state(false);
  let win: Window | null = null;

  onMount(() => {
    if (!inTauri) return;
    win = getCurrentWindow();
    installDragRegion(win);
    const root = document.documentElement;
    root.classList.add("frameless");
    let alive = true;
    let stop: (() => void) | undefined;
    const sync = async () => {
      maximized = (await win?.isMaximized()) ?? false;
      root.classList.toggle("win-max", maximized);
    };
    void sync();
    void win.onResized(() => void sync()).then((un) => (alive ? (stop = un) : un()));
    return () => {
      alive = false;
      stop?.();
    };
  });
</script>

{#if inTauri}
  <div class="winctl">
    <button title="Minimizar" aria-label="Minimizar" onclick={() => win?.minimize()}><Icon name="minus" size={16} stroke={2.2} /></button>
    <button title={maximized ? "Restaurar" : "Maximizar"} aria-label={maximized ? "Restaurar" : "Maximizar"} onclick={() => win?.toggleMaximize()}>
      <Icon name={maximized ? "restore" : "maximize"} size={15} stroke={2} />
    </button>
    <button class="close" title="Fechar" aria-label="Fechar" onclick={() => win?.close()}><Icon name="x" size={16} stroke={2.2} /></button>
  </div>
{/if}

<style>
  .winctl { display: flex; align-items: center; gap: 8px; flex-shrink: 0; }
  .winctl button {
    width: 28px; height: 28px; padding: 0; border-radius: 50%;
    display: grid; place-items: center;
    background: var(--s2); color: var(--mu);
    transition: background 0.15s, color 0.15s;
  }
  .winctl button:hover { background: var(--s3); color: var(--tx); }
  .winctl button:active { transform: scale(0.94); }
  .winctl .close:hover { background: var(--live); color: #fff; }
</style>
