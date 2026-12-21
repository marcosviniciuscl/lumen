<script lang="ts">
  // Plugins (prancha 04). Hoje: os módulos que já vêm no Lumen, cada um
  // ligável. Plugins de terceiros (WASM/JS com permissões) ainda não existem.
  import { live } from "../live.svelte";
  import { MODULES, modules, type ModuleId } from "../modules.svelte";
  import Icon from "./Icon.svelte";

  let tab = $state<"installed" | "explore" | "dev">("installed");

  function isOn(id: ModuleId) {
    return id === "remote" ? !!live.general?.remote_enabled : modules.on(id);
  }
  async function toggle(id: ModuleId, on: boolean) {
    if (id === "remote") {
      if (!live.general) return;
      try {
        await live.saveSettings({ ...live.general, remote_enabled: on }, live.perf);
      } catch (e) {
        live.showError(String(e));
      }
    } else modules.set(id, on);
  }
</script>

<div class="view scroll">
  <h1>Plugins</h1>
  <p class="muted lead">Ligue só o que sua igreja usa: o que fica desligado sai do menu e não pesa. Nada é apagado.</p>

  <div class="tabs">
    <button class={{ on: tab === "installed" }} onclick={() => (tab = "installed")}>Instalados ({MODULES.length})</button>
    <button class={{ on: tab === "explore" }} onclick={() => (tab = "explore")}>Explorar</button>
    <button class={{ on: tab === "dev" }} onclick={() => (tab = "dev")}>Desenvolver</button>
  </div>

  {#if tab === "installed"}
    <div class="grid">
      {#each MODULES as m}
        <div class="card">
          <div class="top">
            <span class="ic" style:color={m.color} style:background={`color-mix(in srgb, ${m.color} 16%, transparent)`}><Icon name={m.icon} size={22} /></span>
            <div class="nm"><b>{m.name}</b><small>incluído no Lumen</small></div>
            <input type="checkbox" class="switch" checked={isOn(m.id)} onchange={(e) => toggle(m.id, e.currentTarget.checked)} />
          </div>
          <p>{m.desc}</p>
          <span class="perm"><Icon name="settings" size={12} /> {m.perms}</span>
        </div>
      {/each}
    </div>
  {:else if tab === "explore"}
    <div class="empty">
      <Icon name="puzzle" size={40} />
      <b>Ainda não há plugins de terceiros</b>
      <p class="muted">A loja de plugins está nos planos. Por enquanto, tudo o que o Lumen faz já vem incluído na aba Instalados.</p>
    </div>
  {:else}
    <div class="card api">
      <b class="t">API de plugins (proposta)</b>
      <p class="muted">Ainda não implementada. A ideia: módulos WASM ou scripts JS isolados, cada um pedindo permissões explícitas.
        Ganchos previstos: onSlideChange · onServiceLoad · registerPanel · registerCommand · output.overlay · library.import</p>
      <div class="cols">
        <pre>{`import { lumen } from "@lumen/plugin";

lumen.on("slide:change", (slide) => {
  obs.setText("letra", slide.text);   // envia ao OBS
});

lumen.registerCommand("Transpor +1", () => lumen.song.transpose(1));`}</pre>
        <div>
          <b>Formato do pacote</b>
          <pre class="plain">{`meu-plugin/
  plugin.toml   → nome, versão, permissões
  main.wasm     → lógica (rápido e isolado)
  ui/           → painel opcional (HTML/Svelte)`}</pre>
          <p class="muted small">Ideias e sugestões: abra uma issue no repositório do Lumen no GitHub.</p>
        </div>
      </div>
    </div>
  {/if}
</div>

<style>
  .view { height: 100%; box-sizing: border-box; padding: 40px 60px; display: flex; flex-direction: column; gap: 18px; }
  .view > * { flex-shrink: 0; }
  h1 { margin: 0; font-size: 32px; font-weight: 800; }
  .lead { margin: -6px 0 8px; font-size: 15px; }
  .tabs { display: flex; gap: 8px; }
  .tabs button { height: 38px; padding: 0 30px; background: transparent; color: var(--mu); }
  .tabs button.on { background: var(--s2); color: var(--tx); font-weight: 700; }
  .grid { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 24px; }
  .card { background: var(--s1); border-radius: 16px; padding: 24px; display: flex; flex-direction: column; gap: 16px; }
  .top { display: flex; gap: 16px; align-items: center; }
  .ic { width: 52px; height: 52px; border-radius: 12px; display: grid; place-items: center; flex: none; }
  .nm { flex: 1; display: flex; flex-direction: column; gap: 3px; }
  .nm b { font-size: 18px; }
  .nm small { color: var(--dim); font-size: 12px; }
  .card p { margin: 0; color: var(--mu); font-size: 14px; min-height: 38px; }
  .perm { align-self: flex-start; display: inline-flex; gap: 6px; align-items: center; padding: 4px 12px; border-radius: 999px; background: var(--s2);
    color: var(--mu); font-size: 11px; }
  .empty { display: flex; flex-direction: column; align-items: center; gap: 10px; padding: 80px 20px; color: var(--dim); text-align: center; }
  .empty b { color: var(--tx); font-size: 18px; }
  .api .t { font-size: 18px; }
  .cols { display: grid; grid-template-columns: 1.4fr 1fr; gap: 40px; }
  pre { margin: 0; padding: 20px; border-radius: 12px; background: var(--bg); font-size: 14px; line-height: 1.6; white-space: pre-wrap; }
  pre.plain { background: transparent; padding: 8px 0; color: var(--mu); }
  .small { font-size: 12px; }
</style>
