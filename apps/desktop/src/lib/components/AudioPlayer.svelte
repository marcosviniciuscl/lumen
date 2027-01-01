<script lang="ts">
  // Toca a música do culto (só som). Fica na janela do operador, que é o
  // computador ligado na mesa de som; o telão não muda.
  import { live } from "../live.svelte";
  import { untrack } from "svelte";
  import { mediaUrl, playbackKey, syncVideo } from "../media";
  import { sceneMusic } from "../mixer";
  import { recovery } from "../recovery.svelte";

  const a = $derived(live.state?.live_audio ?? null);
  const p = $derived(live.state?.audio_playback ?? null);
  let el: HTMLAudioElement | undefined = $state();

  $effect(() => {
    const au = el;
    if (!au || !p) return;
    au.volume = (p.volume / 100) * (live.state ? sceneMusic(live.state) : 1);
    au.muted = p.muted;
  });
  // Só acerta a posição quando chega um comando; tocando, corrige deriva grande.
  const pbKey = $derived(playbackKey(p));
  const fileKey = $derived(a ? `${a.file}|${a.looped}` : "");
  $effect(() => {
    void pbKey;
    void fileKey;
    const au = el;
    if (!au) return;
    const pb = untrack(() => p);
    const m = untrack(() => a);
    if (!pb || !m) return;
    syncVideo(au, pb, m.looped, m.duration_ms);
    const onReady = () => syncVideo(au, pb, m.looped, m.duration_ms);
    au.addEventListener("loadedmetadata", onReady, { once: true });
    const t = pb.playing ? setInterval(() => syncVideo(au, pb, m.looped, m.duration_ms, 3000), 5000) : undefined;
    return () => {
      clearInterval(t);
      au.removeEventListener("loadedmetadata", onReady);
    };
  });
</script>

{#if a && !recovery.safe}
  {#key a.file}
    <audio bind:this={el} src={mediaUrl(a.file)} preload="auto"></audio>
  {/key}
{/if}
