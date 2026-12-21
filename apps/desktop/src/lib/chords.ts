// Cifras: espelho de crates/lumen-core/src/chords.rs e song.rs (letra em
// slides). Usado pelo modo demonstração e pela prévia do editor de música.
// Mudou lá, mude aqui.
import type { ChordRow, Slide } from "./api";

const SHARPS = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
const FLATS = ["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"];
const BASE: Record<string, number> = { C: 0, D: 2, E: 4, F: 5, G: 7, A: 9, B: 11 };
const SUFFIXES = ["maj", "min", "dim", "aug", "sus", "add", "m", "M", "º", "°", "ø", "+", "-", "(", ")", "#", "b", ",", "/"];

/** Nota no começo do texto: [semitom, caracteres lidos]. */
function note(s: string): [number, number] | null {
  const base = BASE[s[0]];
  if (base === undefined) return null;
  if (s[1] === "#") return [(base + 1) % 12, 2];
  if (s[1] === "b") return [(base + 11) % 12, 2];
  return [base, 1];
}

export function isChord(s: string): boolean {
  const n = note(s);
  if (!n) return false;
  let i = n[1];
  while (i < s.length) {
    const rest = s.slice(i);
    if (/[0-9]/.test(s[i])) { i++; continue; }
    if (rest[0] === "/") {
      const b = note(rest.slice(1));
      if (b) { i += 1 + b[1]; continue; }
    }
    const p = SUFFIXES.find((x) => rest.startsWith(x));
    if (!p) return false;
    i += p.length;
  }
  return true;
}

function isDecoration(raw: string): boolean {
  const t = raw.replace(/^\(+|\)+$/g, "");
  return !t || /^[|%\-/.~*]+$/.test(t) || /^n\.?c\.?$/i.test(t) || (t.length <= 3 && /^[xX]\d+$|^\d+[xX]$/.test(t));
}

const chordToken = (t: string) => isChord(t) || isChord(t.replace(/^\(+/, "").replace(/\)+$/, ""));

export function isChordLine(line: string): boolean {
  let l = line;
  const m = line.trimStart().match(/^\[([^\[\]]*)\](.*)$/);
  if (m) l = m[2];
  const tokens = l.split(/\s+/).filter(Boolean);
  if (tokens[0]?.endsWith(":")) tokens.shift();
  let chords = 0;
  for (const t of tokens) {
    if (chordToken(t)) chords++;
    else if (!isDecoration(t)) return false;
  }
  return chords > 0;
}

export function isTabLine(line: string): boolean {
  const t = line.trim();
  const at = t.indexOf("|");
  if (at < 0) return false;
  const head = t.slice(0, at);
  const body = t.slice(at + 1);
  return head.length <= 2 && /^[A-Za-z#]*$/.test(head) && body.length >= 4 && (body.match(/-/g)?.length ?? 0) * 2 >= body.length;
}

function place(chords: [number, string][]): string {
  let out = "";
  let col = 0;
  for (const [at0, c] of chords) {
    const at = out ? Math.max(at0, col + 1) : at0;
    out += " ".repeat(at - col) + c;
    col = at + [...c].length;
  }
  return out;
}

export function splitInline(line: string): ChordRow | null {
  if (!line.includes("[")) return null;
  let text = "";
  const chords: [number, string][] = [];
  let rest = line;
  for (;;) {
    const open = rest.indexOf("[");
    if (open < 0) break;
    const close = rest.indexOf("]", open);
    if (close < 0) break;
    const inner = rest.slice(open + 1, close).trim();
    text += rest.slice(0, open);
    if (isChord(inner)) chords.push([[...text].length, inner]);
    else text += rest.slice(open, close + 1);
    rest = rest.slice(close + 1);
  }
  text += rest;
  return chords.length ? { chords: place(chords), text: text.trimEnd() } : null;
}

export const keyRoot = (key: string) => note(key.trim())?.[0] ?? null;

export function semitones(from: string, to: string): number {
  const a = keyRoot(from);
  const b = keyRoot(to);
  return a === null || b === null ? 0 : (((b - a) % 12) + 12) % 12;
}

export function usesFlats(key: string): boolean {
  const k = key.trim();
  const n = note(k);
  if (!n) return false;
  if (k[1] === "b") return true;
  if (k[1] === "#") return false;
  const rest = k.slice(n[1]);
  return rest.startsWith("m") && !rest.startsWith("maj") ? [0, 2, 5, 7].includes(n[0]) : n[0] === 5;
}

const nameOf = (n: number, flats: boolean) => (flats ? FLATS : SHARPS)[((n % 12) + 12) % 12];

export function transposeChord(chord: string, semis: number, flats: boolean): string {
  const o = chord.length - chord.replace(/^\(+/, "").length;
  const c = chord.length - chord.replace(/\)+$/, "").length;
  let [open, inner, close] = ["", chord, ""];
  if (o && c && isChord(chord.slice(o, chord.length - c))) [open, inner, close] = [chord.slice(0, o), chord.slice(o, chord.length - c), chord.slice(chord.length - c)];
  const n = note(inner);
  if (!n) return chord;
  let out = open + nameOf(n[0] + semis, flats);
  const rest = inner.slice(n[1]);
  const p = rest.lastIndexOf("/");
  const bass = p >= 0 ? note(rest.slice(p + 1)) : null;
  out += bass ? rest.slice(0, p + 1) + nameOf(bass[0] + semis, flats) + rest.slice(p + 1 + bass[1]) : rest;
  return out + close;
}

export function transposeLine(line: string, semis: number, flats: boolean): string {
  if (((semis % 12) + 12) % 12 === 0) return line;
  const tokens: [number, string][] = [];
  const re = /\S+/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(line))) tokens.push([[...line.slice(0, m.index)].length, m[0]]);
  return place(tokens.map(([at, t]) => [at, chordToken(t) ? transposeChord(t, semis, flats) : t]));
}

export function transposeRows(rows: ChordRow[], semis: number, flats: boolean): ChordRow[] {
  return rows.map((r) => ({ chords: isTabLine(r.chords) ? r.chords : transposeLine(r.chords, semis, flats), text: r.text }));
}

export function guessKey(rows: ChordRow[]): string | null {
  for (const r of rows) {
    if (isTabLine(r.chords)) continue;
    const t = r.chords.split(/\s+/).find((x) => x && chordToken(x));
    if (!t) continue;
    const c = t.replace(/^\(+|\)+$/g, "");
    const n = note(c)!;
    const rest = c.slice(n[1]);
    return c.slice(0, n[1]) + (rest.startsWith("m") && !rest.startsWith("maj") ? "m" : "");
  }
  return null;
}

/** Letra (com ou sem cifra) em slides, como `song::to_slides`. */
export function songSlides(lyrics: string, maxLines: number, withChords = true): Slide[] {
  const max = Math.max(1, maxLines || Infinity);
  const slides: Slide[] = [];
  let label = "";
  let block: { text: string; rows: ChordRow[] }[] = [];
  let above: string | null = null;
  let pre: ChordRow[] = [];
  const inst = (l: string): ChordRow => ({ chords: l.trim(), text: "" });
  const flush = () => {
    if (!block.length) return;
    const size = Math.ceil(block.length / Math.ceil(block.length / max));
    for (let i = 0; i < block.length; i += size) {
      const chunk = block.slice(i, i + size);
      const slide: Slide = { label: label || "Slide", text: chunk.map((l) => l.text).join("\n") };
      const rows = chunk.flatMap((l) => l.rows);
      if (rows.some((r) => r.chords.trim())) slide.chords = rows;
      slides.push(slide);
    }
    block = [];
  };
  const align = (chords: string, lyric: string): ChordRow => {
    const indent = (s: string) => s.length - s.trimStart().length;
    const cut = Math.min(indent(chords), indent(lyric));
    return { chords: chords.slice(cut).trimEnd(), text: lyric.slice(cut).trimEnd() };
  };
  for (const raw of lyrics.split("\n")) {
    const line = raw.trim();
    if (withChords && (isChordLine(line) || isTabLine(line))) {
      if (above !== null) pre.push(inst(above));
      above = raw.trimEnd();
      continue;
    }
    const sec = line.match(/^\[([^\[\]]*)\]$/);
    if (sec || !line) {
      if (above !== null) { pre.push(inst(above)); above = null; }
      flush();
      if (sec) label = sec[1].trim();
      continue;
    }
    const rows = pre;
    pre = [];
    const inline = withChords ? splitInline(raw.trimEnd()) : null;
    let text: string;
    if (inline) {
      if (above !== null) rows.push(inst(above));
      text = inline.text.trim();
      rows.push(inline);
    } else if (above !== null) {
      rows.push(align(above, raw));
      text = line;
    } else {
      rows.push({ chords: "", text: line });
      text = line;
    }
    above = null;
    if (!text) { pre.push(...rows); continue; }
    block.push({ text, rows });
  }
  if (above !== null) pre.push(inst(above));
  flush();
  const last = slides[slides.length - 1];
  if (pre.some((r) => r.chords) && last) {
    last.chords ??= last.text.split("\n").map((t) => ({ chords: "", text: t }));
    last.chords.push(...pre);
  }
  return slides;
}

/** Os 12 tons no mesmo modo do original ("Bm" → Cm, C#m, Dm…), com a grafia mais comum. */
export function keysLike(key: string): string[] {
  const minor = /^[A-G][#b]?m(?!aj)/.test(key.trim());
  const roots = minor ? ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "Bb", "B"] : ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
  return roots.map((r) => r + (minor ? "m" : ""));
}

/** Tom `semis` semitons acima (−1 = meio tom abaixo), no mesmo modo. */
export function stepKey(key: string, semis: number): string {
  const root = keyRoot(key);
  if (root === null) return key;
  const list = keysLike(key);
  return list[(((root + semis) % 12) + 12) % 12];
}
