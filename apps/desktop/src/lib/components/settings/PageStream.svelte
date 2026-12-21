<script lang="ts">
  // Transmissão: conexão com o OBS. O resto (cenas do OBS, transmitir,
  // gravar, letra por cima da câmera) fica na tela Transmissão.
  import { obs, obsTriggerLabel, type ObsTrigger } from "../../obs.svelte";
  import Icon from "../Icon.svelte";
  import Card from "./Card.svelte";
  import PageHead from "./PageHead.svelte";
  import Row from "./Row.svelte";

  let { onstream }: { onstream: () => void } = $props();
  const status = { off: "Desconectado", connecting: "Conectando…", on: "Conectado", error: "Não conectou" };
  const triggers = Object.keys(obsTriggerLabel) as ObsTrigger[];
</script>

<PageHead title="Transmissão" sub="Conexão com o OBS Studio. Cenas, transmissão e gravação ficam na tela Transmissão.">
  {#snippet actions()}<button onclick={onstream}><Icon name="radio" size={16} /> Abrir Transmissão</button>{/snippet}
</PageHead>

<div class="grid">
  <Card title="Controle do OBS">
    <Row label="Endereço" hint="No OBS: Ferramentas › Configurações do WebSocket. Normalmente ws://127.0.0.1:4455." stack>
      <input bind:value={obs.url} placeholder="ws://127.0.0.1:4455" />
    </Row>
    <Row label="Senha" hint="A senha do WebSocket do OBS (deixe vazio se não tiver)." stack>
      <input type="password" bind:value={obs.password} autocomplete="off" />
    </Row>
    <div class="st">
      <span class={["dot", obs.status]}></span>
      <span>{status[obs.status]}{obs.error ? ` · ${obs.error}` : ""}</span>
      <span class="grow"></span>
      {#if obs.status === "on" || obs.status === "connecting"}
        <button onclick={() => obs.disconnect()}>Desconectar</button>
      {:else}
        <button class="primary" onclick={() => obs.connect()}>Conectar</button>
      {/if}
    </div>
  </Card>

  <Card title="Trocar cena do OBS sozinho">
    {#each triggers as t}
      <Row label={obsTriggerLabel[t]} hint={obs.auto[t]?.scene ? `Cena “${obs.auto[t]?.scene}”` : "Escolha a cena na tela Transmissão."}>
        <input type="checkbox" class="switch" checked={obs.auto[t]?.on ?? false} disabled={!obs.auto[t]?.scene}
          onchange={(e) => obs.setAuto(t, { scene: obs.auto[t]?.scene ?? "", on: e.currentTarget.checked })} />
      </Row>
    {/each}
  </Card>
</div>

<style>
  .grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(420px, 1fr)); gap: 22px; align-items: start; }
  input { width: 100%; }
  .st { display: flex; align-items: center; gap: 10px; padding-top: 10px; font-size: 13px; }
  .grow { flex: 1; }
  .dot { width: 9px; height: 9px; border-radius: 50%; background: var(--dim); }
  .dot.on { background: var(--ok); }
  .dot.connecting { background: var(--warn); }
  .dot.error { background: var(--live); }
</style>
