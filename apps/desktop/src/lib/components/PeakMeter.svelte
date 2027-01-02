<script lang="ts">
  // Medidor em pé com a régua em dB e a marca do pico (tela de Som), como no OBS: a marca segura 2 s e
  // desce; chegou ao máximo (0 dB), o número de cima fica vermelho até a pessoa clicar nele.
  import { untrack } from "svelte";
  import Meter from "./Meter.svelte";

  let { level, label, dim = false }: { level: number; label: string; dim?: boolean } = $props();

  const MARKS = [-6, -12, -24, -36, -48];
  const db = (l: number) => l * 60 - 60;
  let peak = $state(0);
  let over = $state(false);
  let at = 0;

  $effect(() => {
    const l = level;
    untrack(() => {
      if (l >= peak) [peak, at] = [l, Date.now()];
      if (l >= 0.995) over = true;
    });
  });
  const held = $derived(peak > 0);
  $effect(() => {
    if (!held) return;
    const t = setInterval(() => {
      if (Date.now() - at > 2000) peak = Math.max(level, peak - 0.03);
    }, 100);
    return () => clearInterval(t);
  });
  const text = $derived(peak > 0.005 ? String(Math.round(db(peak))).replace("-", "−") : "–");
</script>

<div class="pk">
  <button class={["pk-max", { over }]} onclick={() => (over = false)}
    title={over ? "O som chegou ao máximo e pode ter estourado. Clique para limpar." : "Pico do som, em dB (0 é o máximo)"}>{over ? "MÁX" : text}</button>
  <div class="pk-in">
    <div class="pk-bar">
      <Meter tall {level} {label} {dim} />
      {#if peak > 0.005}<i class={{ hot: peak > 0.95 }} style:bottom={`calc(${peak * 100}% - 1px)`}></i>{/if}
    </div>
    <div class="pk-marks" aria-hidden="true">
      {#each MARKS as m (m)}<span style:bottom={`${((m + 60) / 60) * 100}%`}>{-m}</span>{/each}
    </div>
  </div>
</div>

<style>
  .pk { flex: none; width: 30px; height: 100%; display: flex; flex-direction: column; gap: 5px; }
  .pk-max { flex: none; height: 16px; padding: 0; border-radius: 4px; background: transparent; color: var(--mu); font-size: 10px; font-weight: 600; font-variant-numeric: tabular-nums; }
  .pk-max.over { background: var(--live); color: #fff; }
  .pk-in { flex: 1; min-height: 0; display: flex; gap: 4px; }
  .pk-bar { position: relative; width: 10px; flex: none; }
  .pk-bar > i { position: absolute; left: -2px; right: -2px; height: 2px; border-radius: 1px; background: var(--tx); }
  .pk-bar > i.hot { background: var(--live); }
  .pk-marks { position: relative; flex: 1; }
  .pk-marks span { position: absolute; left: 0; transform: translateY(50%); font-size: 9px; line-height: 1; color: var(--dim); font-variant-numeric: tabular-nums; }
</style>
