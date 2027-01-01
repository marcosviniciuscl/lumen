<script lang="ts">
  // Autorizar este celular com o código que aparece no computador (o mesmo do app Android).
  import { net } from "../../net";

  let { online }: { online: boolean } = $props();

  const ua = navigator.userAgent;
  const device = /iPhone/.test(ua) ? "iPhone" : /iPad|Macintosh/.test(ua) ? "iPad" : /Android/.test(ua) ? "Celular" : "Navegador";
  let pin = $state("");
  let who = $state("");
  let busy = $state(false);
  let error = $state("");

  async function pair(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    error = "";
    try {
      await net.pair(pin.trim(), who.trim() ? `${device} de ${who.trim()}` : device);
    } catch (err) {
      error = (err as Error).message;
      pin = "";
    } finally {
      busy = false;
    }
  }
</script>

<form class="rp" onsubmit={pair}>
  <img src="/logo.svg" alt="" width="72" height="72" />
  <h1>Controlar o Lumen</h1>
  <p>Digite o código que aparece no computador, em Configurações › Controle remoto.</p>
  <label>Código<input class="pin" bind:value={pin} inputmode="numeric" autocomplete="off" maxlength="4" placeholder="0000" /></label>
  <label>Seu nome (opcional)<input bind:value={who} autocomplete="given-name" maxlength="30" /></label>
  {#if error}<p class="bad" role="alert">{error}</p>{/if}
  <button disabled={!online || busy || pin.trim().length < 4}>{online ? "Entrar" : "Reconectando…"}</button>
  <small>Para abrir como um app: no Safari, toque em Compartilhar e em “Adicionar à Tela de Início”. Faça isso antes de digitar o
    código, porque o atalho pede o código de novo.</small>
</form>

<style>
  .rp { margin: auto; width: min(400px, 100%); max-height: 100%; overflow-y: auto; padding: 24px; display: flex; flex-direction: column; align-items: center; gap: 14px; text-align: center; }
  h1 { margin: 0; font-size: 24px; }
  p { margin: 0; color: var(--mu); }
  .bad { color: var(--live); }
  label { width: 100%; text-align: left; color: var(--mu); font-size: 14px; display: grid; gap: 6px; }
  input { width: 100%; height: 50px; border-radius: 12px; border: 1px solid var(--bd); background: var(--s1); padding: 0 14px; font-size: 18px; color: var(--tx); }
  input:focus { outline: none; border-color: var(--pr); }
  .pin { font-size: 28px; letter-spacing: 12px; text-align: center; font-weight: 700; }
  button { width: 100%; height: 50px; border-radius: 12px; background: var(--pr); color: #fff; font-size: 17px; }
  button:disabled { opacity: 0.45; }
  small { color: var(--dim); font-size: 13px; line-height: 1.5; }
</style>
