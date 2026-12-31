// Versículo comprido em partes: espelho de `split_verse` (bible.rs) e `verse_chars` (style.rs).
import type { TextStyle } from "./api";
import { TEXT_MAX_PX } from "./settings";

export const MAX_PARTS = 3;

export const verseChars = (t: TextStyle) =>
  t.bible_max_lines ? Math.floor((1600 / (TEXT_MAX_PX[t.size] * 0.56)) * t.bible_max_lines) : Infinity;

export function splitVerse(text: string, max: number): string[] {
  const chars = [...text.trim()];
  const parts = Math.min(MAX_PARTS, Math.max(1, Math.ceil(chars.length / Math.max(1, max))));
  const piece = chars.length / parts;
  const out: string[] = [];
  let from = 0;
  for (let k = 1; k < parts; k++) {
    let cut = -1;
    let best = Infinity;
    for (let i = from + 1; i < chars.length; i++) {
      if (!/\s/.test(chars[i])) continue;
      const bonus = /[.;:!?]/.test(chars[i - 1]) ? 0.3 : chars[i - 1] === "," ? 0.2 : 0;
      const cost = Math.abs(i - piece * k) - bonus * piece;
      if (cost < best) [best, cut] = [cost, i];
    }
    if (cut < 0) break;
    out.push(chars.slice(from, cut).join("").trim());
    from = cut + 1;
  }
  out.push(chars.slice(from).join("").trim());
  const kept = out.filter(Boolean);
  return kept.length ? kept : [""];
}
