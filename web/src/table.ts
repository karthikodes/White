// Tables. Their words are one text: the name in the first line, then a line for each row with ` | ` between the cells.
// `{green}` at the end of a header colours its column, at the end of a first cell its row, elsewhere only its words. A cell
// that begins with `! ` hurts. With the style `bars` the second column is drawn as boxes as long as their numbers. Mirrors src/table.rs.
import { COLORS, LINE, LOOK, blank, fontSize, up, type Item, type Rect, type Role } from "./look.ts";
import { height, inline, leadOf, natural, rows as layout, type Row } from "./rich.ts";

export const PAD: [number, number] = [14, 8.39];
/** How high a bar is, and the room for each, in letter sizes. */
export const BAR: [number, number] = [2.3226, 3.0968];
/** The cell somebody clicked last, in the table that is chosen. Row -1 is the name. */
export const at = { id: "", row: 0, column: 0 };

/** The cells of one line. `\|` is a stroke that does not end a cell. */
export const cells = (line: string) => line.replace(/\\\|/g, "\u0001").split("|").map((c) => c.replace(/\u0001/g, "|").trim().replaceAll("<br>", "\n"));
export const line = (cells: string[]) => cells.map((c) => c.trim().replaceAll("|", "\\|").replaceAll("\n", "<br>")).join(" | ");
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
/** The words of a cell, and the colour in braces after them, or `hurts`. */
export function tint(cell: string): [string, string | null] {
  if (cell.startsWith("! ")) return [cell.slice(2), "hurts"];
  const m = cell.match(/^([^]*)\{([^{]*)\}$/), c = m && color(m[2]!);
  return c ? [m![1]!.trimEnd(), c] : [cell, null];
}
export const tinted = (cell: string, c: string | null) => (c === "hurts" ? `! ${tint(cell)[0]}` : c ? `${tint(cell)[0]} {${c}}` : tint(cell)[0]);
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
  keys: string[];
}
/** A cell as an item, so its words are laid out like all others. */
const probe = (i: Item, words: string): Item => ({ ...blank("cell", "text"), text: words, size: i.size, font: i.font });
/** What the words in a cell are. The head is quiet, the first cell of a row is its name. */
export function part(i: Item, row: number, column: number, cell: string): Role {
  if (isBars(i)) return column ? "words" : "label";
  return row === 0 ? "head" : column === 0 ? "name" : tint(cell)[1] === "hurts" ? "hurts" : "words";
}
/** The name of a table is a heading over it. */
const heading = (i: Item, name: string): Item => ({ ...probe(i, name), size: i.size === "s" ? "m" : i.size === "m" ? "l" : "xl" });
const cent = (v: number) => Math.round(v * 100) / 100;

const made = new WeakMap<Item, { key: string; grid: Grid }>();
export function grid(i: Item): Grid {
  const now = `${i.style}|${i.w}|${i.size}|${i.font}|${i.cols}|${i.text}`, old = made.get(i);
  if (old?.key === now) return old.grid;
  const { name, rows } = read(i.text), wide = rows[0]!.length;
  const given = i.cols.length === wide && i.cols.some((w) => w > 0) ? i.cols : new Array<number>(wide).fill(1), all = given.reduce((a, b) => a + b, 0);
  const xs = [0];
  for (const w of given) xs.push(xs[xs.length - 1]! + Math.round((w / all) * i.w * 100) / 100);
  const title = name ? layout(heading(i, name), i.w, "heading") : [], size = fontSize(i.kind, i.size), bars = isBars(i);
  const ys = [title.length ? cent(height(title) + size * 1.55) : 0], least = size * LINE;
  // Only a table has a head whose colours count for the whole column.
  const columns = rows[0]!.map((c) => (bars || tint(c)[1] === "hurts" ? null : tint(c)[1]));
  const laid = rows.map((row, n) => {
    const out = row.map((c, k) => layout(probe(i, tint(c)[0]), xs[k + 1]! - xs[k]! - 2 * PAD[0], part(i, n, k, c)));
    const high = up(Math.max(least, ...out.map(height)) + 2 * PAD[1], 12);
    ys.push(cent(ys[ys.length - 1]! + (bars ? Math.max(high, size * BAR[1]) : high)));
    return out;
  });
  const g: Grid = {
    name: title, xs, ys, cells: laid, keys: rows.map((r) => key(r[0]!)),
    tints: rows.map((r, n) => columns.map((c) => (n > 0 || bars ? tint(r[0]!)[1] : null) ?? c)),
  };
  made.set(i, { key: now, grid: g });
  return g;
}
/** Good widths for the columns, given their words. */
export function usual(i: Item): number[] {
  const { name, rows } = read(i.text);
  const out = rows[0]!.map((_, k) => Math.ceil(Math.max(46, ...rows.map((r, n) => Math.min(230, natural(probe(i, tint(r[k]!)[0]), part(i, n, k, r[k]!)))))) + 2 * PAD[0] + 2).map((w, k) => (isBars(i) && k ? Math.max(up(w, 12), 240) : up(w, 12)));
  const all = out.reduce((a, b) => a + b, 0), least = Math.ceil(Math.min(700, natural(heading(i, name), "heading"))) + 2;
  return all < least ? out.map((w) => Math.ceil((w * least) / all)) : out;
}
/** Makes a column wide enough again for its longest word, after words have changed. */
export function widened(i: Item): { cols: number[]; w: number } | null {
  const { rows } = read(i.text), { xs } = grid(i);
  const least = (k: number) => Math.ceil(Math.max(0, ...rows.flatMap((r, n) => tint(r[k]!)[0].split(/\s+/).filter(Boolean).map((w) => Math.min(230, natural(probe(i, w), part(i, n, k, r[k]!))))))) + 2 * PAD[0] + 2;
  const now = xs.slice(1).map((x, k) => x - xs[k]!), cols = now.map((w, k) => Math.max(w, least(k)));
  return cols.some((w, k) => w !== now[k]) ? { cols, w: cols.reduce((a, b) => a + b, 0) } : null;
}
/** The part of a table an arrow to one of its rows ends at. */
export function rowRect(i: Item, name: string): Rect | null {
  if (i.kind !== "table" || !name) return null;
  const g = grid(i), n = g.keys.indexOf(key(name));
  return n < 0 ? null : { x: i.x, y: i.y + g.ys[n]!, w: i.w, h: g.ys[n + 1]! - g.ys[n]! };
}
/** The cell at a spot. Row -1 is the name. */
export function cellAt(i: Item, x: number, y: number): [row: number, column: number] {
  const g = grid(i), n = g.ys.findIndex((to) => y - i.y < to), k = g.xs.findIndex((to) => x - i.x < to);
  return [n < 0 ? g.ys.length - 2 : n - 1, Math.max(0, k < 0 ? g.xs.length - 2 : k - 1)];
}
