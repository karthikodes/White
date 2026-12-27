// Tables. Their words are one text: the name in the first line, then a line for each row with ` | ` between the cells.
// `{green}` at the end of a header colours its column, at the end of a first cell its row, elsewhere only its words.
// `{right}` or `{center}` before that says where the words stand, in the head for the whole column. A cell
// that begins with `! ` hurts. With the style `bars` the second column is drawn as boxes as long as their numbers. Mirrors src/table.rs.
import { COLORS, LINE, LOOK, blank, fontSize, up, type Item, type Rect, type Role } from "./look.ts";
import { isChart, thousands } from "./chart.ts";
import { nameOf } from "./snug.ts";
import { withAmount, wiseOf, type Wise } from "./wise.ts";
import { rowBand } from "./plot.ts";
import { height, inline, leadOf, natural, rows as layout, type Row } from "./rich.ts";

const PAD: [number, number] = [14, 8.39];
/** Around the words of a cell. */
export const padding = (i: Item, tiles = !!grid(i).wise?.tiles): [number, number] => (!i.snug ? PAD : tiles ? [11, 8] : [11, 5.5]);
/** Beside the numbers of a column of differences: room for their bars. */
export const DIFFERENCE = 92;
const wise = (i: Item, name: string, rows: string[][]): Wise | null => (i.snug && i.style === "fill" ? wiseOf(name + (i.no === "1" ? ", higher is better" : i.no === "2" ? ", lower is better" : ""), rows) : null);
/** The words of a cell as they are shown. */
const said = (w: Wise | null, n: number, k: number, cell: string) => { const words = tint(cell)[0]; return n && k && w?.tiles && !w.quiet[n]![k] ? withAmount(words) : n && w?.counts[k] ? thousands(words, ",") : words; };
/** How high a bar is, and the room for each, in letter sizes. */
export const BAR: [number, number] = [2.3226, 3.0968];
/** The cell somebody clicked last, in the table that is chosen. Row -1 is the name. */
export const at = { id: "", row: 0, column: 0 };

/** The cells of one line. `\|` is a stroke that does not end a cell. */
export const cells = (line: string) => line.replace(/\\\|/g, "\u0001").split("|").map((c) => c.replace(/\u0001/g, "|").trim().replaceAll("<br>", "\n"));
export const line = (cells: string[]) => cells.map((c) => c.trim().replaceAll("|", "\\|").replaceAll("\n", "<br>")).join(" | ");
/** Cells separated by commas, semicolons or tabs, with quotes around those that hold one. */
export function cellsOf(words: string): string[][] {
  const head = words.split("\n", 1)[0]!, by = ["\t", ";", ","].map((c) => [c, head.split(c).length] as const).sort((a, b) => b[1] - a[1])[0]![0];
  const rows: string[][] = [[""]];
  let quoted = false;
  for (let k = 0; k < words.length; k++) {
    const c = words[k]!, row = rows.at(-1)!;
    if (quoted) {
      if (c === '"' && words[k + 1] === '"') row[row.length - 1] += words[++k];
      else if (c === '"') quoted = false;
      else row[row.length - 1] += c;
    } else if (c === '"' && !row.at(-1)) quoted = true;
    else if (c === by) row.push("");
    else if (c === "\n") rows.push([""]);
    else if (c !== "\r") row[row.length - 1] += c;
  }
  return rows.filter((r) => r.some((c) => c.trim()));
}
/** The name, and the rows, all with the same number of cells. */
export function read(text: string): { name: string; rows: string[][] } {
  const [name, ...rest] = text.split("\n"), rows = rest.map(cells), wide = Math.max(1, ...rows.map((r) => r.length));
  for (const r of rows) while (r.length < wide) r.push("");
  return { name: name!.trim(), rows: rows.length ? rows : [[""]] };
}
export const text = (name: string, rows: string[][]) => [name, ...rows.map(line)].join("\n");
const color = (word: string) => {
  const w = word.trim().toLowerCase(), known = (LOOK.aliases as Record<string, string>)[w] ?? w;
  return w === "aim" || COLORS.includes(known) || /^#[0-9a-f]{6}$/.test(known) ? known : null;
};
export type Side = "left" | "center" | "right";
const SIDE = /\s*\{(right|center)\}\s*$/;
/** Where the words of this cell stand, if it says so. */
export const side = (cell: string): Side | null => (coloured(cell)[0].match(SIDE)?.[1] as Side | undefined) ?? null;
/** The words of a cell, and the colour in braces after them, or `hurts`. Where they stand is left out. */
export function tint(cell: string): [string, string | null] {
  const [words, color] = coloured(cell);
  return [words.replace(SIDE, ""), color];
}
function coloured(cell: string): [string, string | null] {
  if (cell.startsWith("! ")) return [cell.slice(2), "hurts"];
  const m = cell.match(/^([^]*)\{([^{]*)\}$/), c = m && color(m[2]!);
  return c ? [m![1]!.trimEnd(), c] : [cell, null];
}
export function tinted(cell: string, c: string | null): string {
  const s = side(cell), words = `${tint(cell)[0]}${s ? ` {${s}}` : ""}`;
  return c === "hurts" ? `! ${words}` : c ? `${words} {${c}}` : words;
}
/** New words in a cell. Its colour and where they stand stay. */
export const reworded = (old: string, words: string) => tinted(side(old) && !side(words) ? `${tint(words)[0]} {${side(old)}}` : words, tint(old)[1]);
/** What a row goes by: the words of its first cell. */
export function key(cell: string): string {
  const bare = tint(cell)[0].split("\n").map((t) => inline(t.trimStart().slice(leadOf(t.trimStart())?.[1] ?? 0)).map((l) => l[0]).join(""));
  return bare.join("\n").split(/\s+/).filter(Boolean).join(" ").toLowerCase();
}

export const isBars = (i: Item) => i.kind === "table" && i.style === "bars";
/** The first number in some words: "$2,140" is 2140, "3.5k" is 3500. */
export function number(words: string): number {
  const m = words.match(/(\d[\d,.]*)(k|m(?!i))?/i);
  return m ? (parseFloat(m[1]!.replaceAll(",", "")) || 0) * (/k/i.test(m[2] ?? "") ? 1e3 : m[2] ? 1e6 : 1) : 0;
}

export interface Grid {
  name: Row[];
  /** Where columns and rows begin and end, from the corner of the table. The name stands above the first row. */
  xs: number[];
  ys: number[];
  cells: Row[][][];
  tints: (string | null)[][];
  sides: Side[][];
  keys: string[];
  /** What it says by itself, on a compact board. */
  wise: Wise | null;
}
/** A cell as an item, so its words are laid out like all others. */
const probe = (i: Item, words: string): Item => ({ ...blank("cell", "text"), snug: false, text: words, size: i.size, font: i.font });
/** What the words in a cell are. The head is quiet, the first cell of a row is its name. */
export function part(i: Item, row: number, column: number, cell: string): Role {
  if (isBars(i)) return column ? "words" : "label";
  return row === 0 ? "head" : column === 0 ? "name" : tint(cell)[1] === "hurts" ? "hurts" : "words";
}
/** The name of a table is a heading over it. */
const heading = (i: Item, name: string): Item => ({ ...probe(i, i.snug ? nameOf(name)[0] : name), snug: i.snug });
const cent = (v: number) => Math.round(v * 100) / 100;

const made = new WeakMap<Item, { key: string; grid: Grid }>();
export function grid(i: Item): Grid {
  const now = `${i.snug}|${i.style}|${i.w}|${i.size}|${i.font}|${i.cols}|${i.text}`, old = made.get(i);
  if (old?.key === now) return old.grid;
  const { name, rows } = read(i.text), wide = rows[0]!.length;
  const given = i.cols.length === wide && i.cols.some((w) => w > 0) ? i.cols : new Array<number>(wide).fill(1), all = given.reduce((a, b) => a + b, 0);
  const xs = [0];
  for (const w of given) xs.push(xs[xs.length - 1]! + Math.round((w / all) * i.w * 100) / 100);
  const w = wise(i, name, rows), pad = padding(i, !!w?.tiles);
  const title = name ? layout(heading(i, name), i.w, i.snug ? "name" : "heading") : [], size = fontSize(i.kind, i.size), bars = isBars(i);
  const ys = [title.length ? (i.snug ? Math.ceil(height(title)) + 6 : up(height(title) + size * 0.9, 12)) : 0], least = size * LINE;
  // Only a table has a head whose colours count for the whole column.
  const columns = rows[0]!.map((c) => (bars || tint(c)[1] === "hurts" ? null : tint(c)[1]));
  const laid = rows.map((row, n) => {
    const out = row.map((c, k) => layout(probe(i, said(w, n, k, c)), xs[k + 1]! - xs[k]! - 2 * pad[0] - (w?.bars[k] ? DIFFERENCE : 0), part(i, n, k, c)));
    const tall = Math.max(least, ...out.map(height)) + 2 * pad[1], high = i.snug ? Math.ceil(tall) : up(tall, 12);
    ys.push(cent(ys[ys.length - 1]! + (bars ? Math.max(high, size * BAR[1]) : high)));
    return out;
  });
  const g: Grid = {
    name: title, xs, ys, cells: laid, keys: rows.map((r) => key(r[0]!)),
    sides: rows.map((r) => r.map((c, k) => side(c) ?? side(rows[0]![k]!) ?? (w?.right[k] ? "right" : "left"))),
    tints: rows.map((r, n) => columns.map((c) => (n > 0 || bars ? tint(r[0]!)[1] : null) ?? c)),
    wise: w,
  };
  made.set(i, { key: now, grid: g });
  return g;
}
/** Good widths for the columns, given their words. */
export function usual(i: Item): number[] {
  const { name, rows } = read(i.text);
  const wi = wise(i, name, rows), pad = padding(i, !!wi?.tiles);
  const out = rows[0]!.map((_, k) => Math.ceil(Math.max(46, ...rows.map((r, n) => Math.min(i.snug ? 210 : 230, natural(probe(i, said(wi, n, k, r[k]!)), part(i, n, k, r[k]!)))))) + 2 * pad[0] + 2)
    .map((w, k) => { const v = i.snug ? w + (wi?.bars[k] ? DIFFERENCE : 0) : up(w, 12); return isBars(i) && k ? Math.max(v, 240) : v; });
  const all = out.reduce((a, b) => a + b, 0), least = Math.ceil(Math.min(700, natural(heading(i, name), "heading"))) + 2;
  return all < least ? out.map((w) => Math.ceil((w * least) / all)) : out;
}
/** Makes a column wide enough again for its longest word, after words have changed. */
export function widened(i: Item): { cols: number[]; w: number } | null {
  const { rows } = read(i.text), { xs } = grid(i);
  const least = (k: number) => Math.ceil(Math.max(0, ...rows.flatMap((r, n) => tint(r[k]!)[0].split(/\s+/).filter(Boolean).map((w) => Math.min(230, natural(probe(i, w), part(i, n, k, r[k]!))))))) + 2 * padding(i, false)[0] + 2;
  const now = xs.slice(1).map((x, k) => x - xs[k]!), cols = now.map((w, k) => Math.max(w, least(k)));
  return cols.some((w, k) => w !== now[k]) ? { cols, w: cols.reduce((a, b) => a + b, 0) } : null;
}
/** The part of a table an arrow to one of its rows ends at. */
export function rowRect(i: Item, name: string): Rect | null {
  if (i.kind !== "table" || !name) return null;
  if (isChart(i)) return rowBand(i, key(name));
  const g = grid(i), n = g.keys.indexOf(key(name));
  return n < 0 ? null : { x: i.x, y: i.y + g.ys[n]!, w: i.w, h: g.ys[n + 1]! - g.ys[n]! };
}
/** The cell at a spot. Row -1 is the name. */
export function cellAt(i: Item, x: number, y: number): [row: number, column: number] {
  const g = grid(i), n = g.ys.findIndex((to) => y - i.y < to), k = g.xs.findIndex((to) => x - i.x < to);
  return [n < 0 ? g.ys.length - 2 : n - 1, Math.max(0, k < 0 ? g.xs.length - 2 : k - 1)];
}
