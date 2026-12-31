<script lang="ts">
  // Automações (aba de Cenas): que cena entra com cada conteúdo e qual fica quando ele sai.
  import { live } from "../live.svelte";
  import type { OutputConfig } from "../api";
  import { ruleOf, TRIGGERS, type Leave, type Trigger } from "../scenes";
  import Icon from "./Icon.svelte";
  import Select from "./Select.svelte";

  let { output }: { output: OutputConfig } = $props();

  const set = $derived(live.state!.scene_set);
  const scenes = $derived(set.scenes.map((x) => ({ value: `cena:${x.id}`, label: x.name })));
  const rows = $derived(TRIGGERS.map((t) => {
    const r = ruleOf(set, t.id, output.id);
    return { ...t, enter: r?.enter ?? null, leave: r?.leave ?? ({ do: "stay" } as Leave) };
  }));

  function save(on: Trigger, enter: string | null, leave: Leave) {
    // "Voltar" só faz sentido se algo entrou.
    if (!enter && leave.do === "back") leave = { do: "stay" };
    live.send({ type: "set_scene_rule", rule: { on, output: output.id, enter, leave } });
  }
  const idOf = (v: string) => v.slice("cena:".length);
  // Escolher a cena de entrada pela primeira vez já deixa a volta pronta.
  function setEnter(r: (typeof rows)[number], v: string) {
    save(r.id, v ? idOf(v) : null, v && !r.enter && r.leave.do === "stay" ? { do: "back" } : r.leave);
  }
  const setLeave = (r: (typeof rows)[number], v: string) =>
    save(r.id, r.enter, v === "stay" || v === "back" ? { do: v } : { do: "scene", id: idOf(v) });
</script>

<div class="sa">
  <p class="sa-lead">O Lumen troca a cena sozinho quando o conteúdo entra no telão e de novo quando ele sai. Se você trocar de cena à mão no meio, vale a sua escolha.</p>
  <div class="sa-row sa-head"><span>Conteúdo</span><span>Ao entrar</span><span>Ao sair</span></div>
  {#each rows as r (r.id)}
    <div class={["sa-row", { on: r.enter || r.leave.do === "scene" }]}>
      <span class="sa-name"><Icon name={r.icon} size={17} /> {r.label}</span>
      <Select value={r.enter ? `cena:${r.enter}` : ""} title={`Cena ao entrar: ${r.label}`} onchange={(v) => setEnter(r, v)}
        options={[{ value: "", label: "Não mudar" }, ...scenes]} />
      <Select value={r.leave.do === "scene" ? `cena:${r.leave.id}` : r.leave.do} title={`Cena ao sair: ${r.label}`} onchange={(v) => setLeave(r, v)}
        options={[{ value: "stay", label: "Não mudar" }, ...(r.enter ? [{ value: "back", label: "Voltar à cena de antes" }] : []), ...scenes]} />
    </div>
  {/each}
  <p class="sa-lead">Com dois conteúdos no ar, vale o que está por cima. Exemplo: um vídeo sobre um versículo usa a cena do vídeo e, quando ele termina, volta a da Bíblia.</p>
</div>

<style>
  .sa { display: flex; flex-direction: column; gap: 8px; max-width: 980px; }
  .sa-lead { margin: 4px 0 8px; color: var(--mu); font-size: 13px; line-height: 1.5; }
  .sa-row { display: grid; grid-template-columns: minmax(180px, 1fr) minmax(200px, 1.2fr) minmax(200px, 1.2fr); gap: 14px; align-items: center;
    padding: 10px 16px; border-radius: 12px; background: var(--s1); border: 1px solid transparent; }
  .sa-row.on { border-color: color-mix(in srgb, var(--pr) 45%, transparent); }
  .sa-head { background: none; padding-block: 4px; font-size: 11px; font-weight: 800; letter-spacing: 0.12em; color: var(--dim); text-transform: uppercase; }
  .sa-name { display: flex; align-items: center; gap: 10px; font-size: 14px; font-weight: 600; }
</style>
