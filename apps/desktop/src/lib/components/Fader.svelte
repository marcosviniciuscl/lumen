<script lang="ts">
  // Volume em pé, como numa mesa de som. Por baixo é um controle comum (setas, Home e End); o botão
  // é desenhado por cima porque a WebView do Linux não deixa dar outra forma ao dela.
  let { value, label, color = "var(--pr)", off = false, onslide }: {
    value: number; label: string; color?: string;
    /** Apagado (no mudo). */
    off?: boolean;
    /** `done`: soltou. */
    onslide: (v: number, done: boolean) => void;
  } = $props();
</script>

<div class={["fader", { off }]} style:--p={value / 100} style:--c={color}>
  <span class="fader-track"><i></i></span>
  <input type="range" min="0" max="100" {value} aria-label={label} aria-valuetext={`${value}%`}
    oninput={(e) => onslide(+e.currentTarget.value, false)} onchange={(e) => onslide(+e.currentTarget.value, true)} />
  <span class="fader-knob"><i></i></span>
</div>

<style>
  .fader { position: relative; width: 38px; height: 100%; flex: none; }
  .fader.off { --c: var(--dim) !important; }
  .fader-track { position: absolute; inset: 0 16px; border-radius: 6px; background: var(--bg); overflow: hidden; }
  .fader-track i { position: absolute; inset: auto 0 0; height: calc(11px + var(--p) * (100% - 22px)); background: var(--c); transition: background 0.2s; }
  .fader input { -webkit-appearance: none; appearance: none; position: absolute; inset: 0; width: 100%; height: 100%; margin: 0; padding: 0;
    border: 0; background: transparent; writing-mode: vertical-lr; direction: rtl; cursor: pointer; }
  .fader input::-webkit-slider-runnable-track { background: transparent; }
  .fader input::-webkit-slider-thumb { -webkit-appearance: none; appearance: none; width: 22px; height: 22px; opacity: 0; }
  .fader-knob { position: absolute; left: 0; bottom: calc(var(--p) * (100% - 22px)); width: 38px; height: 22px; display: grid; place-items: center;
    border-radius: 7px; background: #eef0f6; box-shadow: 0 3px 10px rgba(0, 0, 0, 0.45); pointer-events: none; transition: box-shadow 0.15s; }
  .fader-knob i { width: 20px; height: 3px; border-radius: 3px; background: var(--c); transition: background 0.2s; }
  .fader:hover .fader-knob { box-shadow: 0 3px 14px rgba(0, 0, 0, 0.6); }
  .fader input:focus-visible + .fader-knob { outline: 2px solid var(--pr-l); outline-offset: 2px; }
</style>
