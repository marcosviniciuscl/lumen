<script lang="ts">
  // Escolher a imagem de uma camada da cena: fundos prontos, imagens da Mídia ou do computador.
  import Icon from "./Icon.svelte";
  import BackgroundPicker from "./settings/BackgroundPicker.svelte";

  let { value, onpick, onclose }: { value: string | null; onpick: (file: string) => void; onclose: () => void } = $props();

  let dialog: HTMLDialogElement | undefined = $state();
  $effect(() => {
    if (dialog && !dialog.open) dialog.showModal();
  });
  const close = () => {
    dialog?.close();
    onclose();
  };
</script>

<dialog class="pp" bind:this={dialog} aria-label="Escolher imagem" oncancel={(e) => { e.preventDefault(); close(); }}>
  <header>
    <span class="pp-ic"><Icon name="image" size={18} /></span>
    <div class="grow"><h2>Imagem</h2><span class="muted pp-small">Vira uma camada da cena: em qualquer tamanho e lugar, na frente ou atrás das outras.</span></div>
    <button class="ghost pp-x" onclick={close} aria-label="Fechar"><Icon name="x" /></button>
  </header>
  <div class="pp-body">
    <BackgroundPicker {value} auto={false} hint="" onpick={(file) => { onpick(file); close(); }} />
  </div>
</dialog>

<style>
  .pp { width: min(720px, 94vw); max-height: 84vh; padding: 0; background: var(--s1); color: var(--tx); border: 1px solid var(--bd); border-radius: 16px; }
  .pp::backdrop { background: rgba(0, 0, 0, 0.6); }
  header { display: flex; align-items: center; gap: 12px; padding: 18px 20px 10px; }
  header h2 { margin: 0; font-size: 18px; }
  .grow { flex: 1; }
  .pp-small { font-size: 12px; }
  .pp-ic { width: 38px; height: 38px; display: grid; place-items: center; border-radius: 10px; background: var(--s2); color: var(--pr-l); flex: none; }
  .pp-x { width: 36px; padding: 0; }
  .pp-body { padding: 0 20px 18px; max-height: calc(84vh - 80px); overflow-y: auto; box-sizing: border-box; }
</style>
