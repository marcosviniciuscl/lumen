<script lang="ts">
  // Uma configuração: nome e explicação à esquerda, controle à direita. A
  // barra laranja marca o que está diferente do padrão; "avançado" só aparece
  // com "Mostrar opções avançadas" ligado.
  import type { Snippet } from "svelte";
  import { rowId } from "../../settings";
  import { sui } from "./ui.svelte";

  let {
    label,
    hint = "",
    advanced = false,
    changed = false,
    stack = false,
    children,
  }: {
    label: string;
    hint?: string;
    advanced?: boolean;
    changed?: boolean;
    /** Controle embaixo do texto (listas, campos largos). */
    stack?: boolean;
    children?: Snippet;
  } = $props();

  const id = $derived(rowId(label));
  const visible = $derived(!advanced || sui.advanced || sui.flash === id);

  // O controle (interruptor, campo, lista) ganha o nome e a explicação da linha: sem isso o
  // leitor de tela (e a automação) só via "caixa de seleção" sem nome.
  function nameControls(el: HTMLElement) {
    const apply = () => {
      for (const c of el.querySelectorAll<HTMLElement>("input, textarea, [role=combobox]")) {
        // Já tem nome próprio (a lista Select usa o title como nome: o da linha é melhor).
        const named = c.hasAttribute("aria-labelledby") || (c.tagName !== "BUTTON" && !!c.getAttribute("aria-label"));
        if (named) continue;
        c.setAttribute("aria-labelledby", `${id}-n`);
        if (hint) c.setAttribute("aria-describedby", `${id}-h`);
      }
    };
    apply();
    const mo = new MutationObserver(apply);
    mo.observe(el, { childList: true, subtree: true });
    return () => mo.disconnect();
  }
</script>

{#if visible}
  <div {id} class={["row", { stack, flash: sui.flash === id }]}>
    {#if changed}<span class="bar" title="Alterado do padrão"></span>{/if}
    <div class="txt">
      <span class="name"><span id={`${id}-n`}>{label}</span>{#if advanced}<span class="adv">avançado</span>{/if}</span>
      {#if hint}<span class="hint" id={`${id}-h`}>{hint}</span>{/if}
    </div>
    {#if children}<div class="ctl" {@attach nameControls}>{@render children()}</div>{/if}
  </div>
{/if}

<style>
  .row { position: relative; display: flex; align-items: center; gap: 20px; padding: 13px 0; border-radius: 10px;
    transition: background .4s; }
  .row.stack { flex-direction: column; align-items: stretch; gap: 12px; }
  .row.flash { background: color-mix(in srgb, var(--pr) 14%, transparent); box-shadow: 0 0 0 8px color-mix(in srgb, var(--pr) 14%, transparent); }
  .bar { position: absolute; left: -13px; top: 15px; width: 3px; height: 18px; border-radius: 2px; background: var(--warn); }
  .txt { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 4px; }
  .name { font-size: 14.5px; font-weight: 600; display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
  .hint { font-size: 12px; color: var(--mu); line-height: 1.45; }
  .adv { font-size: 11px; font-weight: 700; padding: 2px 12px; border-radius: 999px;
    color: var(--pr-l); background: color-mix(in srgb, var(--pr) 22%, transparent); }
  .ctl { flex: none; display: flex; align-items: center; gap: 8px; max-width: 60%; }
  .stack .ctl { max-width: none; }
  /* Controles comuns dentro das linhas. */
  .ctl :global(select), .ctl :global(.ui-select), .ctl :global(input:not([type="checkbox"])) { height: 36px; min-width: 200px; background: var(--bg); border-color: transparent; }
  .ctl :global(input.num) { min-width: 0; width: 120px; }
</style>
