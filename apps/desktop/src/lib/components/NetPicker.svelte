<script lang="ts">
  // Página inicial de uma tela pela rede (http://<computador>:7070): escolher
  // qual tela este aparelho vai ser. Botões grandes, para controle de TV.
  import { onMount } from "svelte";
  import { api, type OutputConfig } from "../api";
  import { net } from "../net";
  import { roleLabel } from "../screens.svelte";

  let list = $state<OutputConfig[]>([]);
  let online = $state(false);
  let name = $state("");
  let first: HTMLButtonElement | undefined = $state();

  onMount(() => {
    net.on("status", (v) => (online = v));
    net.on("outputs", (l) => {
      list = l;
      name = net.general?.computer_name || net.name;
    });
    api.getOutputs().then((l) => (list = l));
  });
  // Rede primeiro: é para isso que o aparelho veio aqui.
  const sorted = $derived([...list].sort((a, b) => Number(b.network) - Number(a.network)));
  $effect(() => {
    if (sorted.length) first?.focus();
  });

  function choose(id: string) {
    location.hash = `#/output/${id}`;
    location.reload();
  }
</script>

<main>
  <div class="box">
    <div class="logo"></div>
    <h1>Lumen</h1>
    <p>{online ? `Conectado a ${name || "Lumen"}. Escolha o que esta tela vai mostrar:` : "Conectando ao Lumen…"}</p>
    <div class="list">
      {#each sorted as o, i (o.id)}
        {#if i === 0}
          <button bind:this={first} onclick={() => choose(o.id)}>
            <strong>{o.name}</strong><span>{roleLabel[o.role]}{o.network ? " · rede" : ""}</span>
          </button>
        {:else}
          <button onclick={() => choose(o.id)}>
            <strong>{o.name}</strong><span>{roleLabel[o.role]}{o.network ? " · rede" : ""}</span>
          </button>
        {/if}
      {/each}
    </div>
    <a href="/controle">Controlar o Lumen por este celular</a>
    <small>Dica: no Lumen, em <b>Telas › TV / Navegador</b>, cada tela tem um endereço direto e um QR code.</small>
  </div>
</main>

<style>
  main { min-height: 100vh; display: grid; place-items: center; background: #0b0d12; color: #fff;
    font-family: "Inter", system-ui, sans-serif; padding: 24px; box-sizing: border-box; }
  .box { width: min(640px, 100%); display: flex; flex-direction: column; align-items: center; gap: 14px; text-align: center; }
  .logo { width: 64px; height: 64px; border-radius: 18px; background: linear-gradient(135deg, #9b7bff, #5b3fe0); }
  h1 { margin: 0; font-size: 32px; }
  p { margin: 0; color: #b8bdcc; font-size: 18px; }
  .list { width: 100%; display: flex; flex-direction: column; gap: 10px; margin-top: 10px; }
  button { display: flex; justify-content: space-between; align-items: center; gap: 16px; padding: 20px 24px;
    border-radius: 14px; border: 2px solid #252a36; background: #161a23; color: #fff; font: inherit; font-size: 20px; cursor: pointer; }
  button:hover, button:focus { border-color: #7c5cff; outline: none; background: #1d1a33; }
  button span { color: #9aa0b2; font-size: 15px; }
  a { color: #a08bff; font-size: 17px; font-weight: 600; padding: 10px; }
  small { color: #6f7587; font-size: 13px; margin-top: 10px; }
</style>
