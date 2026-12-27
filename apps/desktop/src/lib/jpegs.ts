// Quadros JPEG que o servidor local manda pelo WebSocket (câmeras e a cópia do telão), sempre o
// mais novo: quem está lento pula quadros.

/**
 * Assiste e entrega cada quadro como endereço de imagem (`null` = a ligação caiu). Tenta de novo
 * sozinho. Devolve como parar.
 */
export function watchJpegs(url: () => Promise<string | null>, show: (src: string | null) => void): () => void {
  let ws: WebSocket | null = null;
  let stopped = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let current = "";
  const open = async () => {
    const u = await url();
    if (stopped) return;
    if (!u) {
      timer = setTimeout(open, 3000);
      return;
    }
    ws = new WebSocket(u);
    ws.binaryType = "blob";
    ws.onmessage = (e) => {
      if (stopped || !(e.data instanceof Blob) || e.data.size === 0) return;
      const old = current;
      current = URL.createObjectURL(e.data);
      show(current);
      // O quadro anterior pode ainda estar sendo desenhado.
      if (old) setTimeout(() => URL.revokeObjectURL(old), 1000);
    };
    ws.onclose = () => {
      ws = null;
      if (stopped) return;
      show(null);
      timer = setTimeout(open, 1500);
    };
  };
  void open();
  return () => {
    stopped = true;
    clearTimeout(timer);
    ws?.close();
    if (current) URL.revokeObjectURL(current);
  };
}
