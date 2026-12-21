<script lang="ts">
  // Ajustes: as mesmas etapas do assistente, organizadas por categoria.
  import { onMount } from "svelte";
  import type { Background, GeneralSettings } from "../../api";
  import { live } from "../../live.svelte";
  import type { PerfSettings } from "../../perf";
  import { applyTheme } from "../../theme";
  import Icon from "../Icon.svelte";
  import StepChurch from "./StepChurch.svelte";
  import StepPerformance from "./StepPerformance.svelte";
  import StepScreens from "./StepScreens.svelte";
  import StepBible from "./StepBible.svelte";
  import StepPhone from "./StepPhone.svelte";
  import StepAdvanced from "./StepAdvanced.svelte";
  import WallpaperPicker from "./WallpaperPicker.svelte";

  type Tab = "general" | "perf" | "screens" | "bible" | "phone" | "advanced";
  let { onclose, onwizard, tab: initial = "general" }: { onclose: () => void; onwizard: () => void; tab?: Tab } = $props();

  // svelte-ignore state_referenced_locally
  let tab = $state<Tab>(initial);
  // svelte-ignore state_referenced_locally
  let general = $state<GeneralSettings>({ ...live.general! });
  // svelte-ignore state_referenced_locally
  let perf = $state<PerfSettings>({ ...live.perf });
  // svelte-ignore state_referenced_locally
  const initialWallpaper = JSON.stringify(live.state?.wallpaper ?? null);
  // svelte-ignore state_referenced_locally
  let wallpaper = $state<Background>(live.state?.wallpaper ?? { type: "color", color: "#000000" });
  let dialog: HTMLDialogElement | undefined = $state();
  let saving = $state(false);

  const tabs: { id: Tab; icon: string; label: string }[] = [
    { id: "general", icon: "settings", label: "Geral" },
    { id: "perf", icon: "sun", label: "Desempenho" },
    { id: "screens", icon: "monitor", label: "Telão" },
    { id: "bible", icon: "book", label: "Bíblia" },
    { id: "phone", icon: "wifi", label: "Celular" },
    { id: "advanced", icon: "settings", label: "Avançado" },
  ];

  onMount(() => dialog?.showModal());

  function close() {
    dialog?.close();
    onclose();
  }

  // Cancelar desfaz a prévia do tema.
  function cancel() {
    if (live.general) applyTheme(live.general.theme);
    close();
  }

  async function save() {
    saving = true;
    try {
      await live.saveSettings($state.snapshot(general), $state.snapshot(perf));
      if (JSON.stringify(wallpaper) !== initialWallpaper) {
        await live.send({ type: "set_wallpaper", wallpaper: $state.snapshot(wallpaper) });
      }
      close();
    } catch (e) {
      live.showError(String(e));
    } finally {
      saving = false;
    }
  }
</script>

<dialog bind:this={dialog} oncancel={(e) => { e.preventDefault(); cancel(); }}>
  <nav>
    <h2>Ajustes</h2>
    {#each tabs as t}
      <button class={["tab", { on: tab === t.id }]} onclick={() => (tab = t.id)}>
        <Icon name={t.icon} size={18} /> {t.label}
      </button>
    {/each}
    <span class="spacer"></span>
    <button class="ghost again" onclick={() => { if (live.general) applyTheme(live.general.theme); dialog?.close(); onwizard(); }}>Refazer assistente inicial</button>
  </nav>

  <section>
    <div class="body scroll">
      {#if tab === "general"}<StepChurch bind:general />
      {:else if tab === "perf"}<StepPerformance bind:perf />
      {:else if tab === "screens"}<StepScreens bind:general /><div class="gap"></div><WallpaperPicker bind:value={wallpaper} />
      {:else if tab === "bible"}<StepBible />
      {:else if tab === "advanced"}<StepAdvanced bind:general bind:perf />
      {:else}<StepPhone bind:general />{/if}
    </div>
    <footer>
      <span class="spacer"></span>
      <button onclick={cancel}>Cancelar</button>
      <button class="primary" onclick={save} disabled={saving}>Salvar</button>
    </footer>
  </section>
</dialog>

<style>
  .gap { height: 16px; }
  dialog {
    width: min(1000px, 94vw); height: min(700px, 90vh); padding: 0; display: flex;
    background: var(--s1); color: var(--tx); border: 1px solid var(--bd); border-radius: 18px; overflow: hidden;
  }
  dialog:not([open]) { display: none; }
  dialog::backdrop { background: rgba(0, 0, 0, 0.6); }
  nav { width: 220px; flex: none; background: var(--bg); padding: 20px 12px; display: flex; flex-direction: column; gap: 4px; }
  h2 { margin: 0 8px 16px; font-size: 18px; }
  .tab { justify-content: flex-start; gap: 12px; background: transparent; color: var(--mu); }
  .tab.on { background: var(--s2); color: var(--tx); }
  .tab.on :global(svg) { color: var(--pr-l); }
  .again { font-size: 12px; }
  .spacer { flex: 1; }
  section { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .body { flex: 1; padding: 28px 32px; }
  footer { display: flex; gap: 10px; padding: 16px 32px; border-top: 1px solid var(--bd); }
  footer button { height: 42px; min-width: 110px; }
</style>
