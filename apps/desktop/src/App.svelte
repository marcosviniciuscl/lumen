<script lang="ts">
  import { onMount, tick } from "svelte";
  import { appReady } from "./lib/splash";
  import { live } from "./lib/live.svelte";
  import { applyTheme } from "./lib/theme";
  import Operator from "./lib/components/Operator.svelte";
  import ContextMenu from "./lib/components/ContextMenu.svelte";
  import Output from "./lib/components/Output.svelte";
  import Identify from "./lib/components/Identify.svelte";
  import NetPicker from "./lib/components/NetPicker.svelte";
  import Remote from "./lib/components/remote/Remote.svelte";
  import { isRemotePage } from "./lib/net";
  import { api, inNet, inTauri } from "./lib/api";
  import { installDebug, setDebug } from "./lib/debug";
  import { initRecovery } from "./lib/recovery.svelte";

  // A mesma aplicação web serve a janela do operador e as de saída:
  // #/output (telão principal), #/output/<id> (outras telas), #/identify/<n>.
  // O caminho /controle é o controle pelo navegador do celular (iPhone).
  const hash = location.hash;
  // Tela pela rede sem escolher qual: página de escolha.
  const picker = inNet && !isRemotePage && !hash.startsWith("#/output");
  const isOutput = hash.startsWith("#/output") || picker;
  const outputId = hash.match(/^#\/output\/([^/?]+)/)?.[1] ?? "main";
  const identify = hash.match(/^#\/identify\/(\d+)(?:\?name=(.*))?/);

  // Modo leve: desliga as animações da interface inteira.
  $effect(() => {
    document.documentElement.classList.toggle("no-anim", !live.perf.ui_animations);
  });

  // Tema do operador (o telão fica sempre como no projetor).
  $effect(() => {
    if (!isOutput && !isRemotePage && live.general) applyTheme(live.general.theme);
  });

  // Erros da tela vão para o lumen.log; o modo de depuração anota também as ações.
  installDebug(inTauri ? api.uiLog : null);
  $effect(() => setDebug(!!live.general?.debug_mode));

  onMount(() => {
    if (identify || picker) return;
    // A janela do operador aparece quando a tela estiver desenhada (se travar,
    // o Rust a mostra depois de um tempo).
    initRecovery()
      .then(() => live.init())
      .then(() => tick())
      .catch((e) => live.showError(String(e)))
      .finally(appReady);
  });
</script>

{#if identify}
  <Identify n={identify[1]} name={decodeURIComponent(identify[2] ?? "")} />
{:else if isRemotePage}
  <Remote />
{:else if picker}
  <NetPicker />
{:else if isOutput}
  <Output id={outputId} />
{:else}
  <Operator />
  <ContextMenu />
{/if}
