// Apresentações (PowerPoint, PDF) ficam em Mídia › Apresentações. A conversão é feita no
// núcleo (crates/lumen-core/src/present.rs); o celular também envia (POST /upload/presentation).

export const PRESENTATION_EXTS = ["pptx", "ppt", "pps", "ppsx", "odp", "key", "pdf"];

export const isPresentation = (path: string) => PRESENTATION_EXTS.includes(path.split(".").pop()?.toLowerCase() ?? "");

/** Arquivo solto numa outra aba da Mídia: a aba Apresentações abre e converte. */
export const presInbox = $state<{ path: string | null }>({ path: null });

/** Escolhe um arquivo de apresentação (só no programa instalado). */
export async function pickPresentation(): Promise<string | null> {
  const { open } = await import("@tauri-apps/plugin-dialog");
  const p = await open({ multiple: false, filters: [{ name: "Apresentações (PowerPoint, PDF)", extensions: PRESENTATION_EXTS }] });
  return typeof p === "string" ? p : null;
}
