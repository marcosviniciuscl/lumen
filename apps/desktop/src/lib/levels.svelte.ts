// Medidores de som. Só mede enquanto alguma tela os mostra (`watch` num $effect).
import { api } from "./api";
import type { ComputerInfo } from "./mixer";

class Levels {
  video = $state(0);
  music = $state(0);
  quiz = $state(0);
  browser = $state(0);
  preview = $state(0);
  /** Os programas do computador; só com alguém em `watchComputer`. */
  computer = $state<ComputerInfo>({ supported: false, on: false, programs: [], follows: [] });
  private computerViewers = 0;
  private viewers = 0;
  private timer: ReturnType<typeof setInterval> | undefined;

  /** Devolve a função que para de olhar. */
  watch = () => {
    if (this.viewers++ === 0) this.timer = setInterval(() => void this.read(), 90);
    return () => {
      if (--this.viewers > 0) return;
      clearInterval(this.timer);
      this.show([0, 0, 0, 0, 0]);
    };
  };

  watchComputer = () => {
    this.computerViewers++;
    return () => void this.computerViewers--;
  };

  private async read() {
    if (document.hidden) return;
    try {
      const l = await api.soundLevels();
      if (this.computerViewers > 0) this.computer = await api.soundPrograms();
      if (this.viewers > 0) this.show(l);
    } catch {
      // sem o programa (ou de saída): fica como está
    }
  }

  private show(l: number[]) {
    // Sobe na hora e desce aos poucos, como numa mesa de som.
    const fall = (old: number, now: number) => (now >= old ? now : Math.max(now, old - 0.06));
    this.video = fall(this.video, l[0]);
    this.music = fall(this.music, l[1]);
    this.quiz = fall(this.quiz, l[2]);
    this.browser = fall(this.browser, l[3]);
    this.preview = fall(this.preview, l[4]);
  }
}

export const levels = new Levels();
