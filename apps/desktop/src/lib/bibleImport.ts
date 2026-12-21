// Escolhe um arquivo de Bíblia e importa. Aceita:
// - .sql no modelo versoes/livros/versiculos (traz várias versões de uma vez,
//   com sigla e nome do próprio arquivo);
// - .json com 66 livros (uma versão: precisa de sigla e nome).
import { api, inTauri, type ImportedBible } from "./api";

export async function pickAndImportBible(abbrev: string, name: string): Promise<ImportedBible[] | null> {
  if (!inTauri) throw new Error("No modo demonstração não dá para importar. Abra o app instalado.");
  const { open } = await import("@tauri-apps/plugin-dialog");
  const path = await open({
    multiple: false,
    filters: [{ name: "Bíblia (SQL ou JSON)", extensions: ["sql", "json"] }],
  });
  if (!path || Array.isArray(path)) return null;
  if (path.toLowerCase().endsWith(".json") && !abbrev.trim()) {
    throw new Error("Para arquivo JSON, informe a sigla da versão antes (ex.: ARA).");
  }
  return api.importBible(path, abbrev, name || abbrev);
}

export function describeImport(list: ImportedBible[]): string {
  const total = list.reduce((n, b) => n + b.verses, 0).toLocaleString("pt-BR");
  if (list.length === 1) return `${list[0].abbrev} instalada: ${total} versículos.`;
  return `${list.length} versões instaladas (${list.map((b) => b.abbrev).join(", ")}): ${total} versículos.`;
}
