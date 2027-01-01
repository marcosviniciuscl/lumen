<script lang="ts">
  // Som do computador pelo Lumen: um programa novo começa só no técnico. Se o técnico não toca, ele
  // fica mudo sem ninguém entender por quê: este cartão avisa uma vez e oferece a igreja.
  import { api } from "../api";
  import { live } from "../live.svelte";
  import { sound } from "../sound.svelte";
  import { CHURCH, newAndSilent, programOf, soundOuts, withProgram } from "../mixer";
  import Icon from "./Icon.svelte";

  let names = $state<string[]>([]);
  const on = $derived(!!live.general?.sound.computer);
  $effect(() => {
    if (!on) {
      names = [];
      return;
    }
    const look = async () => {
      try {
        const open = (await api.soundPrograms()).programs.map((p) => p.name);
        // Só olha os aparelhos de novo se há programa sem ajuste.
        if (open.some((n) => !live.general?.sound.programs.some((p) => p.name === n))) await sound.refresh();
        names = open;
      } catch {
        // sem o programa (ou de saída): fica como está
      }
    };
    // A primeira espera sumir o recado de "o som agora sai pelo Lumen".
    const first = setTimeout(() => void look(), 4500);
    const t = setInterval(() => void look(), 5000);
    return () => {
      clearTimeout(first);
      clearInterval(t);
    };
  });
  const name = $derived(live.general && on ? names.find((n) => newAndSilent(live.general!, n, sound.devices)) : undefined);
  // Guardar o programa, com ou sem a igreja, é o que faz o aviso não voltar.
  function answer(n: string, church: boolean) {
    const g = live.general;
    if (!g) return;
    const p = programOf(g, n);
    void live.patchGeneral(withProgram(g, church ? { ...p, routes: [...p.routes, CHURCH] } : p));
  }
  const church = $derived(live.general ? soundOuts(live.general)[0].name : "Igreja");
</script>

{#if name}
  <div class="sndask" role="status">
    <Icon name="volumeOff" size={18} />
    <div><strong>{name} está sem som</strong><span>O som do computador passa pelo Lumen.</span></div>
    <button class="ghost" onclick={() => answer(name, false)}>Deixar assim</button>
    <button class="primary" onclick={() => answer(name, true)}>Ligar {church === "Igreja" ? "na" : "em"} {church}</button>
  </div>
{/if}

<style>
  .sndask { display: flex; align-items: center; gap: 12px; padding: 12px 12px 12px 16px; border-radius: 14px; background: var(--s2);
    border: 1px solid var(--warn); box-shadow: 0 10px 30px rgba(0, 0, 0, 0.4); animation: sndask 0.25s ease-out; }
  .sndask > :global(svg) { color: var(--warn); flex: none; }
  .sndask div { display: flex; flex-direction: column; min-width: 180px; max-width: 320px; }
  .sndask span { color: var(--mu); font-size: 12px; }
  @keyframes sndask { from { opacity: 0; transform: translateX(20px); } }
  @media (prefers-reduced-motion: reduce) { .sndask { animation: none; } }
</style>
