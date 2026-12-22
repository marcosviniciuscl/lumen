<script lang="ts">
  // Tela preta, logo, só o fundo ou texto escondido (prancha 16d): o que estava
  // no ar continua guardado, e um botão volta para ele.
  import { live } from "../../live.svelte";
  import type { OutputMode } from "../../api";

  let { mode, back }: { mode: Exclude<OutputMode, "normal">; back: string } = $props();

  const SAYS: Record<typeof mode, string> = {
    black: "A tela está preta",
    logo: "Só o logo na tela",
    background: "Só o papel de parede na tela",
    clear: "O texto está escondido",
  };
  const KEY: Record<typeof mode, string> = { black: "F4", logo: "F3", background: "F2", clear: "F1" };
</script>

<div class="lh">
  <div class="lh-box">{SAYS[mode]}</div>
  <button class="primary lh-back" onclick={() => live.send({ type: "toggle_mode", mode })}>{back ? `Voltar para ${back}` : "Voltar ao normal"}</button>
  <p class="lh-note">Ou aperte {KEY[mode]} de novo. O mesmo vale para Limpar (F1), Fundo (F2), Logo (F3) e Preto (F4).</p>
</div>

<style>
  .lh { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 20px; background: var(--s1); border-radius: 12px; padding: 18px; }
  .lh-box { flex: 1; min-height: 120px; display: grid; place-items: center; border-radius: 10px; background: #000; border: 1px solid var(--bd);
    color: var(--dim); font-size: 16px; font-weight: 500; }
  .lh-back { height: 48px; font-size: 15px; flex-shrink: 0; }
  .lh-note { margin: -8px 0 0; font-size: 12px; color: var(--dim); }
</style>
