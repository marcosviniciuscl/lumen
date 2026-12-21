<script lang="ts">
  // Atalhos e MIDI: teclas do teclado e controles MIDI (pedaleira, teclado
  // musical, mesa de som) para passar slides e mudar o telão.
  import { onMount } from "svelte";
  import { live } from "../../live.svelte";
  import { ACTIONS, comboOf, keyLabel, keysFor, midi, midiLabel, type ActionId } from "../../controls.svelte";
  import Card from "./Card.svelte";
  import PageHead from "./PageHead.svelte";
  import Row from "./Row.svelte";

  const g = $derived(live.general!);
  const c = $derived(g.controls);
  let recording = $state<ActionId | null>(null);

  onMount(() => {
    void midi.start();
    return () => (midi.learning = null);
  });

  function setKeys(id: ActionId, keys: string[] | null) {
    const next = { ...c.keys };
    if (keys === null) delete next[id];
    else next[id] = keys.join(",");
    g.controls = { ...c, keys: next };
  }

  /** Grava a próxima tecla para a ação (Esc cancela, Apagar tira a tecla). */
  function capture(id: ActionId, e: KeyboardEvent) {
    e.preventDefault();
    e.stopPropagation();
    if (e.key === "Escape") return void (recording = null);
    if (e.key === "Backspace" || e.key === "Delete") {
      setKeys(id, []);
      return void (recording = null);
    }
    const combo = comboOf(e);
    if (!combo) return;
    // A mesma tecla sai de outra ação (uma tecla, uma ação).
    const next = { ...c.keys };
    for (const a of ACTIONS) {
      if (a.id === id) continue;
      const ks = keysFor(a.id, c);
      if (ks.includes(combo)) next[a.id] = ks.filter((k) => k !== combo).join(",");
    }
    next[id] = combo;
    g.controls = { ...c, keys: next };
    recording = null;
  }

  const isDefault = (id: ActionId) => c.keys[id] === undefined;
  const midiFor = (id: ActionId) => c.midi.filter((b) => b.action === id);
  function unbindMidi(id: ActionId) {
    g.controls = { ...c, midi: c.midi.filter((b) => b.action !== id) };
  }
</script>

<PageHead title="Atalhos e MIDI" sub="Teclas e controles MIDI (pedaleira, teclado musical, mesa de som) para passar slides sem tirar os olhos do culto.">
  {#snippet actions()}<button onclick={() => (g.controls = { ...c, keys: {}, midi: [] })}>Restaurar padrões</button>{/snippet}
</PageHead>

<div class="cols">
  <Card title="Atalhos de teclado" sub="Clique na tecla e aperte a nova. Esc cancela; Apagar deixa a ação sem tecla."
    onrestore={() => (g.controls = { ...c, keys: {} })}>
    <div id="cfg-atalhos-de-teclado"></div>
    {#each ACTIONS as a}
      <Row label={a.label} changed={!isDefault(a.id)}>
        {#if recording === a.id}
          <button class="key rec" data-keycapture="1" onkeydown={(e) => capture(a.id, e)} onblur={() => (recording = null)}
            {@attach (el) => el.focus()}>Aperte a tecla…</button>
        {:else}
          <button class="key" onclick={() => (recording = a.id)}>
            {#each keysFor(a.id, c) as k}<kbd>{keyLabel(k)}</kbd>{:else}<span class="muted">sem tecla</span>{/each}
          </button>
        {/if}
      </Row>
    {/each}
  </Card>

  <Card title="Controle MIDI" sub="Clique em “Aprender” e aperte o botão ou pedal do controle." onrestore={() => (g.controls = { ...c, midi: [] })}>
    <div id="cfg-controle-midi"></div>
    {#if !midi.available}
      <p class="muted small">Este sistema não deu acesso ao MIDI. No Linux, o aparelho precisa aparecer em /dev/snd (USB-MIDI comum
        aparece sozinho).</p>
    {:else}
      <Row label="Aparelho" hint={midi.devices.length ? midi.devices.join(", ") : "Nenhum aparelho MIDI ligado agora."}>
        <select value={c.midi_device ?? ""} onchange={(e) => (g.controls = { ...c, midi_device: e.currentTarget.value || null })}>
          <option value="">Todos</option>
          {#each midi.devices as d}<option value={d}>{d}</option>{/each}
          {#if c.midi_device && !midi.devices.includes(c.midi_device)}<option value={c.midi_device}>{c.midi_device} (desligado)</option>{/if}
        </select>
      </Row>
      {#if midi.lastMessage}
        <p class="last">Último sinal: <b>{midiLabel(midi.lastMessage.message)}</b> de {midi.lastMessage.device}</p>
      {/if}
    {/if}
    {#each ACTIONS as a}
      <Row label={a.label} changed={midiFor(a.id).length > 0}>
        {#each midiFor(a.id) as b}<span class="midi">{midiLabel(b.message)}</span>{/each}
        {#if midi.learning === a.id}
          <button class="primary sm" onclick={() => (midi.learning = null)}>Esperando… (cancelar)</button>
        {:else}
          <button class="sm" disabled={!midi.available} onclick={() => (midi.learning = a.id)}>Aprender</button>
        {/if}
        {#if midiFor(a.id).length}<button class="ghost sm" onclick={() => unbindMidi(a.id)}>Tirar</button>{/if}
      </Row>
    {/each}
  </Card>
</div>

<style>
  .cols { display: grid; grid-template-columns: repeat(auto-fit, minmax(440px, 1fr)); gap: 22px; align-items: start; }
  .key { height: 34px; min-width: 150px; padding: 0 10px; background: var(--bg); gap: 6px; justify-content: flex-end; }
  .key.rec { background: color-mix(in srgb, var(--pr) 22%, var(--bg)); color: var(--pr-l); outline: 2px solid var(--pr); }
  kbd { background: var(--s3); color: var(--tx); border-radius: 6px; padding: 3px 8px; font: 600 12px inherit; }
  .sm { height: 30px; font-size: 12px; padding: 0 12px; }
  .midi { font-size: 12px; color: var(--pr-l); background: color-mix(in srgb, var(--pr) 16%, transparent); padding: 4px 10px; border-radius: 999px; }
  .small { font-size: 12px; line-height: 1.5; }
  .last { font-size: 12px; color: var(--mu); margin: 0 0 6px; }
</style>
