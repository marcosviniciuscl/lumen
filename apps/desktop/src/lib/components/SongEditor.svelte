<script lang="ts">
  // Editor de música com prévia de como a letra vira slides.
  import { confirmed } from "../confirm";
  import { onMount } from "svelte";
  import { live } from "../live.svelte";
  import { api, type Song } from "../api";
  import { songSlides } from "../chords";
  import Icon from "./Icon.svelte";

  let { song, onclose }: { song: Song; onclose: (changed: boolean) => void } = $props();

  // Cópia de trabalho: o original só muda quando salvar.
  // svelte-ignore state_referenced_locally
  let draft = $state<Song>({ ...song });
  let dialog: HTMLDialogElement | undefined = $state();
  let saving = $state(false);

  onMount(() => dialog?.showModal());

  // Mesmas regras do núcleo (crates/lumen-core/src/song.rs): o que vai ao telão.
  const preview = $derived(songSlides(draft.lyrics, live.general?.text.max_lines ?? 4));
  const withChords = $derived(preview.some((s) => s.chords?.length));

  async function save() {
    saving = true;
    try {
      await api.saveSong($state.snapshot(draft));
      dialog?.close();
      onclose(true);
    } catch (e) {
      live.showError(String(e));
    } finally {
      saving = false;
    }
  }

  async function remove() {
    if (!draft.id || !(await confirmed(`Apagar “${draft.title}” da biblioteca?`))) return;
    try {
      await api.deleteSong(draft.id);
      dialog?.close();
      onclose(true);
    } catch (e) {
      live.showError(String(e));
    }
  }

  function cancel() {
    dialog?.close();
    onclose(false);
  }
</script>

<dialog bind:this={dialog} oncancel={(e) => { e.preventDefault(); cancel(); }}>
  <header>
    <h2>{draft.id ? "Editar música" : "Nova música"}</h2>
    <button class="ghost close" onclick={cancel} aria-label="Fechar"><Icon name="x" /></button>
  </header>

  <div class="body">
    <div class="form">
      <div class="row">
        <label class="grow">Título<input bind:value={draft.title} placeholder="Nome da música" /></label>
        <label class="small" title="O tom em que os acordes estão escritos">Tom<input bind:value={draft.key} placeholder="D" /></label>
        <label class="small" title="Batidas por minuto">BPM<input type="number" min="0" max="300" value={draft.bpm || ""} placeholder="—"
          oninput={(e) => (draft.bpm = Math.max(0, Math.round(Number(e.currentTarget.value) || 0)))} /></label>
      </div>
      <div class="row">
        <label class="grow">Artista / ministério<input bind:value={draft.artist} /></label>
        <label class="mid">CCLI<input bind:value={draft.ccli} /></label>
      </div>
      <label class="grow lyrics">
        Letra
        <textarea bind:value={draft.lyrics} spellcheck="false"></textarea>
      </label>
      <p class="muted tip">
        <code>[Verso 1]</code>, <code>[Coro]</code>… marcam as seções. Uma linha em branco começa um novo slide.
        Cifra: acordes na linha de cima da letra (como nos sites de cifra) ou entre colchetes, <code>[D]Te lou[G]varei</code>.
        No telão só aparece a letra.
      </p>
    </div>

    <div class="preview scroll">
      <div class="label">No telão · {preview.length} slides{withChords ? " · com cifra" : ""}</div>
      {#each preview as s, i}
        <div class="pslide">
          <div class="pl"><span>{s.label}</span><span>{i + 1}</span></div>
          <div class="pt">{s.text}</div>
        </div>
      {/each}
    </div>
  </div>

  <footer>
    {#if draft.id}
      <button class="ghost danger" onclick={remove}><Icon name="trash" size={16} /> Apagar</button>
    {/if}
    <span class="spacer"></span>
    <button onclick={cancel}>Cancelar</button>
    <button class="primary" onclick={save} disabled={saving || !draft.title.trim()}>Salvar</button>
  </footer>
</dialog>

<style>
  dialog {
    width: min(1100px, 92vw); height: min(780px, 90vh); padding: 0;
    background: var(--s1); color: var(--tx); border: 1px solid var(--bd); border-radius: 16px;
    display: flex; flex-direction: column;
  }
  dialog:not([open]) { display: none; }
  dialog::backdrop { background: rgba(0, 0, 0, 0.6); }
  header, footer { display: flex; align-items: center; gap: 10px; padding: 16px 20px; }
  header h2 { margin: 0; flex: 1; font-size: 18px; }
  .close { width: 36px; padding: 0; }
  .body { flex: 1; min-height: 0; display: grid; grid-template-columns: 1fr 340px; gap: 16px; padding: 0 20px; }
  .form { display: flex; flex-direction: column; gap: 12px; min-height: 0; }
  .row { display: flex; gap: 12px; }
  label { display: flex; flex-direction: column; gap: 6px; font-size: 12px; font-weight: 600; color: var(--mu); }
  .grow { flex: 1; }
  .small { width: 90px; }
  .mid { width: 160px; }
  .lyrics { flex: 1; min-height: 0; }
  .lyrics textarea { flex: 1; font: 400 14px/1.5 ui-monospace, "JetBrains Mono", "DejaVu Sans Mono", monospace; color: var(--tx); }
  .tip { margin: 0; font-size: 12px; }
  code { background: var(--s3); padding: 1px 6px; border-radius: 5px; }
  .preview { background: var(--bg); border-radius: 12px; padding: 14px; display: flex; flex-direction: column; gap: 8px; }
  .pslide { background: linear-gradient(135deg, #141b3a, #3b1f52); border-radius: 8px; padding: 10px 12px; }
  .pl { display: flex; justify-content: space-between; font-size: 11px; color: var(--pr-l); font-weight: 700; margin-bottom: 6px; }
  .pt { white-space: pre-line; text-align: center; font-weight: 700; font-size: 13px; line-height: 1.35; }
  .spacer { flex: 1; }
  .danger { color: var(--live); }
</style>
