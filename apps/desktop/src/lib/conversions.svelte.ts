// Vídeos sendo convertidos para H.264 (convert.rs): a Mídia mostra o andamento em cima da
// miniatura. A fila fica no programa: sair da tela Mídia não para nada.
import { api, onConversions, type Conversion } from "./api";
import { processMedia } from "./media";

class Conversions {
  list = $state<Conversion[]>([]);
  private started = false;

  init() {
    if (this.started) return;
    this.started = true;
    onConversions((l) => {
      const gone = this.list.filter((c) => c.step !== "waiting" && !l.some((x) => x.id === c.id));
      this.list = l;
      if (gone.length) void this.finish(gone.map((c) => c.id));
    });
    api.conversions().then((l) => (this.list = l)).catch(() => {});
  }

  /** O original não abria na janela e ficou sem miniatura: tira do convertido. */
  private async finish(ids: number[]) {
    const videos = await api.listMedia("videos", "").catch(() => []);
    for (const m of videos.filter((v) => ids.includes(v.id) && v.codec === "h264" && (!v.thumb || !v.duration_ms))) {
      await processMedia(m).catch(() => {});
    }
  }

  of(id: number) {
    return this.list.find((c) => c.id === id) ?? null;
  }
}

export const conversions = new Conversions();
