// Itens do culto projetados por último, do mais novo ao mais antigo, com o
// slide em que cada um parou: na tela Ao vivo, voltar à Bíblia cai no mesmo
// versículo. Fica no navegador/programa (localStorage), não no núcleo.
type Entry = { id: string; slide: number };
const KEY = "lumen-recent";

function load(): Entry[] {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    return Array.isArray(v) ? v.filter((e) => typeof e?.id === "string" && typeof e?.slide === "number") : [];
  } catch {
    return [];
  }
}

class Recent {
  list = $state<Entry[]>(load());

  /** O item foi ao ar (ou mudou de slide). */
  note(id: string | null | undefined, slide = 0) {
    if (!id) return;
    const first = this.list[0];
    if (first && first.id === id && first.slide === slide) return;
    this.list = [{ id, slide }, ...this.list.filter((e) => e.id !== id)].slice(0, 30);
    localStorage.setItem(KEY, JSON.stringify(this.list));
  }

  slideOf(id: string) {
    return this.list.find((e) => e.id === id)?.slide ?? 0;
  }
}

export const recent = new Recent();
