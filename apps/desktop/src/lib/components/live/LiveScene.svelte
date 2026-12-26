<script lang="ts">
  // Cena no ar que não mostra a projeção (só a câmera, o logo…): o telão mostra a cena e o que
  // foi projetado fica guardado. Não tem prancha: segue os cartões "Câmera" (imagem e botões para
  // trocar) e "Tela preta" (voltar para o que estava) da 16d.
  import { live } from "../../live.svelte";
  import { projectionScene, type SceneCover } from "../../onair";
  import SceneRender from "../SceneRender.svelte";

  let { cover, back }: { cover: SceneCover; back: string } = $props();

  const s = $derived(live.state!);
  const proj = $derived(projectionScene(s));
  const go = (scene: string) => live.send({ type: "scene_program", output: cover.output, scene });
</script>

<div class="ls">
  <div class="ls-feed">
    <div class="ls-box">
      <SceneRender scene={cover.scene} cfg={cover.cfg} motion audible={false} />
      <span class="ls-tag">● Ao vivo</span>
    </div>
  </div>
  {#if s.scene_set.scenes.length > 1}
    <div class="ls-list">
      {#each s.scene_set.scenes as sc (sc.id)}
        <button class={{ on: sc.id === cover.scene.id }} onclick={() => sc.id !== cover.scene.id && go(sc.id)}>{sc.name}</button>
      {/each}
    </div>
  {/if}
  {#if back && proj}
    <button class="primary ls-back" onclick={() => go(proj.id)}>Voltar para {back}</button>
    <p class="ls-note">Põe no ar a cena {proj.name}. {back[0].toUpperCase() + back.slice(1)} continua no ar por baixo e aparece em qualquer cena com a projeção.</p>
  {/if}
</div>

<style>
  .ls { flex: 1; min-height: 0; display: flex; flex-direction: column; gap: 14px; background: var(--s1); border-radius: 12px; padding: 18px; }
  /* A cena é 16:9: cabe inteira na altura que sobra. */
  .ls-feed { flex: 1; min-height: 120px; display: grid; place-items: center; container-type: size; }
  .ls-box { position: relative; width: min(100%, calc(100cqh * 16 / 9)); border-radius: 10px; overflow: hidden; }
  .ls-tag { position: absolute; top: 12px; left: 12px; padding: 4px 9px; border-radius: 6px; background: var(--live); color: #fff;
    font-size: 11px; font-weight: 700; text-transform: uppercase; }
  .ls-list { display: flex; flex-wrap: wrap; gap: 8px; flex-shrink: 0; }
  .ls-list button { height: 30px; min-width: 150px; padding: 0 14px; border-radius: 999px; font-size: 12px; color: var(--mu); }
  .ls-list button.on { color: var(--ok); background: color-mix(in srgb, var(--ok) 14%, transparent); box-shadow: inset 0 0 0 1px var(--ok); }
  .ls-back { height: 48px; font-size: 15px; flex-shrink: 0; }
  .ls-note { margin: -6px 0 0; font-size: 12px; color: var(--dim); }
</style>
