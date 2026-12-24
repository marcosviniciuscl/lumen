// Tipo de cada fonte (câmera) pelo id. As deste computador começam com
// "pc-": câmera (`pc-<aparelho>`), tela (`pc-tela-<n>`), janela
// (`pc-janela-<programa>`) e navegador embutido (`pc-web-<id>`). As outras são
// celulares com o app Lumen.

export type SourceKind = "phone" | "pc" | "screen" | "window" | "browser";

export function sourceKind(id: string): SourceKind {
  if (id.startsWith("pc-tela-")) return "screen";
  if (id.startsWith("pc-janela-")) return "window";
  if (id.startsWith("pc-web-")) return "browser";
  if (id.startsWith("pc-")) return "pc";
  return "phone";
}

/** Subtítulo do cartão da fonte (Cenas). */
export const SOURCE_DETAIL: Record<SourceKind, string> = {
  phone: "App Lumen · celular",
  pc: "Câmera deste computador",
  screen: "Tela deste computador",
  window: "Janela deste computador",
  browser: "Navegador embutido",
};

/** Etiqueta no Ao vivo. */
export const SOURCE_TAG: Record<SourceKind, string> = {
  phone: "Câmera",
  pc: "Câmera",
  screen: "Tela",
  window: "Janela",
  browser: "Navegador",
};

/** Id da página do navegador embutido de uma câmera (ou null). */
export const browserIdOf = (cameraId: string) => (cameraId.startsWith("pc-web-") ? cameraId.slice(7) : null);

/** Endereço sem "https://" e "www.", para mostrar. */
export const shortUrl = (url: string) => url.replace(/^[a-z]+:\/\//i, "").replace(/^www\./, "").replace(/\/$/, "");
