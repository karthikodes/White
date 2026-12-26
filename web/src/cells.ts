// Working in a table: which cell somebody is in, and rows and columns that come, go and get a colour.
import { blank, heightFor, type Item } from "./look.ts";
import { isChart } from "./chart.ts";
import { startEditing } from "./edit.ts";
import { refit } from "./plot.ts";
import { freeRoom } from "./more.ts";
import { arrive } from "./motion.ts";
import { at, cells, grid, key, line, read, reworded, side, text, tint, tinted, usual } from "./table.ts";
import { all, commit, items, newId, select, toWorld, type Op } from "./state.ts";

export function enter(id: string, row: number, column: number): void {
  Object.assign(at, { id, row, column });
}

/** The words of the cell, without the colour behind them. */
export function wordsOf(i: Item): string {
  const { name, rows } = read(i.text);
  return at.row < 0 ? name : tint(rows[at.row]?.[at.column] ?? "")[0];
}
/** The table's text with other words in the cell. */
export function withWords(i: Item, words: string): string {
  const { name, rows } = read(i.text);
  if (at.row < 0) return text(words.replaceAll("\n", " "), rows);
  const old = rows[at.row]?.[at.column];
  if (old === undefined) return i.text;
  rows[at.row]![at.column] = tint(old)[1] || side(old) ? reworded(old, words) : words;
  return text(name, rows);
}
/** Arrows at a row go by its first cell, so they follow when those words change. */
export function renamed(id: string, was: string, now: string): Op[] {
  const [a, b] = [was.split("\n").slice(1), now.split("\n").slice(1)].map((l) => l.map((r) => cells(r)[0]!));
  return a!.flatMap((old, k) => {
    if (a!.length !== b!.length || key(old) === key(b![k]!)) return [];
    const words = tint(b![k]!)[0];
    return [...all.values()].filter((i) => i.kind === "arrow").flatMap((i): Op[] => [
      ...(i.from === id && i.from_row && key(i.from_row) === key(old) ? [{ set: i.id, to: { from_row: words } }] : []),
      ...(i.to === id && i.to_row && key(i.to_row) === key(old) ? [{ set: i.id, to: { to_row: words } }] : []),
    ]);
  });
}

function put(i: Item, rows: string[][], cols = i.cols, w = i.w, gesture?: string): void {
  if (isChart(i)) {
    // A chart has a size of its own.
    const next = { ...i, text: text(read(i.text).name, rows) };
    return commit([{ set: i.id, to: { text: next.text, ...refit(i, next) } }], gesture);
  }
  const next = { ...i, text: text(read(i.text).name, rows), cols, w };
  commit([{ set: i.id, to: { text: next.text, cols, w, h: heightFor(next) } }], gesture);
}
const widths = (i: Item) => grid(i).xs.slice(1).map((x, k) => x - grid(i).xs[k]!);

export function addRow(i: Item, row = read(i.text).rows.length, write = true): void {
  const { rows } = read(i.text);
  rows.splice(row, 0, rows[0]!.map(() => ""));
  // The new row and its first words are one step to undo.
  const gesture = newId("w");
  put(i, rows, i.cols, i.w, gesture);
  if (write) go(i.id, row, 0, gesture);
}
export function addColumn(i: Item, column = read(i.text).rows[0]!.length, write = true): void {
  const { rows } = read(i.text), cols = widths(i);
  for (const r of rows) r.splice(column, 0, "");
  cols.splice(column, 0, 120);
  const gesture = newId("w");
  put(i, rows, cols, i.w + 120, gesture);
  if (write) go(i.id, 0, column, gesture);
}
export function removeRow(i: Item): void {
  const { rows } = read(i.text);
  if (rows.length < 2 || at.row < 0) return;
  rows.splice(at.row, 1);
  at.row = Math.min(at.row, rows.length - 1);
  put(i, rows);
}
export function removeColumn(i: Item): void {
  const { rows } = read(i.text), cols = widths(i);
  if (cols.length < 2) return;
  for (const r of rows) r.splice(at.column, 1);
  const [gone] = cols.splice(at.column, 1);
  at.column = Math.min(at.column, cols.length - 1);
  put(i, rows, cols, i.w - gone!);
}
/** A colour for the row or the column of the cell, or none. */
export function paintLine(i: Item, what: "row" | "column", color: string | null): void {
  const { rows } = read(i.text), [r, k] = what === "row" ? [Math.max(1, at.row), 0] : [0, at.column];
  if (!rows[r]) return;
  rows[r]![k] = tinted(rows[r]![k]!, color);
  put(i, rows);
}
export const colorOf = (i: Item, what: "row" | "column") => {
  const { rows } = read(i.text);
  return tint((what === "row" ? rows[Math.max(1, at.row)]?.[0] : rows[0]?.[at.column]) ?? "")[1];
};
/** New widths while a border is pulled: that column alone, so the table grows or shrinks. */
export function pullBorder(i: Item, column: number, by: number): Op {
  const cols = widths(i);
  cols[column] = Math.max(44, Math.round(cols[column]! + by));
  const w = cols.reduce((a, b) => a + b, 0);
  return { set: i.id, to: { cols, w, h: heightFor({ ...i, cols, w }) } };
}

function go(id: string, row: number, column: number, gesture?: string): void {
  enter(id, row, column);
  startEditing(id, gesture ? { gesture } : {});
}
/** To the next cell, the one before, or the one below. After the last one comes a new row. */
export function step(id: string, way: "next" | "back" | "down"): void {
  const i = items.get(id);
  if (!i) return;
  const { rows } = read(i.text), wide = rows[0]!.length;
  if (at.row < 0) return way === "back" ? undefined : go(id, 0, 0);
  let n = at.row * wide + at.column + (way === "next" ? 1 : way === "back" ? -1 : wide);
  if (n < 0) return go(id, -1, 0);
  // Down from the last row starts the next one at its beginning.
  if (way === "down" && n >= rows.length * wide) n = rows.length * wide;
  if (n >= rows.length * wide) return addRow(i);
  go(id, Math.floor(n / wide), n % wide);
}

/** A new table in the middle of the screen, with the first head ready to write. */
export function newTable(columns: number, rows: number): void {
  const i = { ...blank(newId("t"), "table"), text: text("", Array.from({ length: rows }, () => new Array<string>(columns).fill(""))) } as Item;
  i.cols = new Array<number>(columns).fill(Math.max(90, Math.min(150, Math.floor(720 / columns))));
  place(i);
}
function place(i: Item): void {
  i.w = i.cols.reduce((a, b) => a + b, 0);
  i.h = heightFor(i);
  const [x, y] = toWorld(innerWidth / 2, innerHeight * 0.42);
  [i.x, i.y] = freeRoom(i.w, i.h, x, y);
  commit([{ add: Object.fromEntries(Object.entries(i).filter(([, v]) => v !== null && v !== "")) }]);
  arrive([i.id]);
  select([i.id]);
  go(i.id, 0, 0);
}
/** Notes and boxes with several lines of cells become one. */
export function toTable(i: Item): void {
  const next = { ...i, kind: "table" as const, text: `\n${i.text.split("\n").map((l) => line(cells(l))).join("\n")}`, cols: [] as number[] };
  next.cols = usual(next);
  next.w = next.cols.reduce((a, b) => a + b, 0);
  commit([{ set: i.id, to: { kind: "table", text: next.text, cols: next.cols, w: next.w, h: heightFor(next), style: "fill" } }]);
}
