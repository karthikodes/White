// Charts for a person: a small sheet with the numbers beside the chart, all kinds as small pictures, and marks that say their
// number and can be pulled.
import { at as cell, cellsOf, read, reworded, text, tint, usual } from "./table.ts";
import { KINDS, chartOf, hasNumbers, isChart, number, rewrite, type ChartKind } from "./chart.ts";
import { enter, renamed } from "./cells.ts";
import { overlay } from "./draw.ts";
import { hand, picture } from "./draw-chart.ts";
import { close, h, icon, narrow, pop, type Side } from "./dom.ts";
import { LINES } from "./icons.ts";
import { blank, fontSize, heightFor, type Item } from "./look.ts";
import { goTo } from "./motion.ts";
import { chartInk, faceOf } from "./paint.ts";
import { holdAxis, letGo, nameRows, planOf, refit, usualSize, type Scale } from "./plot.ts";
import { height } from "./rich.ts";
import { commit, hold, hooks, items, newId, on, select, selection, send, tell, toScreen, view, type Op } from "./state.ts";

// The kinds

const MONTHS = "Jan | 210\nFeb | 248\nMar | 236\nApr | 310\nMay | 372";
/** Each kind with numbers to be written over. */
const KIND: Record<ChartKind, [name: string, about: string, also: string, example: string]> = {
  columns: ["Columns", "a few things beside each other", "column histogram upright", `Bags sold each month\n | Bags\n${MONTHS}`],
  bars: ["Bars", "good for long names", "bar horizontal lying", "What people order\n | Cups\nFlat white | 1,840\nFilter | 1,210\nEspresso | 960\nIced latte | 640\nTea | 210"],
  line: ["Line", "how it goes over time", "graph trend area", "Two shops\n | Downtown | Harbour\nJan | 12 | 5\nFeb | 14 | 8\nMar | 13 | 11\nApr | 18 | 12\nMay | 21 | 13"],
  stacked: ["Stacked", "parts and their sum", "stack", "Orders by day\n | Shop | Web | Post\nMon | 32 | 18 | 6\nTue | 28 | 22 | 8\nWed | 35 | 20 | 11\nThu | 40 | 26 | 9\nFri | 52 | 31 | 14"],
  share: ["Share", "parts of a whole", "part percent", "Where the money goes\n | Euro\nBeans | 4,200\nPay | 3,100\nRent | 1,900\nMachines | 800"],
  ring: ["Ring", "parts, and the sum in the middle", "pie donut doughnut percent", "Pay by team\n | a month\nBaristas | 9,200\nRoastery | 5,400\nRiders | 4,100\nOffice | 2,300"],
  waterfall: ["Waterfall", "from a start to an end", "bridge steps profit", "From sales to profit\n | Euro\nSales | 900\nBeans | -320\nPay | -280\nRent | -90\nGrant | +60\n= Profit | "],
  dots: ["Dots", "two numbers against each other", "scatter plot points", "Price and stars\n | Price | Stars\nHouse | 7 | 3.6\nKenya | 14 | 4.7\nDecaf | 9 | 2.9\nPeru | 11 | 4.1"],
  funnel: ["Funnel", "how many are left after each step", "sales steps conversion", "Who becomes a customer\n | People\nVisits | 4,200\nBaskets | 1,900\nOrders | 1,100\nRegulars | 420"],
  sankey: ["Flows", "how much goes from where to where", "sankey stream energy money", "Where the beans go\nFrom | To | Bags\nPeru | Roastery | 60\nKenya | Roastery | 40\nRoastery | Shop | 55\nRoastery | Web | 38\nRoastery | Waste | 7"],
  heatmap: ["Heat map", "a grid where more is darker", "heatmap hours matrix", "Busy hours\n | 9 h | 11 h | 13 h | 15 h\nMon | 34 | 81 | 70 | 42\nTue | 30 | 77 | 64 | 38\nWed | 41 | 85 | 73 | 45\nThu | 28 | 70 | 61 | 40\nFri | 55 | 97 | 92 | 71"],
  radar: ["Radar", "one thing from many sides", "spider net compare", "Two roasts\n | House | Kenya\nBody | 8 | 4\nAcid | 4 | 8\nSweet | 6 | 7\nFruit | 3 | 9\nSmoke | 8 | 2"],
  treemap: ["Tree map", "parts as fields, also in groups", "treemap area parts", "Costs by kind\n | Euro\nBeans | 4,200\nPay | 3,100\nRent | 1,900\nMachines | 800\nCups | 600"],
  sunburst: ["Sunburst", "groups and their parts as rings", "ring levels hierarchy", "Costs by team\nTeam | What | Euro\nShop | Beans | 42\nShop | Pay | 31\nRoastery | Gas | 12\nRoastery | Pay | 19\nOffice | Rent | 14"],
  candles: ["Candles", "a price from day to day", "candlestick stock ohlc", "Bean price\nDay | Open | High | Low | Close\nMon | 20 | 26 | 18 | 24\nTue | 24 | 27 | 20 | 22\nWed | 22 | 30 | 21 | 28\nThu | 28 | 31 | 25 | 27\nFri | 27 | 34 | 26 | 33"],
  boxplot: ["Box plot", "how far numbers lie apart", "boxplot spread quartile statistics", "Waiting time\n | Least | Quarter | Middle | Three quarters | Most\nMon | 1 | 3 | 4 | 6 | 9\nTue | 2 | 3 | 5 | 6 | 8\nWed | 1 | 2 | 4 | 7 | 11\nThu | 3 | 4 | 6 | 8 | 12"],
  gauge: ["Gauge", "one number on its way to a goal", "speed progress meter", "This month\n | Orders\nSold | 372"],
  compare: ["Compare", "two numbers, and by how much", "versus before after difference", "On time\n | This year | Last year\nMonday | 97 | 91\nFriday | 94 | 96\nSunday | 92 | 85"],
  custom: ["Own", "drawn from a description", "echarts", ""],
  number: ["Number", "one that counts, and its way", "kpi metric figure big", "Orders this week\n | Orders\nWeek 1 | 820\nWeek 2 | 870\nWeek 3 | 850\nWeek 4 | 960\nLast week | 1,120\nThis week | 1,284"],
};
/** What ECharts draws for a table, besides those. They are chosen by name. */
const MORE: ChartKind[] = ["funnel", "sankey", "heatmap", "radar", "treemap", "sunburst", "candles", "boxplot", "gauge"];
/** One kind as a small picture, in the colours of the look. */
function small(kind: ChartKind, wide = 92, high = 58): HTMLCanvasElement {
  // Without names there is more room for the marks.
  const c = document.createElement("canvas"), body = KIND[kind][3].split("\n").slice(1).map((r) => (kind === "bars" ? r.replace(/^[^|]*/, " ") : r)).join("\n");
  c.setAttribute("aria-hidden", "true");
  picture(c, { ...blank(`small-${kind}`, "table"), style: kind, text: `\n${body}`, w: kind === "dots" ? 190 : 280, h: kind === "dots" ? 150 : 190 } as Item, wide, high);
  return c;
}
/** All kinds to point at. */
export function kinds(act: (kind: ChartKind) => void, now?: string, fits: (kind: ChartKind) => boolean = () => true): HTMLElement {
  const one = (k: ChartKind, ...inside: (HTMLElement | string)[]) => h("button", { title: `${KIND[k][0]}: ${KIND[k][1]}`, "aria-label": KIND[k][0], "aria-pressed": now === k, on: () => act(k) }, ...inside), more = MORE.filter(fits);
  return h("div", {}, h("div", { class: "kinds" }, ...KINDS.filter(fits).map((k) => one(k, small(k), h("span", {}, KIND[k][0])))), ...(more.length ? [h("div", { class: "more-kinds" }, ...more.map((k) => one(k, KIND[k][0])))] : []));
}
/** For the drawer: kinds are found by their own names, too. */
export const kindThings = () => [...KINDS, ...MORE].map((kind) => ({ kind, name: KIND[kind][0], about: KIND[kind][1], also: `chart graph diagram ${KIND[kind][2]}`, picture: () => (MORE.includes(kind) ? icon("M3.5 16.5h13M5.5 13.5v-4M10 13.5v-9M14.5 13.5V7") : small(kind, 42, 30)) as HTMLElement }));
/** A new one with its example numbers. */
export function example(kind: ChartKind): Item {
  const i = { ...blank(newId("t"), "table"), style: kind, text: KIND[kind][3] } as Item;
  [i.w, i.h] = usualSize(i);
  return i;
}

/** Shows a table as a chart, or a chart in another way. */
export function toChart(i: Item, kind: ChartKind): void {
  const next = { ...i, style: kind } as Item;
  [next.w, next.h] = isChart(i) ? Object.values(refit(i, next)) as [number, number] : usualSize(next);
  commit([{ set: i.id, to: { style: kind, w: next.w, h: Math.max(next.h, heightFor(next)) } }]);
}
/** And back to its rows. */
export function toRows(i: Item): void {
  closeNumbers();
  const next = { ...i, style: "fill", cols: [] as number[] } as Item;
  next.cols = usual(next);
  next.w = next.cols.reduce((a, b) => a + b, 0);
  commit([{ set: i.id, to: { style: "fill", cols: next.cols, w: next.w, h: heightFor(next) } }]);
}
/** What White would take for these numbers. */
export const best = (i: Item): ChartKind => chartOf({ style: "chart", goal: "", text: i.text }).kind;
/** The kinds that can show what is in a table as it is. */
const fits = (i: Item) => (kind: ChartKind): boolean => {
  if (!MORE.includes(kind)) return chartOf({ ...i, style: kind }).kind === kind;
  const c = chartOf(i), many = c.series.length, words = read(i.text).rows.at(-1)!.length - 1 - many;
  if (kind === i.style) return true;
  if (!c.rows.length || !many) return false;
  switch (kind) {
    case "sankey": return words === 1 && many === 1;
    case "sunburst": return words === 1 && many === 1;
    case "treemap": return words < 2 && many === 1;
    case "candles": return many === 4 && !words;
    case "boxplot": return many > 4 && !words;
    case "heatmap": return many > 1 && !words && c.head;
    case "radar": return c.rows.length > 2 && c.rows.length < 13 && many < 7 && !words;
    default: return many === 1 && !words;
  }
};
export function kindPop(by: HTMLElement, side: Side, i: Item): void {
  const now = isChart(i) ? chartOf(i).kind : undefined;
  pop(by, [
    kinds((k) => { close(); toChart(items.get(i.id) ?? i, k); }, now, fits(i)),
    ...(now ? [h("button", { class: "row", on: () => { close(); toRows(items.get(i.id) ?? i); } }, icon(LINES.row), "Table")] : []),
  ], side);
}
/** After rows of numbers were pasted: one quiet button. */
export function offerChart(ids: Iterable<string>): void {
  const i = [...ids].map((id) => items.get(id)).find((i) => i && !isChart(i) && hasNumbers(i));
  if (i) hooks.note("Pasted as a table.", 9000, ["Show as chart", () => { const now = items.get(i.id); if (now) select([i.id]), toChart(now, best(now)); }]);
}

// The sheet

/** Set by bar.ts: what can be done with a row. */
export const buttons = { line: (_by: HTMLElement, _side: Side, _i: Item, _what: "row" | "column"): void => {} };
interface Open {
  id: string;
  /** The words as this sheet left them. Others mean somebody else wrote. */
  text: string;
  gesture: string;
  /** The next cell goes on with the same step to undo. */
  goes: boolean;
  /** Whether the chart had its usual size, and keeps the usual one when the sheet closes. */
  free: boolean;
  fields: HTMLInputElement[][];
}
let open: Open | null = null;
const sheet = h("div", { id: "numbers", role: "dialog", "aria-label": "Numbers", hidden: true });
document.body.append(sheet);
export const numbersOpen = () => open?.id ?? null;

hooks.numbers = (id, how) => openNumbers(id, how);
const now = () => (open ? items.get(open.id) : undefined);
/** The rows, with one more to write in below, and one more column. */
const grown = (rows: string[][]) => [...rows, rows[0]!.map(() => "")].map((r) => [...r, ""]);

export function openNumbers(id: string, how: { row?: number; column?: number; gesture?: string } = {}): void {
  const i = items.get(id);
  if (!i) return;
  if (open?.id !== id) closeNumbers();
  const [w, high] = usualSize(i);
  open = { id, text: i.text, gesture: how.gesture ?? newId("w"), goes: true, free: Math.abs(i.w - w) < 1 && Math.abs(i.h - high) < 1, fields: [] };
  select([id]);
  hold([id]);
  sheet.hidden = false;
  overlay.quiet = true;
  draw();
  place(true);
  const at = [how.row ?? Math.max(0, cell.id === id ? cell.row : 0), how.column ?? (cell.id === id ? cell.column : 0)] as const;
  go(at[0] || (chartOf(i).head ? 1 : 0), at[1]);
  tell("select");
}
export function closeNumbers(): void {
  if (!open) return;
  const i = now(), { gesture, free } = open;
  open = null;
  sheet.hidden = true;
  overlay.quiet = false;
  document.body.classList.remove("numbered");
  hold([]);
  if (i) {
    // Rows and columns nobody wrote into go, and the chart takes the size its rows need.
    const { name, rows } = read(i.text), keep = rows[0]!.map((_, k) => k === 0 || rows.some((r) => r[k]));
    const left = rows.filter((r, n) => n === 0 || r.some(Boolean)).map((r) => r.filter((_, k) => keep[k])), next = { ...i, text: text(name, left) } as Item;
    const size = free ? usualSize(next) : [i.w, heightFor(next)] as const, to = { ...(next.text !== i.text ? { text: next.text } : {}), ...(size[0] !== i.w || size[1] !== i.h ? { w: size[0], h: size[1] } : {}) };
    if (Object.keys(to).length) commit([{ set: i.id, to }], gesture);
  }
  document.querySelector<HTMLCanvasElement>("#board")!.focus({ preventScroll: true });
  tell("select", "paint");
}

/** Columns as wide as their words, within reason. What is longer ends in dots until somebody is in the cell. */
function columns(rows: string[][]): string {
  const [f] = faceOf("plain", "words", false), size = narrow() ? 16 : 14.5, wide = (t: string) => [...t].reduce((a, c) => a + f.wide(c), 0) * size + 20;
  const each = rows[0]!.slice(0, -1).map((_, k) => Math.ceil(Math.max(k ? 70 : 92, Math.min(k ? 150 : 180, Math.max(...rows.map((r) => wide(tint(r[k]!)[0])))))));
  return `grid-template-columns: 20px ${each.map((w) => `minmax(${w}px, ${w}fr)`).join(" ")} 34px`;
}
function draw(): void {
  const i = now();
  if (!i || !open) return closeNumbers();
  const { name, rows } = read(i.text), { head } = chartOf(i), all = grown(rows), o = open;
  o.fields = [];
  const title = h("input", { class: "title", value: name, placeholder: "Title", "aria-label": "Title", spellcheck: false }) as HTMLInputElement;
  const anew = () => (o.goes ? (o.goes = false) : (o.gesture = newId("w")));
  title.addEventListener("focus", anew);
  title.addEventListener("input", () => put((rows) => rows, title.value));
  const goal = h("input", { value: i.goal, placeholder: "none", "aria-label": "Goal: a number, or a number and its name such as 20: Break even", spellcheck: false }) as HTMLInputElement;
  goal.addEventListener("focus", anew);
  goal.addEventListener("input", () => {
    const words = goal.value.trim(), i = now(), fine = !words || !!number(words, false);
    goal.classList.toggle("wrong", !fine);
    if (i && fine && words !== i.goal) commit([{ set: i.id, to: { goal: words } }], o.gesture);
  });
  const table = h("div", { class: "cells", role: "grid", style: columns(all) });
  all.forEach((row, n) => {
    const line: HTMLInputElement[] = [], last = n === rows.length;
    const dot = h("button", { class: "line", tabIndex: -1, disabled: last, "aria-label": `Row ${n + 1}: colour, more, less`, title: "This row", on: (e: Event) => { enter(o.id, n, 0); buttons.line(e.currentTarget as HTMLElement, "below", now()!, "row"); } }, h("i", {}));
    table.append(dot);
    row.forEach((words, k) => {
      const f = h("input", { class: `${n === 0 && head ? "head" : ""} ${k === 0 ? "name" : ""} ${last || k === row.length - 1 ? "more" : ""}`, value: tint(words)[0], spellcheck: false, "aria-label": `Row ${n + 1}, column ${k + 1}`, enterKeyHint: "next" }) as HTMLInputElement;
      f.addEventListener("focus", () => { enter(o.id, n, k); anew(); });
      f.addEventListener("input", () => write(n, k, f.value));
      line.push(f);
      table.append(f);
    });
    o.fields.push(line);
  });
  marked(i);
  sheet.replaceChildren(
    h("div", { class: "top" }, title, h("button", { class: "round", "aria-label": "Another kind of chart, or a table", title: "Another kind of chart, or a table", on: (e: Event) => kindPop(e.currentTarget as HTMLElement, "below", now()!) }, icon(LINES.chart)), h("button", { class: "round", "aria-label": "Close the numbers", title: "Done (Esc)", on: closeNumbers }, icon("M5 5l10 10M15 5 5 15"))),
    h("div", { class: "scroll" }, table),
    h("div", { class: "foot" }, h("label", {}, "Goal", goal), h("small", {}, "Paste cells from Excel or Google Sheets")),
  );
}
/** The dots beside the rows wear their colours, and a sum that White works out stands in its empty cell. */
function marked(i: Item): void {
  const { rows } = read(i.text), c = chartOf(i);
  for (const r of c.rows) c.series.forEach((s, k) => { const f = open?.fields[r.at]?.[s.column]; if (f) f.placeholder = !rows[r.at]![s.column] ? r.said[k] ?? "" : ""; });
  sheet.querySelectorAll<HTMLElement>(".line i").forEach((d, n) => {
    const c = rows[n] && tint(rows[n]![0]!)[1];
    d.style.background = c ? chartInk(c === "aim" ? "one" : c) : "";
  });
}
/** The cell somebody is in now, or nothing. */
function here(): [number, number] | null {
  for (const [n, line] of (open?.fields ?? []).entries()) for (const [k, f] of line.entries()) if (f === document.activeElement) return [n, k];
  return null;
}
function go(row: number, column: number): void {
  const line = open?.fields[Math.max(0, Math.min(row, open.fields.length - 1))], f = line?.[Math.max(0, Math.min(column, line.length - 1))];
  if (!f) return;
  f.focus({ preventScroll: true });
  f.scrollIntoView({ block: "nearest", inline: "nearest" });
  f.select();
}

/** Changes the rows of the chart, and its name if there is a new one. */
function put(change: (rows: string[][]) => string[][], name?: string): void {
  const i = now();
  if (!i || !open) return;
  const was = read(i.text), next = text((name ?? was.name).replaceAll("\n", " "), change(was.rows));
  if (next === i.text) return;
  open.text = next;
  // What White picked stays the same kind while somebody works on its numbers.
  commit([{ set: i.id, to: { text: next, ...(i.style === "chart" ? { style: chartOf(i).kind } : {}) } }, ...renamed(i.id, i.text, next)], open.gesture);
}
function write(row: number, column: number, words: string): void {
  const f = open?.fields;
  put((rows) => {
    while (rows.length <= row) rows.push(rows[0]!.map(() => ""));
    if (rows[0]!.length <= column) rows.forEach((r) => { while (r.length <= column) r.push(""); });
    rows[row]![column] = reworded(rows[row]![column]!, words);
    return rows;
  });
  // In the last row or column: there is a new one after it.
  if (f && words && (row === f.length - 1 || column === f[0]!.length - 1)) again();
}
/** Builds the cells anew, and goes on where somebody was. */
function again(): void {
  const at = here(), f = at && open!.fields[at[0]]![at[1]]!, [from, to] = f ? [f.selectionStart, f.selectionEnd] : [0, 0], gesture = open?.gesture;
  draw();
  if (!at || !open) return;
  const next = open.fields[at[0]]?.[at[1]];
  if (!next) return;
  open.gesture = gesture!;
  open.goes = true;
  next.focus({ preventScroll: true });
  next.setSelectionRange(from, to);
}

sheet.addEventListener("keydown", (e) => {
  e.stopPropagation();
  const f = e.target as HTMLInputElement, at = here();
  if (e.key === "Escape") return e.preventDefault(), closeNumbers();
  if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "z") return e.preventDefault(), send({ t: "undo" });
  if (e.isComposing) return;
  // From the title into the cells.
  if (!at && f.classList.contains("title") && (e.key === "Enter" || e.key === "ArrowDown" || (e.key === "Tab" && !e.shiftKey))) return e.preventDefault(), go(chartOf(now()!).head ? 1 : 0, 0);
  if (!at) return;
  const [row, column] = at, all = f.selectionStart === 0 && f.selectionEnd === f.value.length, to = (r: number, c: number) => { e.preventDefault(); if (r >= 0 && c >= 0) go(r, c); };
  const wide = open!.fields[0]!.length - 1, high = open!.fields.length - 1;
  if (e.key === "Enter") to(Math.min(high, Math.max(0, row + (e.shiftKey ? -1 : 1))), column);
  else if (e.key === "Tab") {
    // After the last number comes the next row, as in every table.
    const next = e.shiftKey ? column - 1 : column + 1;
    if (next < 0) to(row - 1, wide - 1);
    else if (next >= wide && column < wide) to(Math.min(high, row + 1), 0);
    else to(row, Math.min(wide, next));
  } else if (e.key === "ArrowUp") to(row - 1, column);
  else if (e.key === "ArrowDown") to(Math.min(high, row + 1), column);
  else if (e.key === "ArrowLeft" && !e.shiftKey && (all || f.selectionEnd === 0)) to(row, column - 1);
  else if (e.key === "ArrowRight" && !e.shiftKey && (all || f.selectionStart === f.value.length)) to(row, Math.min(wide, column + 1));
  else if ((e.key === "Backspace" || e.key === "Delete") && all && !f.value) e.preventDefault();
});
sheet.addEventListener("paste", (e) => {
  const at = here(), words = e.clipboardData?.getData("text/plain") ?? "";
  if (!at || !/[\t\n]/.test(words.trim())) return;
  e.preventDefault();
  e.stopPropagation();
  const cells = cellsOf(words), [row, column] = at;
  put((rows) => {
    const high = Math.max(rows.length, row + cells.length), wide = Math.max(rows[0]!.length, column + Math.max(...cells.map((r) => r.length)));
    const out = Array.from({ length: Math.min(high, 2000) }, (_, n) => Array.from({ length: Math.min(wide, 60) }, (_, k) => rows[n]?.[k] ?? ""));
    cells.forEach((r, n) => r.forEach((c, k) => { if (out[row + n]?.[column + k] !== undefined) out[row + n]![column + k] = c.trim(); }));
    return out;
  });
  again();
});
// What is typed into it is nobody else's business.
for (const n of ["keyup", "copy", "cut", "pointerdown", "wheel"]) sheet.addEventListener(n, (e) => e.stopPropagation());

let last = "";
/** Beside the chart where there is room, and on a phone below it. */
function place(first = false): void {
  const i = now();
  if (!i || !open) return;
  sheet.classList.toggle("low", narrow());
  // On a phone it takes the place of the dock.
  document.body.classList.toggle("numbered", narrow());
  const seen = window.visualViewport, below = seen ? Math.max(0, innerHeight - seen.height - seen.offsetTop) : 0;
  if (narrow()) {
    const high = Math.round(Math.min(330, (innerHeight - below) * 0.48));
    Object.assign(sheet.style, { left: "0", top: "auto", bottom: `${below}px`, height: `${high}px` });
    const key = `${open.id} ${below}`;
    if (last === key && !first) return;
    last = key;
    // The chart in what is left above it.
    const room = innerHeight - below - high - 84, zoom = Math.min(1.15, (innerWidth - 32) / i.w, Math.max(60, room - 16) / i.h);
    return goTo({ x: i.x + i.w / 2 - innerWidth / 2 / zoom, y: i.y + i.h / 2 - (72 + room / 2) / zoom, zoom });
  }
  Object.assign(sheet.style, { bottom: "auto", height: "auto" });
  const [x, y] = toScreen(i.x, i.y), [right, bottom] = toScreen(i.x + i.w, i.y + i.h), w = sheet.offsetWidth, tall = sheet.offsetHeight, m = 14, gap = 24;
  const floor = document.querySelector("#dock")!.getBoundingClientRect().top - 12;
  let left = right + gap;
  if (left + w > innerWidth - m && x - gap - w >= m) left = x - gap - w;
  else if (left + w > innerWidth - m && first) {
    // No room on either side: the board makes some.
    const by = left + w - innerWidth + m;
    goTo({ ...view, x: view.x + by / view.zoom });
    left -= by;
  }
  sheet.style.left = `${Math.max(m, Math.min(innerWidth - w - m, left))}px`;
  sheet.style.top = `${Math.max(66, Math.min(y, floor - tall, Math.max(bottom - tall, 66)))}px`;
}
window.visualViewport?.addEventListener("resize", () => place());
addEventListener("resize", () => place());
on("view", () => (place(), hand.holds || rest(null, null)));
on(["items", "select"], () => {
  if (!open) return;
  const i = now();
  // Turned into something else, gone, or something else is chosen now.
  if (!i || !isChart(i) || !selection.has(open.id) || selection.size > 1) return closeNumbers();
  if (i.text === open.text) return marked(i);
  // Somebody else wrote, or a step was undone.
  open.text = i.text;
  const { rows, name } = read(i.text), all = grown(rows), f = open.fields;
  if (all.length !== f.length || all[0]!.length !== f[0]!.length) return again();
  all.forEach((r, n) => r.forEach((c, k) => { const words = tint(c)[0]; if (f[n]![k]!.value !== words) f[n]![k]!.value = words; }));
  const title = sheet.querySelector<HTMLInputElement>(".title")!;
  if (title.value !== name) title.value = name;
  marked(i);
});

// Marks under the pointer

export interface Spot {
  row: number;
  series: number;
  /** Where the mark ends, from the corner of the chart, for whoever wants to pull it. */
  x: number;
  y: number;
}
/** The mark at a place in the chart. `ends`: only where it can be pulled. */
export function markAt(i: Item, x: number, y: number, reach: number, ends = false): Spot | null {
  const p = planOf(i), c = chartOf(i), s = p.scale;
  if (c.kind === "line" && s) {
    const row = Math.floor((x - s.from) / s.slot), r = c.rows[row], mid = s.from + (row + 0.5) * s.slot;
    let best: Spot | null = null, far = ends ? reach : 26;
    r?.values.forEach((v, series) => {
      if (v === null) return;
      const at = s.zero + v * s.per, d = ends ? Math.hypot(mid - x, at - y) : Math.abs(at - y);
      if (d <= far) [best, far] = [{ row, series, x: mid, y: at }, d];
    });
    return best;
  }
  let near: Spot | null = null, far = Infinity;
  for (const m of p.marks) {
    // Sums follow from what comes before them.
    if (m.row < 0 || (ends && c.kind === "waterfall" && m.row > 0 && c.rows[m.row]!.total)) continue;
    const [a, b, w, high] = m.at as [number, number, number, number], value = c.rows[m.row]!.values[m.series] ?? 0;
    if (m.what === "dot") {
      const d = Math.hypot(a - x, b - y);
      if (!ends && d <= Math.max(w, reach) && d < far) [near, far] = [{ row: m.row, series: m.series, x: a, y: b }, d];
    } else if (m.what === "arc") {
      const d = Math.hypot(x - a, y - b), t = (Math.atan2(x - a, b - y) / (2 * Math.PI) + 1) % 1;
      if (!ends && d <= w && d >= high && t >= m.at[4]! && t <= m.at[5]!) return { row: m.row, series: m.series, x, y };
    } else if (m.what === "bar") {
      // A thin one is as wide as a finger needs it, and an empty one is found where it would begin.
      const more = Math.max(0, reach / 2 - (s?.across ? high : w) / 2), whole = c.kind === "share" || !s;
      const end: [number, number] = whole ? [a + w / 2, b] : s.across ? [value < 0 ? a : a + w, b + high / 2] : [a + w / 2, value < 0 ? b + high : b];
      const along = s?.across ? y >= b - more && y <= b + high + more : x >= a - more && x <= a + w + more, d = s?.across ? Math.abs(x - end[0]) : Math.abs(y - end[1]);
      if (!along) continue;
      if (ends ? !whole && d <= reach && d < far : s?.across ? x >= a - reach && x <= a + w + reach : y >= b - reach && y <= b + high + reach) {
        if (!ends && x >= a && x <= a + w && y >= b && y <= b + high) return { row: m.row, series: m.series, x: end[0], y: end[1] };
        if (d < far) [near, far] = [{ row: m.row, series: m.series, x: end[0], y: end[1] }, d];
      }
    }
  }
  return near;
}

const tip = h("div", { id: "tip", hidden: true });
document.body.append(tip);
/** Says the name and the number of a mark, beside it. */
export function rest(i: Item | null, at: Spot | null): void {
  const same = hand.id === (at ? i!.id : "") && (!at || (hand.row === at.row && hand.series === at.series));
  if (!at || !i) {
    tip.hidden = true;
    if (!same) Object.assign(hand, { id: "", row: -1, series: -1, spot: null }), tell("paint");
    return;
  }
  const c = chartOf(i), r = c.rows[at.row];
  if (!r) return rest(null, null);
  Object.assign(hand, { id: i.id, row: at.row, series: at.series, spot: [at.x, at.y] });
  const many = c.series.length > 1, dots = c.kind === "dots", name = [many && !dots ? c.series[at.series]?.name : "", r.name].filter(Boolean).join(", ");
  const parts = c.kind === "share" || c.kind === "ring", sum = c.rows.reduce((a, r) => a + Math.max(0, r.values[0] ?? 0), 0);
  const said = dots ? `${r.said[0]}, ${r.said[at.series]}` : `${r.said[at.series]}${parts && sum ? ` (${Math.round(((r.values[0] ?? 0) / sum) * 100)}%)` : ""}`;
  tip.replaceChildren(h("b", {}, said), ...(name ? [" ", h("span", {}, name)] : []));
  tip.hidden = false;
  const [x, y] = toScreen(i.x + at.x, i.y + at.y), w = tip.offsetWidth, tall = tip.offsetHeight;
  tip.style.left = `${Math.max(8, Math.min(innerWidth - w - 8, x - w / 2))}px`;
  tip.style.top = `${y - tall - 16 < 8 ? y + 18 : y - tall - 16}px`;
  if (!same) tell("paint");
}

/** Pulls the end of a mark to another number, in round steps. With the command key in fine ones. */
export function pull(i: Item, at: Spot, x0: number, y0: number, push: (ops: Op[], last?: boolean) => void): { move(x: number, y: number, e: PointerEvent): void; end(x: number, y: number, e: PointerEvent): void; cancel(): void } {
  const from = { ...i }, c = chartOf(from), s = planOf(from).scale as Scale, r = c.rows[at.row]!, was = r.values[at.series] ?? 0;
  let words = i.text;
  hold([i.id]);
  holdAxis(from);
  hand.holds = true;
  const to = (x: number, y: number, e: PointerEvent, last = false) => {
    const by = ((s.across ? x - x0 : y - y0) / s.per), step = e.metaKey || e.ctrlKey ? s.step / 10 : s.step;
    // Moved a little and back again, it is what it was.
    let v = Math.abs(by * s.per) < 2 ? was : Math.round((was + by) / step) * step;
    v = Number(v.toFixed(9));
    // A step of a stack keeps its side.
    if (c.kind === "stacked" && v < 0 !== was < 0 && was) v = 0;
    words = withNumber(from, at.row, at.series, v, step);
    push([{ set: i.id, to: { text: words, ...(from.style === "chart" ? { style: c.kind } : {}) } }], last);
    const now = items.get(i.id);
    if (now) rest(now, markNear(now, at));
  };
  const done = () => {
    letGo();
    hand.holds = false;
    hold([]);
    tell("paint", "items");
  };
  return {
    move: (x, y, e) => to(x, y, e),
    end: (x, y, e) => { if (words !== i.text || Math.hypot(x - x0, y - y0) * view.zoom > 2) to(x, y, e, true); done(); },
    cancel: () => { push([{ set: i.id, to: { text: from.text } }], true); done(); },
  };
}
/** The same mark after a change. */
function markNear(i: Item, at: Spot): Spot {
  const s = planOf(i).scale, c = chartOf(i), v = c.rows[at.row]?.values[at.series] ?? 0;
  if (c.kind === "line" && s) return { ...at, y: s.zero + v * s.per };
  const m = planOf(i).marks.find((m) => m.what === "bar" && m.row === at.row && m.series === at.series);
  if (!m || !s) return at;
  const [x, y, w, high] = m.at as [number, number, number, number];
  return s.across ? { ...at, x: v < 0 ? x : x + w, y: y + high / 2 } : { ...at, x: x + w / 2, y: v < 0 ? y + high : y };
}
/** The words of a chart with one other number. In a waterfall the sums after it go along. */
export function withNumber(i: Item, row: number, series: number, v: number, step: number): string {
  const c = chartOf(i), { name, rows } = read(i.text), column = c.series[series]!.column;
  const set = (k: number, v: number) => {
    const at = c.rows[k]!.at, old = rows[at]![column]!, words = tint(old)[0], said = number(words, c.format.comma);
    // Steps that are written without a sign stay so.
    const bare = said && c.kind === "waterfall" && said.v > 0 && (c.rows[k]!.values[series] ?? 0) < 0;
    rows[at]![column] = reworded(old, rewrite(words, bare ? Math.abs(v) : v, step, c));
  };
  if (c.kind === "waterfall") {
    let [was, is] = [0, 0];
    c.rows.forEach((r, k) => {
      const old = r.values[0], next = k === row ? v : old;
      if (typeof old !== "number" || typeof next !== "number") return;
      if (!r.total) return void ([was, is] = [was + old, is + next]);
      const fits = k > 0 && Math.abs(old - was) <= Math.abs(old) * 0.006 + 1e-9;
      if (!fits || k === row) return void ([was, is] = [old, next]);
      if (is !== was && number(tint(rows[r.at]![column]!)[0], c.format.comma)) set(k, Number(is.toFixed(9)));
      [was, is] = [old, Number(is.toFixed(9))];
    });
  }
  set(row, v);
  return text(name, rows);
}
/** Whether a click at this height is about the name of a chart. */
export const onName = (i: Item, y: number) => { const name = read(i.text).name; return !!name && y - i.y < height(nameRows(i, name)) + fontSize("text", i.size) * 0.2; };
