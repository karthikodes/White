// Charts. A chart is a table shown another way: its style says which way, and its numbers stay rows. This file reads the numbers
// as people write them, finds out what is a head, a series and a total, and picks a kind where nobody named one. plot.ts works
// out where everything goes. Mirrors src/chart.rs; a test keeps the two equal.
import type { Item, Style } from "./look.ts";
import { inline, leadOf } from "./rich.ts";
import { read as readTable, tint } from "./table.ts";

export type ChartKind = "bars" | "columns" | "stacked" | "line" | "share" | "ring" | "dots" | "waterfall" | "number" | "compare" | Drawn;
/** Kinds that the program draws with ECharts. */
export type Drawn = "funnel" | "sankey" | "heatmap" | "radar" | "treemap" | "sunburst" | "candles" | "boxplot" | "gauge" | "custom";
/** What a chart can be. `chart` picks one of them. */
export const KINDS: ChartKind[] = ["columns", "bars", "line", "stacked", "share", "ring", "waterfall", "dots", "number", "compare"];
export const DRAWN: Drawn[] = ["funnel", "sankey", "heatmap", "radar", "treemap", "sunburst", "candles", "boxplot", "gauge", "custom"];
const STYLES: Style[] = [...KINDS, "chart", ...DRAWN];
export const isStyle = (s: Style) => STYLES.includes(s);

/** A number out of a cell, and how it was written. */
export interface Read {
  v: number;
  /** What stands before it, such as `$`, and after it, such as `%` or ` kg`. */
  lead: string;
  tail: string;
  decimals: number;
  /** The sign between thousands, if there was one. */
  group: string | null;
  /** What a word behind it makes of it, such as 1000 for `k`, and where its digits stand. */
  times: number;
  from: number;
  to: number;
}
const MONEY = "$€£¥₹₩₽₺₿฿₫₴₦₱¢";
const BEFORE = ["usd", "eur", "gbp", "chf", "inr", "jpy", "cny", "aud", "cad", "rs", "kr", "us", "about", "approx", "circa", "ca", "around", "nearly", "almost", "over", "under", "up", "down", "to"];
const isDigit = (c: string | undefined) => c !== undefined && c >= "0" && c <= "9";
const isLetter = (c: string | undefined) => c !== undefined && /\p{Alphabetic}/u.test(c);
const isSpace = (c: string | undefined) => c !== undefined && /[\p{White_Space}]/u.test(c);

/** The words without their signs. */
const bare = (text: string) => text.split("\n").map((t) => t.trimStart()).map((t) => inline(t.slice(leadOf(t)?.[1] ?? 0)).map((l) => l[0]).filter((c) => !(c >= "\ue000" && c <= "\ue0ff")).join("")).join("\n");
const plainly = (c: string) => bare(tint(c)[0]).split(/\s+/).filter(Boolean).join(" ");

/** Runs of digits from `at` on, as where they begin and how long they are, and the signs between them. */
function runs(c: string[], at: number, only: boolean): { runs: [number, number][]; seps: string[] } {
  const digits = (from: number) => { let n = 0; while (isDigit(c[from + n])) n++; return n; };
  const runs: [number, number][] = [[at, digits(at)]], seps: string[] = [];
  for (;;) {
    const [from, long] = runs[runs.length - 1]!, end = from + long, s = c[end];
    if (s === undefined) break;
    const next = digits(end + 1), thin = " \u00a0\u202f\u2009'\u2019".includes(s);
    // A space or a high comma only stands between thousands.
    if (!(thin ? next === 3 && long >= 1 && long <= 3 && (runs.length === 1 || long === 3) : (s === "," || s === ".") && next > 0)) break;
    runs.push([end + 1, next]);
    if (!(thin && only)) seps.push(s);
  }
  return { runs, seps };
}
/** Whether a cell can only be meant the continental way, 1.284,50 (1), or only the other way, 1,284.50 (-1). */
function way(words: string): number {
  const c = [...words], at = c.findIndex(isDigit);
  // Days and versions have points, too.
  if (at < 0 || !number(words, false)) return 0;
  const { runs: all, seps } = runs(c, at, true), comma = seps.includes(","), point = seps.includes(".");
  if (!comma && !point) return 0;
  if (comma && point) return seps[seps.length - 1] === "," ? 1 : -1;
  // Twice the same sign stands between thousands.
  if (seps.length > 1) return all.slice(1).some((r) => r[1] !== 3) ? 0 : comma ? -1 : 1;
  return all[all.length - 1]![1] !== 3 ? (comma ? 1 : -1) : 0;
}

/** The number a cell begins with: "$2,140", "3.5k", "12 %", "1 284", "(300)" or "about 5". `comma`: decimals stand after a
 * comma. Nothing for words, dates and versions. */
export function number(words: string, comma: boolean): Read | null {
  const c = [...bare(words).trim()];
  let at = 0, minus = false, paren = false, lead = "";
  for (;;) {
    const s = c[at];
    if (s === undefined) return null;
    if (isDigit(s) || ((s === "." || s === ",") && isDigit(c[at + 1]))) break;
    if (isLetter(s)) {
      let word = "";
      for (let k = at; isLetter(c[k]); k++) word += c[k];
      if (!BEFORE.includes(word.toLowerCase())) return null;
      const long = [...word].length;
      at += long;
      if (long < 4 && /^\p{Uppercase}+$/u.test(word)) lead += word;
      continue;
    }
    if (s === "-" || s === "\u2212" || s === "\u2013") minus = true;
    else if (s === "(") paren = true;
    else if (MONEY.includes(s)) lead += s;
    else if (isSpace(s)) lead += lead && !lead.endsWith(" ") ? " " : "";
    else if (!"+~\u2248<>=.".includes(s)) return null;
    at++;
  }
  const whole = isDigit(c[at]);
  let all: [number, number][], seps: string[];
  if (whole) ({ runs: all, seps } = runs(c, at, false));
  else {
    let n = 0;
    while (isDigit(c[at + 1 + n])) n++;
    [all, seps] = [[[at, 0], [at + 1, n]], ["."]];
  }
  const text = (r: [number, number]) => c.slice(r[0], r[0] + r[1]).join("");
  let int = text(all[0]!), part = "", group: string | null = null;
  const marks = seps.filter((s) => s === "," || s === "."), mixed = marks.includes(",") && marks.includes(".");
  for (const [k, s] of seps.entries()) {
    const r = all[k + 1]!, last = k + 1 === seps.length, sign = s === "," || s === ".";
    const decimal = !sign ? false : !whole ? true : mixed ? last && marks.filter((m) => m === s).length === 1 : marks.length > 1 ? false : r[1] !== 3 || all[0]![1] > 3 || int === "0" || (s === ",") === comma;
    if (decimal) part = text(r);
    // 1.2.3 is a version and 01.02.2025 a day.
    else if (r[1] !== 3) return null;
    else {
      int += text(r);
      group = isSpace(s) ? " " : s;
    }
  }
  let v = Number(`${int}.${part}0`);
  const end = all[all.length - 1]!, start = at, stop = end[0] + end[1];
  at = stop;
  const two = (at: number) => (c[at] === ":" && isDigit(c[at + 1]) && isDigit(c[at + 2]) ? Number(c[at + 1]) * 10 + Number(c[at + 2]) : null);
  const m = part ? null : two(at);
  if (m !== null) {
    v += m / 60;
    at += 3;
    const s = two(at);
    if (s !== null) {
      v += s / 3600;
      at += 3;
    }
  }
  if ((c[at] === "/" || c[at] === "-") && isDigit(c[at + 1]) && c.slice(at).filter((s) => s === c[at]).length > 1) return null;
  const apart = isSpace(c[at]);
  let from = at, word = "";
  while (isSpace(c[from])) from++;
  for (let k = from; isLetter(c[k]); k++) word += c[k];
  const money = [...lead].some((c) => MONEY.includes(c)), low = word.toLowerCase();
  const times = word === "k" || word === "K" ? 1e3 : word === "M" ? 1e6 : word === "m" && money && !apart ? 1e6 : low === "b" && money && !apart ? 1e9
    : ["tsd", "thousand"].includes(low) ? 1e3 : ["mn", "mio", "mln", "million", "millions"].includes(low) ? 1e6 : ["bn", "mrd", "billion", "billions"].includes(low) ? 1e9 : 1;
  const tail = c.slice(times > 1 ? from + [...word].length : at).filter((s) => !(paren && s === ")")).join("").trimEnd();
  v = v * times * (minus || paren ? -1 : 1);
  return Math.abs(v) < 1e15 ? { v, lead, tail, decimals: part.length, group, times, from: start, to: stop } : null;
}

/** The words of a cell with another number in them, written in the same way: "$2,140" becomes "$2,200", "3.5k" becomes "3.6k". */
export function rewrite(cell: string, v: number, step: number, c: Chart): string {
  const n = number(cell, c.format.comma), a = Math.abs(v);
  if (!n) return plain(v, 3, { ...c.format, group: "" }).replace(/^(?=.)/, v < 0 ? "-" : "");
  let digits = 0;
  while (digits < 4 && Math.abs((step / n.times) * 10 ** digits - Math.round((step / n.times) * 10 ** digits)) > 1e-6) digits++;
  const old = [...bare(cell).trim()], bracket = old[0] === "(" && v >= 0, now = a / n.times;
  const words = fixed(now, Math.max(n.decimals, digits), { ...c.format, group: n.group ?? (Math.abs(n.v / n.times) < 1000 ? c.format.group : "") });
  const before = old.slice(bracket ? 1 : 0, n.from).filter((s) => !"-\u2212\u2013".includes(s) && (s !== "+" || v > 0)).join(""), after = old.slice(n.to).filter((s) => !bracket || s !== ")").join("");
  return (v < 0 && old[0] !== "(" ? "-" : "") + before + words + after;
}

/** How numbers of a chart are said that nobody wrote: at an axis, and sums. */
export interface Format {
  lead: string;
  tail: string;
  group: string;
  comma: boolean;
  decimals: number;
}
/** With so many digits after the point, and a sign between thousands. */
function fixed(v: number, digits: number, f: Format): string {
  const p = 10 ** digits, n = Math.floor(Math.abs(v) * p + 0.5 + 1e-9), whole = String(Math.floor(n / p));
  let out = "";
  for (let k = 0; k < whole.length; k++) out += (k && (whole.length - k) % 3 === 0 ? f.group : "") + whole[k];
  return digits ? out + (f.comma ? "," : ".") + String(n - Math.floor(n / p) * p).padStart(digits, "0") : out;
}
/** Without zeros that say nothing. */
const plain = (v: number, digits: number, f: Format) => (digits ? fixed(v, digits, f).replace(/0+$/, "").replace(/[.,]+$/, "") : fixed(v, 0, f));
const wear = (v: number, words: string, f: Format) => (v < 0 && /[1-9]/.test(words) ? "-" : "") + f.lead + words + f.tail;
/** A sum: 97, 12.3K, 1.2M. */
export function say(v: number, f: Format): string {
  const a = Math.abs(v), [per, sign] = a >= 999_950_000 ? [1e9, "B"] as const : a >= 999_950 ? [1e6, "M"] as const : a >= 1e4 ? [1e3, "K"] as const : [1, ""] as const;
  return wear(v, plain(v / per, per > 1 ? 1 : Math.min(3, f.decimals), f) + sign, f);
}
/** `63000` as `63,000`. Shorter numbers, and those that have their signs already, stay as they are. */
export function thousands(words: string, sign: string): string {
  const m = words.match(/^(\D*)(\d{5,})(.*)$/su);
  if (!m || /[\p{L}\p{N}.,_/:#]$/u.test(m[1]!) || /^(?:[/:-]|[.,]\d{3}(?!\d))/.test(m[3]!)) return words;
  return m[1] + m[2]!.replace(/\B(?=(\d{3})+$)/g, sign) + m[3];
}
/** How many digits stand behind the point. */
export const digitsOf = (said: string, f: Format) => { const at = said.lastIndexOf(f.comma ? "," : "."); return at < 0 ? 0 : Math.min(3, said.slice(at + 1).match(/^\d*/)![0].length); };
/** With so many digits, also if the last ones are zeros: 2.20. */
export const exactly = (v: number, digits: number, f: Format) => (Math.abs(v) >= 1e4 ? say(v, f) : wear(v, fixed(v, digits, f), f));
/** The same with all its digits: 36,900. */
export const fully = (v: number, f: Format) => wear(v, plain(v, Math.min(3, f.decimals), f), f);
/** The numbers of an axis, all of one kind. */
export function ticks(all: number[], step: number, f: Format): string[] {
  const most = Math.max(0, ...all.map(Math.abs)), [per, sign] = most >= 1e9 ? [1e9, "B"] as const : most >= 1e6 ? [1e6, "M"] as const : most >= 1e4 ? [1e3, "K"] as const : [1, ""] as const;
  let digits = 0;
  while (digits < 6 && ((step / per) * 10 ** digits + 1e-6) % 1 > 1e-5) digits++;
  return all.map((v) => (v === 0 ? wear(0, "0", f) : wear(v, fixed(v / per, digits, f) + sign, f)));
}

export interface Series {
  name: string;
  /** A colour in braces behind its name. */
  tint: string | null;
  /** The column of the table it is in. */
  column: number;
}
export interface Line {
  name: string;
  /** A colour in braces, `aim` or `hurts`. */
  tint: string | null;
  /** The row of the table it is in. */
  at: number;
  /** For each series: the number, nothing for an empty cell or words. */
  values: (number | null)[];
  /** The same as it is written. */
  said: string[];
  tints: (string | null)[];
  /** Stands on the ground in a waterfall. */
  total: boolean;
}
export interface Chart {
  /** What it is drawn as, never `chart`. */
  kind: ChartKind;
  name: string;
  series: Series[];
  rows: Line[];
  goal: [at: number, words: string] | null;
  format: Format;
  /** Whether the first row is the head. */
  head: boolean;
}
export const isAim = (r: Line) => r.tint === "aim" || r.tints.includes("aim");
export const isAimed = (c: Chart) => c.rows.some(isAim);

const TIMES = new Set(("today yesterday tomorrow now this last next am pm week day month year quarter hour weekend " +
  "jan january januar enero janvier feb february februar febrero mar march maerz märz marzo mars apr april abril avril may mai mayo jun june juni junio juin " +
  "jul july juli julio juillet aug august agosto août sep sept september septiembre septembre oct october okt oktober octubre octobre nov november noviembre novembre " +
  "dec december dez dezember dic diciembre " +
  "mon monday montag lunes lundi tue tues tuesday dienstag martes mardi wed wednesday mittwoch miércoles mercredi thu thur thurs thursday donnerstag jueves jeudi " +
  "fri friday freitag viernes vendredi sat saturday samstag sábado samedi sun sunday sonntag domingo dimanche morning noon afternoon evening night midnight spring summer autumn fall winter").split(" "));
const allDigits = (p: string) => /^[0-9]+$/.test(p);
/** "Jan", "Q3 2025", "2025-01-03", "Week 12", "8:30": something that has an order in time. A number alone only below a head such as "Day". */
export function isTime(words: string, counted: boolean): boolean {
  const low = words.toLowerCase(), parts = low.split(/[\p{White_Space}\-/.,:'\u2019\u2013]/u).filter(Boolean);
  const sure = (p: string) => {
    const at = p.search(/[0-9]/), a = at < 0 ? p : p.slice(0, at), b = at < 0 ? "" : p.slice(at), end = p.replace(/^[0-9]+/, "");
    return /^(19|20)[0-9][0-9]$/.test(p) || TIMES.has(p) || (["q", "h", "w", "kw", "cw", "wk", "fy"].includes(a) && allDigits(b) && b.length < 5) || (p.length > end.length && ["am", "pm", "h"].includes(end));
  };
  const clock = low.includes(":") && parts.every(allDigits) && parts.length > 1, some = parts.some(sure);
  return parts.length > 0 && (some || counted || clock) && parts.every((p) => sure(p) || (allDigits(p) && (p.length < 3 || (p.length === 4 && some))));
}
/** Four digits that are most likely a year. */
const yearlike = (words: string) => /^(19|20)[0-9][0-9]$/.test(words.trim());
const TOTALS = ["total", "sum", "result", "end", "net", "balance", "gesamt", "summe", "ergebnis"];
const LEFT = ["profit", "margin", "left", "remaining", "remainder", "income", "earnings", "surplus", "loss", "gewinn", "rest", "today", "now", "closing", "final"];
const namedAs = (words: string, list: string[]) => words.toLowerCase().split(/[^\p{Alphabetic}\p{Number}]/u).some((w) => list.includes(w));
/** A row called Total, or one marked with `= `. */
const isTotal = (words: string) => words.startsWith("= ") || TOTALS.includes(words.trim().toLowerCase());

/** Whether the first row of a table only names its columns. */
function headed(rows: string[][], comma: boolean): boolean {
  const has = (c: string) => number(tint(c)[0], comma) !== null, year = (c: string) => yearlike(tint(c)[0]), [first, ...later] = rows[0]!;
  if (!later.length || (later.every((c) => !c) && first)) return false;
  if (!later.some(has)) return true;
  // Years over the columns are names, not numbers.
  return rows.slice(1).some((r) => r.slice(1).some((c) => has(c) && !year(c))) && (later.every((c) => !has(c) || year(c)) || (!first && later.length > 1));
}
const continental = (rows: string[][]) => rows.reduce((a, r) => a + r.slice(1).reduce((b, c) => b + way(tint(c)[0]), 0), 0) > 0;

const classics = new WeakMap<Item, { key: string; is: boolean }>();
/** Bars as they were before there were other charts: two columns without a head, drawn as boxes with their numbers in them.
 * Boards that have them look as they always did. */
export function isClassic(i: Item): boolean {
  if (i.style !== "bars" || i.goal) return false;
  const old = classics.get(i);
  if (old?.key === i.text) return old.is;
  const { rows } = readTable(i.text), comma = continental(rows), wide = rows[0]!.length;
  const is = wide < 3 && (wide < 2 || (!headed(rows, comma) && !rows.some((r) => (number(tint(r[1]!)[0], comma)?.v ?? 0) < 0)));
  classics.set(i, { key: i.text, is });
  return is;
}
/** Whether a table is drawn as a chart. */
export const isChart = (i: Item) => i.kind === "table" && isStyle(i.style) && !isClassic(i);

/** One that the program draws. */
export const isDrawn = (i: Item) => i.kind === "table" && DRAWN.includes(i.style as Drawn);

/** A table that is shown as rows and columns. */
export const isGrid = (i: Item) => i.kind === "table" && !isChart(i);
/** Whether there are numbers in a table that a chart could show. */
export const hasNumbers = (i: Item) => i.kind === "table" && chartOf({ style: "chart", goal: "", text: i.text }).rows.some((r) => r.values.some((v) => v !== null));

/** Signs for steps that are written without any, so that they lead from the first number to the last: 900, 320, 280, 90, 60, 270.
 * Only if there is just one way. */
function signs(v: number[]): number[] | null {
  const steps = v.length - 2;
  if (steps < 1 || steps > 12 || v.some((v) => v < 0)) return null;
  const last = v[v.length - 1]!, near = Math.max(0, ...v) * 1e-6 + 1e-9;
  let one = -1;
  for (let m = 0; m < 1 << steps; m++) {
    let sum = v[0]!;
    for (let k = 0; k < steps; k++) sum += (m >> k) & 1 ? -v[k + 1]! : v[k + 1]!;
    if (Math.abs(sum - last) > near) continue;
    if (one >= 0) return null;
    one = m;
  }
  return one < 0 ? null : Array.from({ length: steps }, (_, k) => ((one >> k) & 1 ? -1 : 1));
}
/** Whether these numbers go up and down from the first to the last, and that was meant. */
function leads(rows: Line[]): boolean {
  const v = rows.map((r) => r.values[0]!), last = v.length - 1;
  if (v.length < 3 || v.some((v) => v === null)) return false;
  const end = rows[last]!.name, sum = v.slice(0, last).reduce((a, b) => a + b, 0), near = Math.max(0, ...v.map(Math.abs)) * 0.006;
  if (v.slice(1, last).some((v) => v < 0)) return Math.abs(sum - v[last]!) <= near || isTotal(end);
  return v[last]! < v[0]! && last < 8 && (namedAs(end, LEFT) || isTotal(end)) && signs(v) !== null;
}
function pick(rows: Line[], series: Series[], corner: string, format: Format): ChartKind {
  const full = rows.filter((r) => r.values.some((v) => v !== null)), one = series.length === 1;
  if (!series.length) return "columns";
  if (full.length === 1 && one) return "number";
  const counted = isTime(corner, false);
  if (full.length > 2 && rows.every((r) => isTime(r.name, counted))) return "line";
  if (one && leads(rows)) return "waterfall";
  const of = (k: number) => full.map((r) => r.values[k]!).filter((v) => v !== null);
  if (one && full.length > 1 && full.length <= 10) {
    const v = of(0);
    if (v.every((v) => v > 0) && Math.abs(v.reduce((a, b) => a + b, 0) - 100) <= (format.tail.trim() === "%" ? 1.5 : 0.05)) return "share";
  }
  if (series.length === 2 && full.length > 2 && !series.some((s) => yearlike(s.name) || isTime(s.name, false))) {
    // Two numbers of one kind stand side by side. Of two kinds, such as a price and a rating, they make a place.
    const [a, b] = [0, 1].map((k) => Math.max(0, ...of(k).map(Math.abs))) as [number, number];
    if (series[0]!.name && Math.max(a, b) >= 2.5 * Math.min(a, b)) return "dots";
  }
  return full.length <= 6 && rows.every((r) => [...r.name].length <= 10) ? "columns" : "bars";
}

const known = new Map<string, Chart>();
export function chartOf(i: Pick<Item, "style" | "goal" | "text"> & { snug?: boolean }): Chart {
  const key = `${i.snug ? 1 : 0}|${i.style}|${i.goal}|${i.text}`;
  let chart = known.get(key);
  if (!chart) {
    if (known.size > 500) known.clear();
    known.set(key, (chart = make(i)));
  }
  return chart;
}
const GOALS = ["goal", "target", "ziel"];
function make(i: Pick<Item, "style" | "goal" | "text"> & { snug?: boolean }): Chart {
  const { name, rows } = readTable(i.text), comma = continental(rows), head = headed(rows, comma), body = rows.slice(head ? 1 : 0), wide = rows[0]!.length;
  const names = (k: number) => (head ? plainly(rows[0]![k]!) : "");
  const series: Series[] = [];
  for (let k = 1; k < wide; k++) if (body.some((r) => number(tint(r[k]!)[0], comma))) series.push({ name: names(k), tint: head ? tint(rows[0]![k]!)[1] : null, column: k });
  if (!series.length && wide > 1) series.push({ name: names(1), tint: null, column: 1 });
  // A column that says `Goal` and the same number in every row is the goal, not one more thing to compare.
  let aimed: [number, string] | null = null;
  const place = !i.goal && series.length > 1 && !DRAWN.includes(i.style as Drawn) ? series.findIndex((s) => GOALS.includes(s.name.toLowerCase())) : -1;
  if (place >= 0) {
    const { name, column } = series[place]!, said = body.filter((r) => r.some((c) => c)).map((r) => r[column]!), all = said.map((t) => number(tint(t)[0], comma)?.v);
    if (all[0] !== undefined && all.every((v) => v === all[0])) series.splice(place, 1), (aimed = [all[0], `${name} ${plainly(said[0]!)}`]);
  }
  const lines: Line[] = [], found: Read[] = [];
  body.forEach((r, n) => {
    if (r.every((c) => !c)) return;
    const read = series.map((s) => number(tint(r[s.column]!)[0], comma)), name = plainly(r[0]!);
    found.push(...read.filter((r) => r !== null));
    lines.push({
      total: isTotal(name), name: name.startsWith("= ") ? name.slice(2) : name, tint: tint(r[0]!)[1], at: n + (head ? 1 : 0),
      values: read.map((r) => r?.v ?? null), said: series.map((s) => plainly(r[s.column]!)), tints: series.map((s) => tint(r[s.column]!)[1]),
    });
  });
  const same = (of: "lead" | "tail") => (found.length && found.every((r) => r[of] === found[0]![of]) ? found[0]![of] : ""), tail = same("tail");
  const format: Format = {
    lead: same("lead"), tail: [...tail.trim()].length < 3 ? tail : "", group: found.find((r) => r.group)?.group ?? (comma ? "." : ","), comma,
    decimals: Math.max(0, ...found.map((r) => (Math.abs(r.v) < 1e4 ? r.decimals : 0))),
  };
  if (i.snug) for (const r of lines) r.said = r.said.map((t) => thousands(t, format.group));
  const cut = i.goal.indexOf(": "), n = cut < 0 ? i.goal : i.goal.slice(0, cut), words = cut < 0 ? "" : i.goal.slice(cut + 2), at = number(n, comma);
  const less = lines.some((r) => r.values.some((v) => v !== null && v < 0)), s = i.style;
  const kind = s === "chart" ? pick(lines, series, head ? rows[0]![0]! : "", format)
    // Parts of a whole have one series and nothing below zero.
    : (s === "share" || s === "ring") && less ? "bars" : (s === "share" || s === "ring") && series.length > 1 ? "stacked"
    : (s === "dots" || s === "stacked") && series.length < 2 ? "columns" : s === "waterfall" && series.length > 1 ? "columns" : s === "compare" && series.length < 2 ? "bars" : s as ChartKind;
  const chart: Chart = { kind, name, series, rows: lines, goal: aimed ?? (at && [at.v, words ? words.trim() : `Goal ${n.trim()}`]), format, head };
  if (kind === "waterfall" && series.length) steps(chart);
  if ((kind === "share" || kind === "ring") && lines.length > 2 && series.length) {
    // The sum of the others is not one more part.
    const last = lines[lines.length - 1]!, sum = lines.slice(0, -1).reduce((a, r) => a + (r.values[0] ?? 0), 0), v = last.values[0]!;
    if (last.total && (v === null || Math.abs(v - sum) <= sum * 0.006)) lines.pop();
  }
  return chart;
}
/** Which rows stand on the ground, and which way steps go that have no sign. */
function steps(c: Chart): void {
  const v = c.rows.map((r) => r.values[0]!), s = v.some((v) => v === null) || c.rows.slice(0, -1).some((r) => r.total) ? null : signs(v);
  s?.forEach((s, k) => (c.rows[k + 1]!.values[0]! *= s));
  let now = 0;
  c.rows.forEach((r, k) => {
    const near = 1e-9 + Math.abs(r.values[0] ?? 0) * 0.006;
    // A total that nobody worked out yet.
    if (r.total && r.values[0] === null && k > 0) [r.values[0], r.said[0]] = [now, fully(now, c.format)];
    const v = r.values[0]!;
    if (v === null) return;
    // What is called Profit stands on the ground also when it is no longer the sum: then one sees that.
    r.total = k === 0 || r.total || (k + 1 === c.rows.length && c.rows.length > 2 && (Math.abs(v - now) <= near || namedAs(r.name, LEFT)));
    now = r.total ? v : now + v;
  });
}
