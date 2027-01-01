// Onde a pessoa parou na tela Bíblia e os capítulos que abriu antes. Fica no programa
// (localStorage): sair da tela ou fechar o Lumen não perde o lugar.

/** Capítulo aberto; `verse`: o último escolhido ou projetado nele. */
export type Place = { book: string; chapter: number; verse: number | null };

const KEY = "lumen-bible";
const MAX = 12;

type Saved = { last: Place | null; scroll: number; list: Place[]; followed: string };

function place(v: unknown): Place | null {
  const p = v as Partial<Place> | null;
  if (typeof p?.book !== "string" || typeof p.chapter !== "number") return null;
  return { book: p.book, chapter: p.chapter, verse: typeof p.verse === "number" ? p.verse : null };
}

function load(): Saved {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    return {
      last: place(v.last),
      scroll: Number(v.scroll) || 0,
      list: (Array.isArray(v.list) ? v.list : []).map(place).filter((p: Place | null): p is Place => !!p),
      followed: typeof v.followed === "string" ? v.followed : "",
    };
  } catch {
    return { last: null, scroll: 0, list: [], followed: "" };
  }
}

const same = (a: Place, b: Place) => a.book === b.book && a.chapter === b.chapter;
export const placeRef = (p: Place) => `${p.book} ${p.chapter}${p.verse ? `:${p.verse}` : ""}`;

class BibleHistory {
  private saved = load();
  /** Do mais novo ao mais antigo, sem repetir capítulo. */
  list = $state<Place[]>(this.saved.list);

  private save() {
    localStorage.setItem(KEY, JSON.stringify({ ...this.saved, list: $state.snapshot(this.list) }));
  }

  get last() {
    return this.saved.last;
  }
  get scroll() {
    return this.saved.scroll;
  }
  /** Capítulo no ar que a tela já mostrou ("João 3|ARC"). */
  get followed() {
    return this.saved.followed;
  }

  /** O capítulo na tela agora. */
  at(p: Place) {
    if (!this.saved.last || !same(this.saved.last, p)) this.saved.scroll = 0;
    this.saved.last = p;
    this.save();
  }

  scrolled(top: number) {
    this.saved.scroll = Math.round(top);
    this.save();
  }

  follow(key: string) {
    if (this.saved.followed === key) return;
    this.saved.followed = key;
    this.save();
  }

  /** Ficou aberto um tempo, ou foi projetado: entra no histórico. */
  note(p: Place) {
    const old = this.list.find((x) => same(x, p));
    this.list = [{ ...p, verse: p.verse ?? old?.verse ?? null }, ...this.list.filter((x) => !same(x, p))].slice(0, MAX);
    this.save();
  }

  clear() {
    this.list = [];
    this.save();
  }
}

export const bibleHistory = new BibleHistory();
