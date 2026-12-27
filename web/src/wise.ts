// What a table says by itself: which numbers belong together and which is the best, which column is a difference, which cells say
// nothing, and which row is one's own. Only tables of the compact way are read like this. Mirrors src/wise.rs.
import { number } from "./chart.ts";
import { side, tint } from "./table.ts";

export interface Wise {
  quiet: boolean[][];
  best: boolean[][];
  /** Columns of plain amounts, not of years or post codes: long numbers get their signs there. */
  counts: boolean[];
  right: boolean[];
  /** A column of differences: the largest of them, and whether some are below zero and some above it. */
  bars: ([most: number, below: boolean, above: boolean] | null)[];
  own_rows: boolean[];
  own_column: number;
  /** Short words, a job for each column: tinted cells and no lines. */
  tiles: boolean;
}
const NOTHING = ["none", "not told", "not known", "unknown", "n/a", "na", "-", "\u2013", "\u2014", "?", "nothing", "no data", "not given", "not measured", "not tested", "not stated", "no", "tbd"];
const plain = (cell: string) => tint(cell)[0].trim().replace(/^\*+|\*+$/g, "");
export const isQuiet = (cell: string) => { const w = plain(cell).toLowerCase(); return !w || NOTHING.includes(w); };
export function value(cell: string): number | null {
  const w = plain(cell).replaceAll("\u2212", "-"), r = number(w.replace(/^[+-]+/, ""), false);
  return r ? r.v * (w.startsWith("-") ? -1 : 1) : null;
}
const isOwn = (cell: string) => { const w = plain(cell).toLowerCase(); return w.includes("(ours)") || w.includes("(our ") || ["ours", "us", "we"].includes(w) || /^(ours[ ,]|our )/.test(w); };
/** Whether more is better (1), less is (-1), or nobody said. */
export function aim(words: string): number {
  const w = words.toLowerCase(), says = (...a: string[]) => a.some((a) => w.includes(a));
  return says("higher is better", "more is better", "bigger is better", "larger is better", "higher the better", "higher = better", "\u2191") ? 1 : says("lower is better", "less is better", "smaller is better", "lower the better", "lower = better", "\u2193") ? -1 : 0;
}

/** Numbers that are names. */
function isCode(head: string): boolean {
  const w = plain(head).toLowerCase(), words = w.split(/[ -]/);
  return ["zip", "code", "post", "id", "no.", "nr", "number", "phone", "year", "port", "account"].some((n) => words.includes(n)) || w.includes("postcode") || w.includes("plz");
}

export function wiseOf(name: string, rows: string[][]): Wise {
  const n = rows.length, m = rows[0]?.length ?? 0, columns = [...Array(m).keys()];
  const w: Wise = {
    quiet: rows.map((r, k) => r.map((c) => k > 0 && isQuiet(c))), best: rows.map((r) => r.map(() => false)), right: columns.map(() => false), counts: columns.map(() => false), bars: columns.map(() => null),
    own_rows: rows.map((r, k) => k > 0 && isOwn(r[0] ?? "")), own_column: -1, tiles: false,
  };
  if (n < 2 || m < 2) return w;
  const body = columns.map((c) => rows.slice(1).map((r) => r[c]!).filter((c) => !isQuiet(c))), numbers = columns.map(() => false);
  for (let c = 1; c < m; c++) {
    const all = body[c]!, real = all.map(value), known = real.filter((v): v is number => v !== null);
    w.right[c] = all.length > 0 && all.filter((t) => /^[+\-\u2212~<>$\u20ac\u00a3 ]*\d/.test(plain(t))).length * 10 >= all.length * 7 && known.length * 2 >= all.length;
    numbers[c] = all.length > 0 && known.length * 10 >= all.length * 7;
    w.counts[c] = numbers[c]! && !isCode(rows[0]![c]!);
    // Whole phrases that only begin with a number are words.
    if (w.right[c] && all.reduce((a, t) => a + [...plain(t)].length, 0) > all.length * 15) w.right[c] = false;
    const signed = (t: string) => /^[+\-\u2212]/.test(plain(t));
    if (numbers[c] && all.filter(signed).length >= 2 && all.every((t, k) => signed(t) || real[k] === 0)) w.bars[c] = [known.reduce((a, v) => Math.max(a, Math.abs(v)), 0), known.some((v) => v < 0), known.some((v) => v > 0)];
  }
  w.own_column = columns.findIndex((c) => c > 0 && !w.bars[c] && isOwn(rows[0]![c]!));
  // Which numbers are of one kind: those of a row, or those of a column? The ones that lie closer together.
  const kinds = columns.filter((c) => numbers[c] && !w.bars[c]), at = (r: number, c: number) => value(rows[r]![c]!), lines = [...Array(n).keys()].slice(1), there = (v: number | null): v is number => v !== null;
  const spread = (v: number[]) => (v.length < 2 ? null : ((Math.max(...v) - Math.min(...v)) / Math.max(v.reduce((a, x) => a + Math.abs(x), 0), 1e-9)) * v.length);
  const mean = (v: (number | null)[]) => { const t = v.filter(there); return t.length ? t.reduce((a, x) => a + x, 0) / t.length : Infinity; };
  const down = mean(kinds.map((c) => spread(lines.map((r) => at(r, c)).filter(there)))), across = mean(lines.map((r) => spread(kinds.map((c) => at(r, c)).filter(there)))), whole = aim(name);
  const mark = (cells: [number, number][], way: number) => {
    const all = cells.filter(([r, c]) => !isQuiet(rows[r]![c]!)).map(([r, c]) => [r, c, at(r, c)] as const).filter((a) => a[2] !== null) as [number, number, number][];
    if (!way || all.length < 2) return;
    const top = Math.max(...all.map((a) => a[2] * way));
    for (const [r, c, v] of all) if (Math.abs(v * way - top) < 1e-9) w.best[r]![c] = true;
  };
  if (across * 2 < down && kinds.length > 1) for (const r of lines) mark(kinds.map((c) => [r, c]), whole);
  else for (const c of kinds) mark(lines.map((r) => [r, c]), aim(rows[0]![c]!) || whole);
  const letters = columns.slice(1).flatMap((c) => body[c]!.map((t) => [...plain(t)].length));
  w.tiles = m > 3 && n > 2 && !numbers.some(Boolean) && !w.right.some(Boolean) && letters.length > 0 && letters.reduce((a, b) => a + b, 0) <= letters.length * 26 && rows[0]!.slice(1).every((h) => plain(h)) && !rows.some((r) => r.some((c) => side(c) === "right"));
  return w;
}
/** `3 encoders 1.6 M`: the amount at the end stands out. */
export function withAmount(cell: string): string {
  const words = cell.split(" "), n = words.length, begins = (w: string) => /^\d/.test(w), unit = (w: string) => [...w].length <= 4 && /^[\p{Alphabetic}%]*$/u.test(w);
  if (/[*`[\n]/.test(cell) || n < 2) return cell;
  const from = begins(words[n - 1]!) ? n - 1 : n > 2 && begins(words[n - 2]!) && unit(words[n - 1]!) ? n - 2 : 0;
  // `down to 1/16` is a place and no amount.
  if (!from || words[from]!.includes("/") || ["to", "of", "up", "from", "at", "in"].includes(words[from - 1]!)) return cell;
  return `${words.slice(0, from).join(" ")} **${words.slice(from).join(" ")}**`;
}
