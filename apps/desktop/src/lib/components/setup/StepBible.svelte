<script lang="ts">
  // Versões da Bíblia: as livres já vêm instaladas; outras se importam de
  // arquivo .sql (várias versões de uma vez) ou .json (uma versão).
  import { confirmed } from "../../confirm";
  import { onMount } from "svelte";
  import { api, onBibles, type BibleVersion } from "../../api";
  import { live } from "../../live.svelte";
  import { describeImport, pickAndImportBible } from "../../bibleImport";
  import Icon from "../Icon.svelte";

  let versions = $state<BibleVersion[]>([]);
  let abbrev = $state("");
  let name = $state("");
  let busy = $state(false);
  let message = $state<string | null>(null);

  async function load() {
    versions = await api.bibleVersions().catch(() => []);
  }

  onMount(() => {
    load();
    onBibles(load);
  });

  async function choose() {
    busy = true;
    message = null;
    try {
      const list = await pickAndImportBible(abbrev, name);
      if (!list) return;
      await load();
      message = describeImport(list);
      abbrev = "";
      name = "";
    } catch (e) {
      message = String(e).replace(/^Error: /, "");
    } finally {
      busy = false;
    }
  }

  async function remove(v: BibleVersion) {
    if (!(await confirmed(`Remover ${v.abbrev} — ${v.name}?`))) return;
    try {
      await api.deleteBible(v.abbrev);
      await load();
    } catch (e) {
      live.showError(String(e));
    }
  }
</script>

<div class="step">
  <p class="muted intro">
    O Lumen já vem com versões de <b>licença livre</b>. ARA, ARC, NVI, NAA, NTLH e outras têm direitos autorais das
    editoras e não podem vir junto. Se sua igreja tem o arquivo, importe aqui: <b>.sql</b> no modelo
    <code>versoes</code>/<code>livros</code>/<code>versiculos</code> (traz todas as versões de uma vez) ou
    <b>.json</b> com os 66 livros (uma versão).
  </p>

  {#if versions.length}
    <div class="list">
      {#each versions as v (v.abbrev)}
        <div class="ver">
          <span class="abbr">{v.abbrev}</span>
          <span class="txt">
            <strong>{v.name}</strong>
            <small>{v.builtin ? "Vem com o Lumen" : "Importada"}{v.copyright ? ` · ${v.copyright}` : ""}</small>
          </span>
          <button class="ghost icon" title="Remover" onclick={() => remove(v)}><Icon name="trash" size={16} /></button>
        </div>
      {/each}
    </div>
  {:else}
    <p class="muted">Instalando as Bíblias que vêm com o Lumen…</p>
  {/if}

  <div class="form">
    <label class="field small">Sigla <small>só .json</small><input bind:value={abbrev} placeholder="ARA" maxlength="8" /></label>
    <label class="field grow">Nome <small>só .json</small><input bind:value={name} placeholder="Almeida Revista e Atualizada" /></label>
    <button class="primary" onclick={choose} disabled={busy}>
      <Icon name="upload" size={16} /> {busy ? "Importando…" : "Importar arquivo"}
    </button>
  </div>
  {#if message}<p class="msg">{message}</p>{/if}
</div>

<style>
  .step { display: flex; flex-direction: column; gap: 16px; }
  .intro { margin: 0; line-height: 1.6; max-width: 680px; }
  .list { display: flex; flex-direction: column; gap: 6px; max-height: 280px; overflow-y: auto; }
  .ver { display: flex; align-items: center; gap: 12px; padding: 8px 8px 8px 12px; border-radius: 10px; background: var(--s2); }
  .abbr { min-width: 58px; padding: 3px 8px; border-radius: 6px; text-align: center; font-size: 12px; font-weight: 700;
    color: var(--pr-l); background: color-mix(in srgb, var(--pr) 16%, transparent); }
  .txt { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .txt small { color: var(--dim); font-size: 11px; line-height: 1.35; }
  .icon { width: 34px; height: 34px; padding: 0; flex: none; }
  .form { display: flex; gap: 12px; align-items: flex-end; }
  .small { width: 110px; }
  .grow { flex: 1; }
  .form button { height: 42px; }
  .msg { margin: 0; color: var(--pr-l); }
</style>
