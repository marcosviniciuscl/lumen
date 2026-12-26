<script lang="ts">
  // Sons do quiz pela interface: só sem libmpv (e na demonstração). Com ela, o programa toca no
  // aparelho escolhido (src-tauri/src/sound.rs). A regra de quando tocar é a mesma (QuizCues).
  import { live } from "../live.svelte";
  import { now } from "../clock";
  import { QuizCues, type Cue } from "../interactive";
  import tique from "../assets/sons/tique.wav";
  import taque from "../assets/sons/taque.wav";
  import passagem from "../assets/sons/passagem.wav";
  import plim from "../assets/sons/plim.wav";
  import fanfarra from "../assets/sons/fanfarra.wav";
  import entrou from "../assets/sons/entrou.wav";

  const FILES: Record<Cue, string> = { tick: tique, tock: taque, whoosh: passagem, ding: plim, fanfare: fanfarra, pop: entrou };
  const cues = new QuizCues();

  $effect(() => {
    const t = setInterval(() => {
      const st = live.state;
      if (!st) return;
      const due = cues.update(st.interactive, st.mode === "normal" || st.mode === "clear", now());
      const g = live.general;
      if (!due.length || !g?.quiz_sound || !g.quiz_volume) return;
      for (const c of due) {
        const a = new Audio(FILES[c]);
        // A libmpv usa volume cúbico: assim os dois lados soam iguais.
        a.volume = Math.min(1, (g.quiz_volume / 100) ** 3);
        a.play().catch(() => {});
      }
    }, 100);
    return () => clearInterval(t);
  });
</script>
