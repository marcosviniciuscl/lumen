<script lang="ts">
  // O som de uma janela (ou tela) capturada, no cartão da fonte em Cenas: como no OBS, ele segue a
  // fonte. Precisa do som do computador passando pelo Lumen. Sem prancha no Penpot.
  import { live } from "../live.svelte";
  import { levels } from "../levels.svelte";
  import { sourceOf, withSource, type When } from "../mixer";
  import Icon from "./Icon.svelte";
  import Select from "./Select.svelte";

  let { id, screen }: { id: string; /** Tela inteira: não se sabe de quem é o som. */ screen: boolean } = $props();

  const g = $derived(live.general);
  const pc = $derived(levels.computer);
  const mine = $derived(g ? sourceOf(g, id) : null);
  const link = $derived(pc.follows.find((f) => f.id === id));
  $effect(() => levels.watch());
  $effect(() => levels.watchComputer());

  const WHEN: { value: When; label: string }[] = [
    { value: "on_air", label: "Som: só quando aparecer" },
    { value: "always", label: "Som: sempre" },
    { value: "never", label: "Som: nunca (só a imagem)" },
  ];
  // Com o programa achado pelo nome, não precisa perguntar.
  const ask = $derived(screen || !!mine?.program || !link);
  const names = $derived([...new Set([...pc.programs.map((p) => p.name), ...(mine?.program ? [mine.program] : [])])]);
  const programs = $derived([{ value: "", label: screen ? "Nenhum programa" : "Programa da janela" }, ...names.map((n) => ({ value: n, label: n }))]);
</script>

{#if g && mine && (pc.supported || g.sound.computer)}
  {#if !g.sound.computer}
    <button class="sm srs-on" title="O som do computador passa pelo Lumen, e o desta fonte só sai quando ela aparece no telão"
      onclick={() => live.patchGeneral({ sound: { ...g.sound, computer: true } })}><Icon name="volume" size={13} /> Controlar o som desta fonte</button>
  {:else}
    <Select value={mine.when} label="Quando sai o som" options={WHEN} onchange={(v) => live.patchGeneral(withSource(g, { ...mine, when: v as When }))} />
    {#if ask}
      <Select value={mine.program ?? ""} label="De qual programa é o som" options={programs} onchange={(v) => live.patchGeneral(withSource(g, { ...mine, program: v || null }))} />
    {/if}
    <span class="srs-now">{link ? `${link.program}: ${link.on ? "saindo nas caixas" : "só o técnico ouve agora"}` : screen && !mine.program ? "Escolha de qual programa é o som" : "O programa ainda não tocou nada"}</span>
  {/if}
{/if}

<style>
  .srs-now { font-size: 12px; color: var(--mu); }
  .srs-on { align-self: flex-start; }
</style>
