// Where everything in a chart goes: give it a chart and a size, get marks and words as plain numbers. It knows no colours, only
// names for them, and it is the same in every look: letters are as wide as in the look where they are widest. A label that does
// not fit is left out. It is never cut, and never on top of another one or of a line. Mirrors src/plot.rs; a test keeps the two equal.
import { nameOf } from "./snug.ts";
import { aim } from "./wise.ts";
import { DRAWN, chartOf, digitsOf, exactly, fully, isAim, isChart, isAimed, say, ticks, type Chart, type Line, type Drawn } from "./chart.ts";
import { blank, fontSize, up, type Font, type Item, type Rect, type Role } from "./look.ts";
import { LOOKS, faceIn } from "./paint.ts";
import { height, rows as layout, type Row } from "./rich.ts";
import { key } from "./table.ts";

/** Something drawn. What the numbers in `at` are depends on what it is:
 * `bar` x, y, w, h and the side that is round (0 none, 1 top, 2 right, 3 bottom, 4 left, 5 all of a large one, 6 all) · `chip` x, y,
 * size · `dash` and `line` points · `wash` a closed shape · `dot` x, y, r · `arc` x, y, outer and inner radius, from and to in turns,
 * whether it is alone · `rule` and `goal` two points · `arrow` x, y, size, and the way it points (0 up, 1 right, 2 down). */
export interface Mark {
  what: "bar" | "chip" | "dash" | "line" | "wash" | "dot" | "arc" | "rule" | "goal" | "arrow";
  /** `one`, `rest`, `s0` to `s5`, `up`, `down`, `hurts`, or a colour as it stands in braces. */
  ink: string;
  at: number[];
  /** The row and the series it stands for, -1 for none. */
  row: number;
  series: number;
}
/** Some words. `y` is their middle, and `x` their beginning, middle or end (`side` 0, 0.5 or 1). */
export interface Label {
  text: string;
  x: number;
  y: number;
  side: number;
  size: number;
  role: Role;
  bold: boolean;
  /** `text`, `soft`, or `on ` with the ink they stand on. */
  ink: string;
  /** How wide they are at most. */
  w: number;
}
/** How a number becomes a place, for whoever pulls a mark: along x or not, where zero is, how far one is, and in which steps. */
export interface Scale {
  across: boolean;
  zero: number;
  per: number;
  step: number;
  /** Where the first row begins, and how much room each has, along the other side. Nothing for places in a field. */
  from: number;
  slot: number;
}
export interface Plan {
  marks: Mark[];
  labels: Label[];
  scale: Scale | null;
}

const grow = (r: Rect, by: number): Rect => ({ x: r.x - by, y: r.y - by, w: r.w + 2 * by, h: r.h + 2 * by });
const touch = (a: Rect, b: Rect) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
const spot = (x: number, y: number, r: number): Rect => ({ x: x - r, y: y - r, w: 2 * r, h: 2 * r });
const boxOf = (m: Mark): Rect => ({ x: m.at[0]!, y: m.at[1]!, w: m.at[2]!, h: m.at[3]! });
const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));
const sum = (all: number[]) => all.reduce((a, b) => a + b, 0);
const most = (all: number[]) => all.reduce((a, b) => Math.max(a, b), 0);
export function rectOf(l: Label): Rect {
  const h = l.size * (l.role === "heading" ? 1.3 : 1.12);
  return { x: l.x - l.w * l.side, y: l.y - h / 2, w: l.w, h };
}

/** How wide some words are in the look where they are widest. */
export function wide(text: string, size: number, role: Role, bold: boolean, font: Font): number {
  let widest = 0;
  for (const look of ["day", "notebook"] as const) {
    const [f, scale] = faceIn(LOOKS[look], font, role, bold);
    let units = 0;
    for (const c of text) units += f.wide(c);
    widest = Math.max(widest, units * size * scale);
  }
  return widest;
}

interface Axis {
  lo: number;
  hi: number;
  step: number;
}
/** Round steps from the lowest to the highest, about `count` of them. */
function axis(min: number, max: number, count: number, whole: boolean): Axis {
  const raw = (max > min ? max - min : 1) / count;
  let p = 1;
  while (p * 10 <= raw) p *= 10;
  while (p > raw) p /= 10;
  let step = [1, 2, 2.5, 5, 10].map((k) => k * p).find((s) => s >= raw) ?? 10 * p;
  if (whole && step < 1) step = 1;
  const lo = Math.floor(min / step + 1e-9) * step, hi = Math.ceil(max / step - 1e-9) * step;
  return { lo, hi: hi > lo ? hi : lo + step, step };
}
const ticksOf = (a: Axis) => Array.from({ length: Math.round((a.hi - a.lo) / a.step) + 1 }, (_, k) => (Math.round(a.lo / a.step) + k) * a.step);
/** Round steps for somebody who pulls a mark: each a few points of the screen. */
const pull = (a: Axis, per: number, whole: boolean) => axis(0, a.hi - a.lo, Math.max(1, ((a.hi - a.lo) * per) / 4), whole).step;
/** Whether numbers are so close to each other, and so far from zero, that a line would look flat above zero. */
const far = (min: number, max: number) => ((min > 0 && max - min < 0.3 * max) || (max < 0 && max - min < -0.3 * min)) && max > min;

/** Whether a line from `a` to `b` goes through a rectangle (Liang and Barsky). */
function crosses(ax: number, ay: number, bx: number, by: number, r: Rect): boolean {
  let from = 0, to = 1;
  for (const [p, q] of [[ax - bx, ax - r.x], [bx - ax, r.x + r.w - ax], [ay - by, ay - r.y], [by - ay, r.y + r.h - ay]] as const) {
    if (p === 0) {
      if (q < 0) return false;
    } else if (p < 0) from = Math.max(from, q / p);
    else to = Math.min(to, q / p);
  }
  return from < to;
}
function through(points: number[], r: Rect): boolean {
  for (let k = 2; k < points.length; k += 2) if (crosses(points[k - 2]!, points[k - 1]!, points[k]!, points[k + 1]!, r)) return true;
  return false;
}

/** The most series and parts that have a colour of their own. */
export const MOST = 6;
type Part = [ink: string, name: string, said: string, value: number, row: number];

class Pen {
  out: Plan = { marks: [], labels: [], scale: null };
  c: Chart;
  w: number;
  h: number;
  /** How high the name is, with everything else below it. */
  top: number;
  /** Letters and distances, compared with a table of the usual size. */
  s: number;
  font: Font;
  /** Pulled by somebody now. */
  held: boolean;
  /** What it was laid out along. */
  axis: Axis | null = null;
  range: [number, number] = [0, 0];
  constructor(c: Chart, i: Item, top: number) {
    this.held = !!held.id && held.id === i.id;
    [this.c, this.w, this.h, this.top, this.s, this.font] = [c, i.w, i.h, top, scaleOf(i), i.font];
  }
  mark(what: Mark["what"], ink: string, at: number[], row = -1, series = -1): void {
    this.out.marks.push({ what, ink, at, row, series });
  }
  wide(text: string, size: number, bold = false): number {
    return wide(text, size * this.s, "words", bold, this.font);
  }
  label(text: string, x: number, y: number, side: number, size: number, bold: boolean): Label {
    return { text, x, y, side, size: size * this.s, role: "words", bold, ink: bold ? "text" : "soft", w: this.wide(text, size, bold) };
  }
  /** Whether there is room for some words: inside of the chart, and beside all others. */
  free(l: Label): boolean {
    const r = rectOf(l), room = { x: r.x - 2, y: r.y, w: r.w + 4, h: r.h };
    return !!l.text && r.x >= -0.05 && r.y >= this.top - 0.05 && r.x + r.w <= this.w + 0.05 && r.y + r.h <= this.h + 0.05 && this.out.labels.every((o) => !touch(rectOf(o), room));
  }
  put(l: Label): boolean {
    const free = this.free(l);
    if (free) this.out.labels.push(l);
    return free;
  }
  /** The colour of a series, or of a mark that has one of its own. */
  ink(row: Line | null, k: number): string {
    const many = this.c.series.length > 1, no = (t: string | null | undefined) => (t && t !== "aim" ? t : null);
    const own = no(row?.tints[k] ?? (many ? null : row?.tint)) ?? no(this.c.series[k]!.tint);
    if (own) return own;
    if (many) return k < MOST ? `s${k}` : "rest";
    return !isAimed(this.c) || !row || isAim(row) ? "one" : "rest";
  }
  /** Which colour is which series, below the name. Says where that ends. */
  key(line: boolean): number {
    const { s, c } = this, all = c.series.slice(0, MOST).map((d, k): [string, string] => [this.ink(null, k), d.name]);
    if (c.series.length > MOST) all.push(["rest", c.series.length === MOST + 1 ? c.series[MOST]!.name : "Other"]);
    if (c.series.length < 2 || all.every((a) => !a[1])) return this.top;
    let x = 0, row = 0;
    const found: [string, string, number, number][] = [];
    for (const [ink, name] of all) {
      if (!name) continue;
      const long = this.wide(name, 13.5);
      if (x > 0 && x + 20 * s + long > this.w) [x, row] = [0, row + 1];
      found.push([ink, name, x, row]);
      x += 40 * s + long;
    }
    // In a very low chart the marks matter more than their names.
    const high = 22 * s * (row + 1);
    if (this.h - this.top - high < 104 * s) return this.top;
    for (const [ink, name, x, row] of found) {
      const y = this.top + (14 + 22 * row) * s;
      if (!this.put(this.label(name, x + 20 * s, y, 0, 13.5, false))) continue;
      if (line) this.mark("dash", ink, [x, y, x + 14 * s, y]);
      else this.mark("chip", ink, [x, y - 6 * s, 12 * s]);
    }
    return this.top + high;
  }
  /** The names of rows below their places, on several lines if that helps, or only some of them: how many lines, and for each row which. */
  names(left: number, slot: number): [number, string[][]] {
    const rows = this.c.rows, n = rows.length, lines = this.h - this.top > 170 * this.s ? 3 : 1;
    const broken = rows.map((r) => this.broken(r.name, slot - 8 * this.s, 12.5, false, lines)), there = rows.filter((r) => r.name).length;
    if (broken.filter((b) => b.length).length * 3 >= there * 2) return [Math.max(1, ...broken.map((b) => b.length)), broken];
    const long = rows.map((r) => this.wide(r.name, 12.5));
    // Every second, third ... name, always with the last one.
    for (let every = 2; every <= n; every++) {
      let end = -Infinity, fits = true;
      for (let k = 0; k < n && fits; k++) {
        if ((n - 1 - k) % every || !rows[k]!.name) continue;
        const w = long[k]!, x = Math.max(0, Math.min(left + (k + 0.5) * slot - w / 2, this.w - w));
        fits = x >= end + 10 * this.s && w <= this.w;
        end = x + w;
      }
      if (fits) return [1, rows.map((r, k) => ((n - 1 - k) % every === 0 && r.name ? [r.name] : []))];
    }
    return [1, rows.map(() => [])];
  }
  /** Words on at most `most` lines, or nothing if they do not fit. No word is cut. */
  broken(text: string, room: number, size: number, bold: boolean, most: number): string[] {
    const lines: string[] = [];
    for (const word of text.split(" ")) {
      if (!word) continue;
      if (this.wide(word, size, bold) > room) return [];
      const last = lines.length - 1, joined = `${lines[last]} ${word}`;
      if (last >= 0 && this.wide(joined, size, bold) <= room) lines[last] = joined;
      else lines.push(word);
    }
    return lines.length > most ? [] : lines;
  }
  below(names: string[][], left: number, slot: number, base: number): void {
    names.forEach((lines, k) => lines.forEach((t, n) => {
      const l = this.label(t, left + (k + 0.5) * slot, base + (14.5 + 15 * n) * this.s, 0.5, 12.5, false);
      l.x = Math.max(Math.min(l.x, this.w - l.w / 2), l.w / 2);
      this.put(l);
    }));
  }
  /** The line of a goal, with gaps where words stand. */
  goalLine(ax: number, ay: number, bx: number, by: number): void {
    const flat = ay === by, near = this.out.labels.map((l) => grow(rectOf(l), 1.5)).filter((r) => (flat ? r.y < ay && r.y + r.h > ay : r.x < ax && r.x + r.w > ax));
    const gaps = near.map((r): [number, number] => (flat ? [r.x, r.x + r.w] : [r.y, r.y + r.h])).sort((a, b) => a[0] - b[0]);
    let from = flat ? ax : ay;
    const to = flat ? bx : by;
    for (const [lo, hi] of [...gaps, [to, to]] as [number, number][]) {
      const end = Math.min(lo, to);
      if (end - from > 3) this.mark("goal", "soft", flat ? [from, ay, end, ay] : [ax, from, ax, end]);
      from = Math.max(from, hi);
    }
  }
  /** The same quiet lines and numbers for everything that stands on an axis to the left. */
  rules(a: Axis, left: number, y: (v: number) => number): void {
    const all = ticksOf(a), said = ticks(all, a.step, this.c.format);
    all.forEach((v, k) => {
      this.mark("rule", "", [left, y(v), this.w, y(v)]);
      this.put(this.label(said[k]!, left - 9 * this.s, y(v), 1, 12.5, false));
    });
  }
  gutter(a: Axis): number {
    return most(ticks(ticksOf(a), a.step, this.c.format).map((t) => this.wide(t, 12.5))) + 9 * this.s;
  }

  /** Columns, side by side or on top of each other, steps of a waterfall, and lines: everything with its names below. */
  upright(beside: boolean): void {
    const { s, c } = this, { kind, rows } = c, n = Math.max(1, rows.length), many = c.series.length;
    const line = kind === "line", stacked = kind === "stacked", steps = kind === "waterfall";
    // Numbers stand over the marks. Below a name they need a little more room than below the key.
    const under = this.key(line), top = under + (under > this.top ? 21 : 26) * s;
    // From where to where each mark goes.
    let now = 0;
    const spans = rows.map((r) => {
      let up = 0, down = 0;
      return r.values.map((v): [number, number] | null => {
        if (v === null) return null;
        if (steps) {
          const from = r.total ? 0 : now;
          now = from + v;
          return [from, now];
        }
        if (!stacked) return [0, v];
        const to = v < 0 ? (down += v) : (up += v);
        return [to - v, to];
      });
    });
    const there = spans.flat().filter((a) => a !== null), goal = c.goal && c.goal[0];
    let min = line ? Infinity : 0, max = line ? -Infinity : 0;
    for (const a of there) for (const v of line ? [a[1]] : a) [min, max] = [Math.min(min, v), Math.max(max, v)];
    if (min === Infinity) min = max = 0;
    if (goal !== null) [min, max] = [Math.min(min, goal), Math.max(max, goal)];
    const lifted = line && far(min, max);
    if (!lifted) [min, max] = [Math.min(min, 0), Math.max(max, 0)];
    const whole = c.format.decimals === 0;
    // Room to the right for the name of the goal, if it finds none in the chart.
    let name = c.goal && this.label(c.goal[1], 0, 0, 0, 13.5, true);
    if (name && name.w >= this.w * 0.45) name = null;
    let right = this.w - (name && beside ? name.w + 8 * s : 0);
    // The dot at the end of a line stays inside, however many rows there are.
    if (line) right -= Math.max(0, 7 * s - (right - 40 * s) / n / 2);
    // Numbers stand on the marks if there is room for all of them. Then no axis is needed.
    const thick = (slot: number) => (many > 1 && !stacked ? Math.min(20 * s * clamp(slot / (90 * s), 1, 1.8), (slot * 0.7) / many) : Math.min(30 * s * clamp(slot / (80 * s), 1, 1.8), slot * 0.72));
    const wideSlot = right / n, room = many > 1 ? thick(wideSlot) + 2 - 3 * s : wideSlot - 4 * s;
    const told = !line && !stacked && rows.every((r) => r.said.every((t) => this.wide(t, 13.5, true) <= room));
    const less = told && min < 0;
    let base = this.h - 26 * s, left = 0, lines: string[][] = [], a = axis(min, max, 3, whole);
    for (let k = 0; k < 2; k++) {
      const low = base - (less ? 16 * s : 0);
      // Without an axis nobody sees the steps, and small ones leave less room empty.
      a = axis(min, max, told ? 10 : clamp((low - top) / (55 * s), 2, 8), whole);
      left = told ? 0 : this.gutter(a);
      const [count, found] = this.names(left, (right - left) / n);
      base = this.h - (26 + 15 * (count - 1)) * s;
      lines = found;
    }
    if (this.held && held.axis) a = held.axis;
    this.axis = a;
    const low = base - (less ? 16 * s : 0), slot = (right - left) / n, per = Math.max(1, low - top) / (a.hi - a.lo), y = (v: number) => low - (v - a.lo) * per;
    this.out.scale = { across: false, zero: y(0), per: -per, step: pull(a, per, whole), from: left, slot };
    if (told) this.mark("rule", "", [0, y(0), right, y(0)]);
    else {
      this.rules(a, left, y);
      if (a.lo < 0 && a.hi > 0) this.mark("rule", "", [left, y(0), this.w, y(0)]);
    }
    const first = this.out.marks.length, mid = (k: number) => left + (k + 0.5) * slot;
    if (line) this.lines(mid, y, lifted);
    else {
      const t = thick(slot), between = Math.min(2, t * 0.1), across = many > 1 && !stacked ? many * t + (many - 1) * between : t, lifts: Label[] = [];
      let was: [number, number] | null = null;
      rows.forEach((r, n) => {
        const tops = spans[n]!.findLastIndex((v) => v !== null && v[1] > v[0]), lows = spans[n]!.findLastIndex((v) => v !== null && v[1] < v[0]);
        spans[n]!.forEach((span, k) => {
          if (!span) return;
          const [from, to] = span, x = mid(n) - across / 2 + (many > 1 && !stacked ? k * (t + between) : 0), hi = y(Math.max(from, to)), lo = y(Math.min(from, to));
          const ink = steps ? this.stepInk(r, to < from) : this.ink(r, k);
          // A thin gap between two that lie on each other. What is "Other" looks like one.
          const gap = stacked && from !== 0 && k <= MOST ? Math.min(2, (lo - hi) * 0.5) : 0;
          const side = stacked && k !== (to < from ? lows : tops) ? 0 : steps && !r.total ? 6 : to < from ? 3 : 1;
          if (was && steps) this.mark("rule", "", [was[0], was[1], x, was[1]]);
          was = [x + t, y(to)];
          this.mark("bar", ink, [x, to < from ? hi + gap : hi, t, lo - hi - gap, side], n, k);
          if (!stacked && (told || isAim(r))) {
            const down = to < 0 || (to < from && from <= 0);
            lifts.push(this.label(r.said[k]!, x + t / 2, down ? lo + 11.5 * s : hi - 11.5 * s, 0.5, 13.5, true));
          }
        });
        if (stacked && spans[n]!.some((v) => v)) {
          const hi = most(spans[n]!.map((v) => v?.[1] ?? 0)), all = r.values.reduce<number>((a, v) => a + (v ?? 0), 0);
          for (const t of [fully(all, c.format), say(all, c.format)]) {
            const l = this.label(t, mid(n), y(hi) - 11.5 * s, 0.5, 13.5, true);
            if (l.w <= slot - 2 && this.put(l)) break;
          }
        }
      });
      for (const l of lifts) {
        const r = rectOf(l);
        if (told || this.out.marks.every((m) => m.what !== "bar" || !touch(boxOf(m), r))) this.put(l);
      }
    }
    this.below(lines, left, slot, base);
    if (goal === null) return;
    const at = y(goal);
    if (name && beside) this.put({ ...name, x: right + 8 * s, y: at });
    else if (name) {
      const clear = (l: Label) => {
        const r = grow(rectOf(l), 1.5);
        return this.out.marks.slice(first).every((m) => (m.what === "bar" ? !touch(boxOf(m), r) : m.what === "dot" ? !touch(spot(m.at[0]!, m.at[1]!, m.at[2]! + 1), r) : m.what !== "line" || !through(m.at, r)));
      };
      const found = ([[left + 6 * s, 0, at - 11.5 * s], [right - 2 * s, 1, at - 11.5 * s], [left + 6 * s, 0, at + 11.5 * s], [right - 2 * s, 1, at + 11.5 * s]] as const).some(([x, side, y]) => {
        const l = { ...name, x, y, side };
        return clear(l) && this.put(l);
      });
      if (!found) {
        // There is no room for it in the chart, so it stands beside it.
        this.out = { marks: [], labels: [], scale: null };
        return this.upright(true);
      }
    }
    this.goalLine(left, at, right, at);
  }
  stepInk(r: Line, down: boolean): string {
    const own = r.tints[0] ?? r.tint;
    return own && own !== "aim" ? own : r.total ? "one" : down ? "down" : "up";
  }
  lines(mid: (k: number) => number, y: (v: number) => number, lifted: boolean): void {
    const { s, c } = this, { rows } = c, many = c.series.length, ends: [number, number, number, number][] = [];
    // The first series lies on top.
    for (let k = many - 1; k >= 0; k--) {
      const ink = many > 1 || c.series[k]!.tint ? this.ink(null, k) : "one";
      let run: [number, number, number][] = [];
      for (let n = 0; n <= rows.length; n++) {
        const v = rows[n]?.values[k] ?? null;
        if (v !== null) {
          run.push([n, mid(n), y(v)]);
          continue;
        }
        const a = run[0], b = run[run.length - 1], points = run.flatMap((p) => [p[1], p[2]]);
        // One alone between two gaps would not be seen as a line.
        if (a && b && run.length === 1) this.mark("dot", ink, [a[1], a[2], 4 * s], a[0], k);
        else if (a && b) {
          if (many === 1 && !lifted) this.mark("wash", ink, [...points, b[1], y(0), a[1], y(0)], -1, k);
          this.mark("line", ink, points, -1, k);
        }
        run = [];
      }
      const last = rows.findLastIndex((r) => r.values[k] !== null);
      if (k < MOST) rows.forEach((r, n) => {
        const v = r.values[k]!;
        if (v === null || (n !== last && !isAim(r))) return;
        this.mark("dot", ink, [mid(n), y(v), 5.5 * s], n, k);
        ends.push([n, k, mid(n), y(v)]);
      });
    }
    // The highest one first, so that it gets the place above it.
    ends.sort((a, b) => a[0] - b[0] || a[3] - b[3] || a[1] - b[1]);
    for (const [n, k, x, at] of ends) {
      for (const [dx, dy, side] of [[0, -16.5, 0.5], [0, 16.5, 0.5], [11, 0, 0]] as const) {
        const l = this.label(rows[n]!.said[k]!, x + dx * s, at + dy * s, side, 13.5, true), r = grow(rectOf(l), 1);
        const clear = this.out.marks.every((m) => (m.what === "line" ? !through(m.at, r) : m.what !== "dot" || (m.row === n && m.series === k) || !touch(spot(m.at[0]!, m.at[1]!, m.at[2]!), r)));
        // Below, the names of the rows begin.
        if (clear && r.y + r.h < this.h - 24 * s && this.put(l)) break;
      }
    }
  }

  /** Lying bars, with their names to the left. */
  lying(): void {
    const { s, c } = this, { rows } = c, many = c.series.length, n = Math.max(1, rows.length);
    let top = this.key(false) + 8 * s;
    const goal = this.h - top > 80 * s ? c.goal : null;
    if (goal) top += 19 * s;
    const whole = c.format.decimals === 0;
    let min = Math.min(0, goal?.[0] ?? 0), max = Math.max(0, goal?.[0] ?? 0);
    for (const r of rows) for (const v of r.values) if (v !== null) [min, max] = [Math.min(min, v), Math.max(max, v)];
    const said = (r: Line) => most(r.said.map((t, k) => (r.values[k] === null ? 0 : this.wide(t, 13.5, true)))) + 9 * s, room = Math.min(200 * s, this.w * 0.42);
    // With numbers beside the bars, or where they find no room, with an axis below.
    let told = true, low = 0, step = 0, each = 0, over = false, left = 0, after = 0, before = 0, names: string[][] = [];
    for (const way of [true, false]) {
      told = way;
      low = Math.max(top + 4, this.h - (told ? 4 : 24) * s);
      step = Math.min((low - top) / n, 52 * s * (many > 1 ? many : 1));
      each = Math.min((step * (many > 1 ? 0.78 : 0.61)) / many, (many > 1 ? 24 : 30) * s);
      const lines = clamp(Math.floor((step - 4 * s) / (15 * s)), 1, 3);
      names = rows.map((r) => this.broken(r.name, room, 13.5, false, lines));
      // Long names stand over their bars, where they have all the room.
      const thin = Math.min(22 * s, (step - 26 * s) / (many * 1.1));
      over = step >= 34 * s && (many < 2 || thin >= 15 * s) && rows.some((r, k) => !names[k]!.length && r.name);
      if (over) {
        each = thin;
        names = rows.map((r) => this.broken(r.name, this.w, 13.5, false, 1));
      }
      const long = most(names.flat().map((t) => this.wide(t, 13.5)));
      left = over || long === 0 ? 0 : long + 12 * s;
      [after, before] = told ? [most(rows.map(said)), min < 0 ? most(rows.map((r) => (r.values.some((v) => v !== null && v < 0) ? said(r) : 0))) : 0] : [0, 0];
      // Words that leave no room for bars are left out.
      if (this.w - left - after - before < this.w * 0.2) left = 0;
      // Letters that would touch each other are too many.
      if (this.w - left - after - before >= this.w * 0.2 && each * (many > 1 ? 1 : 1.64) >= 15 * s) break;
    }
    const from = left + before, right = this.w - after - (told ? 0 : 16 * s), a = this.held && held.axis ? held.axis : axis(min, max, clamp((right - from) / (110 * s), 1, 8), whole);
    // Without an axis the longest bar may take all the room.
    const [lo, hi] = this.held ? held.range : told ? [min, max > min ? max : min + 1] : [a.lo, a.hi];
    [this.axis, this.range] = [a, [lo, hi]];
    const per = Math.max(1, right - from) / (hi - lo), x = (v: number) => from + (v - lo) * per;
    this.out.scale = { across: true, zero: x(0), per, step: pull(a, per, whole), from: top, slot: step };
    if (!told) {
      const all = ticksOf(a), said = ticks(all, a.step, c.format);
      all.forEach((v, k) => {
        this.mark("rule", "", [x(v), top, x(v), low]);
        this.put(this.label(said[k]!, x(v), low + 13 * s, 0.5, 12.5, false));
      });
    } else if (min < 0) this.mark("rule", "", [x(0), top, x(0), top + step * n]);
    let end = -Infinity;
    rows.forEach((r, n) => {
      let mid = top + (n + 0.5) * step;
      const mine = names[n]!, high = mine.length * 15 * s;
      // Names that are too close leave some out.
      if (left > 0 && high > 0 && mid - high / 2 >= end) {
        const all = mine.map((t, k) => this.label(t, left - 12 * s, mid + (k - (mine.length - 1) / 2) * 15 * s, 1, 13.5, false));
        if (all.every((l) => this.free(l))) {
          this.out.labels.push(...all);
          end = mid + high / 2;
        }
      }
      const gap = Math.min(2, each * 0.1), tall = many * each + (many - 1) * gap;
      if (over) {
        const from = mid - (tall + 19 * s) / 2;
        if (mine[0]) this.put(this.label(mine[0], 0, from + 7 * s, 0, 13.5, false));
        mid = from + 19 * s + tall / 2;
      }
      r.values.forEach((v, k) => {
        if (v === null) return;
        const y = mid - tall / 2 + k * (each + gap), x0 = x(Math.min(0, v)), x1 = x(Math.max(0, v));
        this.mark("bar", this.ink(r, k), [x0, y, x1 - x0, each, v < 0 ? 4 : 2], n, k);
        if (told) this.put(this.label(r.said[k]!, v < 0 ? x0 - 9 * s : x1 + 9 * s, y + each / 2, v < 0 ? 1 : 0, 13.5, true));
      });
    });
    if (goal) {
      const l = this.label(goal[1], x(goal[0]), top - 10 * s, 0.5, 13.5, true);
      l.x = Math.max(Math.min(l.x, this.w - l.w / 2), l.w / 2);
      this.put(l);
      this.goalLine(x(goal[0]), top - 1, x(goal[0]), top + step * n);
    }
  }

  /** The parts of a whole: name, number as written, share. From the seventh on they are one. */
  parts(): Part[] {
    const { c } = this, out: Part[] = [], there = c.rows.map((r, n) => [n, r, r.values[0]] as const).filter((r): r is [number, Line, number] => typeof r[2] === "number");
    there.forEach(([n, r, v], k) => {
      const own = r.tints[0] ?? r.tint, ink = own && own !== "aim" ? own : !isAimed(c) || isAim(r) ? `s${k}` : "rest";
      if (k < MOST || there.length === MOST + 1) out.push([k < MOST ? ink : "rest", r.name, r.said[0]!, v, n]);
      else if (k === MOST) {
        const all = sum(there.slice(k).map((r) => r[2]));
        out.push(["rest", "Other", fully(all, c.format), all, -1]);
      }
    });
    return out;
  }
  /** Shares in whole parts of a hundred that make a hundred together. */
  static shares(all: number[]): number[] {
    const whole = sum(all);
    if (whole <= 0) return all.map(() => 0);
    const exact = all.map((v) => (v / whole) * 100), out = exact.map((v) => Math.floor(v + 1e-9)), less = exact.map((v) => Math.round((v - Math.floor(v + 1e-9)) * 1e6));
    const order = all.map((_, k) => k).sort((a, b) => less[b]! - less[a]! || a - b);
    for (const k of order.slice(0, Math.max(0, 100 - sum(out)))) out[k]!++;
    return out;
  }
  /** A list of colours, names and numbers. Each may go on below, and what finds no room is left out. */
  list(all: [ink: string, name: string, said: string][], area: Rect, columns: number, pitch: number): void {
    const { s } = this, gap = 28 * s, each = (area.w - gap * (columns - 1)) / columns;
    let y = area.y;
    for (let from = 0; from < all.length; from += columns) {
      const line = all.slice(from, from + columns), cells = line.map(([, name, said], k): [Label, string[]] => {
        const l = this.label(said, area.x + k * (each + gap) + each, 0, 1, 13.5, true);
        return [l, this.broken(name, each - 20 * s - l.w - 10 * s, 13.5, false, 4)];
      });
      const high = Math.max(1, ...cells.map((c) => c[1].length));
      if (y + (high - 1) * 16 * s + 8 * s > area.y + area.h) break;
      cells.forEach(([l, lines], k) => {
        const x = area.x + k * (each + gap);
        this.mark("chip", line[k]![0], [x, y - 6 * s, 12 * s]);
        lines.forEach((t, n) => this.put(this.label(t, x + 20 * s, y + n * 16 * s, 0, 13.5, false)));
        if (l.w < each - 20 * s) this.put({ ...l, y });
      });
      y += pitch + (high - 1) * 16 * s;
    }
  }
  /** How high such a list is with all its names. */
  listed(all: [ink: string, name: string, said: string][], w: number, columns: number, pitch: number): number {
    const { s } = this, each = (w - 28 * s * (columns - 1)) / columns, lines = all.map((a) => Math.max(1, this.broken(a[1], each - 30 * s - this.wide(a[2], 13.5, true), 13.5, false, 4).length));
    let high = 8 * s - pitch;
    for (let k = 0; k < all.length; k += columns) high += (Math.max(...lines.slice(k, k + columns)) - 1) * 16 * s + pitch;
    return high;
  }
  share(): void {
    const { s } = this, parts = this.parts(), values = parts.map((p) => p[3]), whole = sum(values), shares = Pen.shares(values), there = values.filter((v) => v > 0).length;
    const all = parts.map((p): [string, string, string] => [p[0], p[1], p[2]]), need = most(all.map((p) => this.wide(p[1], 13.5) + this.wide(p[2], 13.5, true))) + 32 * s;
    let columns = 1;
    while (columns < 3 && (this.w - 28 * s * columns) / (columns + 1) >= Math.max(need, 150 * s)) columns++;
    if (columns === 3 && all.length === 4) columns = 2;
    // Where it is low, names are worth more than a high bar.
    const long = Math.min(this.w, columns * 300 * s), top = this.top + 28 * s, gap = Math.min(3 * s, this.w / 60);
    const high = Math.min(Math.max(8, this.h - top), clamp(this.h - top - 21.5 * s - this.listed(all, long, columns, 27 * s), 18 * s, 46 * s));
    if (whole <= 0) this.mark("bar", "rest", [0, top, this.w, high, 5], -1, 0);
    let x = 0;
    parts.forEach(([ink, , , v, row], k) => {
      if (v <= 0) return;
      const w = (v / whole) * (this.w - gap * (there - 1));
      this.mark("bar", ink, [x, top, w, high, 5], row, 0);
      const l = this.label(`${shares[k]}%`, x + 11 * s, top + high / 2, 0, 15, true);
      l.ink = `on ${ink}`;
      if (l.w + 18 * s <= w && high > 18 * s) this.put(l);
      x += w + gap;
    });
    const y = top + high + 21.5 * s;
    this.list(all, { x: 0, y, w: long, h: this.h - y }, columns, 27 * s);
  }
  ring(): void {
    const { s } = this, parts = this.parts(), values = parts.map((p) => p[3]), whole = sum(values), shares = Pen.shares(values);
    const from = this.top + 20 * s, room = this.h - this.top - 28 * s, all = parts.map((p, k): [string, string, string] => [p[0], p[1], whole > 0 ? `${shares[k]}%` : p[2]]);
    // In a narrow one the names stand below.
    const below = this.w < 270 * s, r = Math.max(8, below ? Math.max(Math.min(this.w * 0.36, (room - 10 * s - this.listed(all, this.w, 1, 21 * s)) / 2), Math.min(room * 0.36, 26 * s)) : Math.min(this.w * 0.21, room / 2));
    const [x, y] = below ? [this.w / 2, from + r] : [r + 8 * s, from + room / 2], hole = r * 0.62;
    if (whole <= 0) this.mark("arc", "rest", [x, y, r, hole, 0, 1, 1], -1, 0);
    const alone = values.filter((v) => v > 0).length === 1 ? 1 : 0;
    let at = 0;
    for (const [ink, , , v, row] of parts) {
      if (v <= 0) continue;
      this.mark("arc", ink, [x, y, r, hole, at / whole, (at + v) / whole, alone], row, 0);
      at += v;
    }
    const unit = this.c.series[0]?.name ?? "", l = this.label(say(whole, this.c.format), x, y, 0.5, 21, true), under = this.label(unit, x, y + 13 * s, 0.5, 12.5, false);
    const both = !!unit && under.w <= hole * 1.7 && hole > 24 * s;
    if (both) l.y = y - 7 * s;
    if (l.w <= hole * 1.75 && l.size <= hole) {
      this.put(l);
      if (both) this.put(under);
    }
    const n = Math.max(1, all.length);
    if (below) {
      const y = from + 2 * r + 22 * s;
      return this.list(all, { x: 0, y, w: this.w, h: this.h - y }, 1, 21 * s);
    }
    // Many names in a low one stand in two columns.
    const beside = this.w - x - r - 36 * s, two = Math.min(460 * s, beside);
    if (this.listed(all, Math.min(260 * s, beside), 1, 18 * s) > this.h - this.top - 12 * s && beside >= 230 * s) {
      const start = Math.max(this.top + 12 * s, y - this.listed(all, two, 2, 21 * s) / 2 + 4 * s);
      return this.list(all, { x: x + r + 36 * s, y: start, w: two, h: this.h - start }, 2, 21 * s);
    }
    const left = x + r + 36 * s, wide = Math.min(260 * s, this.w - left);
    const more = sum(all.map((p) => Math.max(1, this.broken(p[1], wide - 30 * s - this.wide(p[2], 13.5, true), 13.5, false, 4).length) - 1));
    const pitch = clamp((room - more * 16 * s) / n, 18 * s, 30 * s), high = (n - 1) * pitch + more * 16 * s, start = Math.max(this.top + 12 * s, y - high / 2);
    this.list(all, { x: left, y: start, w: wide, h: this.h - start }, 1, pitch);
  }

  /** Two numbers against each other. The first series goes to the right, all others up. */
  dots(low: boolean): void {
    const { s, c } = this, { rows } = c, many = c.series.length, more = many > 2, top = more ? this.key(false) + 21 * s : this.top + 33 * s, base = this.h - (low ? 43 : 26) * s, whole = c.format.decimals === 0;
    const reach = (of: (r: Line) => (number | null)[]): [number, number] => {
      let min = Infinity, max = -Infinity;
      for (const r of rows) if (r.values[0] !== null) for (const v of of(r)) if (v !== null) [min, max] = [Math.min(min, v), Math.max(max, v)];
      return min === Infinity ? [0, 1] : far(min, max) ? [min, max] : [Math.min(min, 0), Math.max(max, 0)];
    };
    const [x0, x1] = reach((r) => [r.values[0]!]);
    let [y0, y1] = reach((r) => r.values.slice(1));
    if (c.goal) [y0, y1] = [Math.min(y0, c.goal[0]), Math.max(y1, c.goal[0])];
    const ay = axis(y0, y1, clamp((base - top) / (55 * s), 2, 8), whole), left = this.gutter(ay), ax = axis(x0, x1, clamp((this.w - left) / (110 * s), 1, 8), whole);
    const said = ticks(ticksOf(ax), ax.step, c.format), right = this.w - Math.max(16 * s, this.wide(said[said.length - 1] ?? "", 12.5) / 2);
    const px = Math.max(1, right - left) / (ax.hi - ax.lo), py = Math.max(1, base - top) / (ay.hi - ay.lo), x = (v: number) => left + (v - ax.lo) * px, y = (v: number) => base - (v - ay.lo) * py;
    this.out.scale = { across: false, zero: y(0), per: -py, step: pull(ay, py, whole), from: 0, slot: 0 };
    const found: [n: number, k: number, x: number, y: number, ink: string][] = [], aimed = isAimed(c);
    rows.forEach((r, n) => {
      for (let k = 1; k < many; k++) {
        const a = r.values[0]!, b = r.values[k]!;
        if (a === null || b === null) continue;
        const own = r.tint ?? r.tints[1];
        found.push([n, k, x(a), y(b), more ? this.ink(r, k) : own && own !== "aim" ? own : !aimed || isAim(r) ? "one" : "rest"]);
      }
    });
    const size = (found.length > 60 ? 4.5 : 6.5) * s, hit = (r: Rect) => found.some((d) => touch(spot(d[2], d[3], size), r));
    // What is right of the axis is named at its end, if nothing lies there.
    const across = this.label(c.series[0]!.name, this.w - 16 * s, low ? this.h - 8 * s : base - 12.5 * s, 1, 12.5, false);
    across.ink = "text";
    const named = !!across.text && across.w < right - left;
    if (named && !low && hit(grow({ ...rectOf(across), w: across.w + 20 * s }, 2))) {
      this.out = { marks: [], labels: [], scale: null };
      return this.dots(true);
    }
    this.rules(ay, left, y);
    ticksOf(ax).forEach((v, k) => this.put(this.label(said[k]!, x(v), base + 14.5 * s, 0.5, 12.5, false)));
    if (named && this.put(across)) this.mark("arrow", "text", [this.w - 6 * s, across.y, 10 * s, 1]);
    if (!more) {
      const l = this.label(c.series[many - 1]!.name, left + 14 * s, this.top + 12 * s, 0, 12.5, false);
      l.ink = "text";
      if (many > 1 && this.put(l)) this.mark("arrow", "text", [left + 5 * s, this.top + 12 * s, 10 * s, 0]);
    }
    for (const [n, k, x, y, ink] of found) this.mark("dot", ink, [x, y, size], n, k);
    const away = 5.5 * s + size;
    // Of very many only those that are lifted have their names.
    for (const [n, , x, y] of found) {
      if (found.length > 150 && !isAim(rows[n]!)) continue;
      for (const [dx, dy, side] of [[away, 0, 0], [-away, 0, 1], [0, -away - 3 * s, 0.5], [0, away + 3 * s, 0.5]] as const) {
        const l = this.label(rows[n]!.name, x + dx, y + dy, side, 13.5, false), r = grow(rectOf(l), 1);
        l.ink = "text";
        if (r.y + r.h < base && r.x > left && !hit(r) && this.put(l)) break;
      }
    }
    if (c.goal) {
      const at = y(c.goal[0]);
      for (const [x, side] of [[left + 6 * s, 0], [this.w - 2, 1]] as const) {
        const l = this.label(c.goal[1], x, at - 11.5 * s, side, 13.5, true);
        if (!hit(rectOf(l)) && this.put(l)) break;
      }
      this.goalLine(left, at, this.w, at);
    }
  }

  /** Two numbers for each name, and a small bar for how much the first is ahead of the second. */
  compare(): void {
    const { s, c } = this, { rows, series, format: f } = c, n = Math.max(1, rows.length), head = series.slice(0, 2).some((k) => k.name) ? 21 * s : 0, top = this.top + 8 * s + head, step = Math.min((this.h - 4 * s - top) / n, 46 * s);
    if (step < 15 * s) return;
    const by = (r: Line) => { const [p, q] = r.values; return typeof p === "number" && typeof q === "number" ? p - q : null; };
    const furthest = rows.reduce((a, r) => Math.max(a, Math.abs(by(r) ?? 0)), 0), size = 14;
    // As many digits as the two numbers have. Where less is better, less is green.
    const words = (r: Line, v: number) => (v === 0 ? "=" : `${v > 0 ? "+" : "-"}${exactly(Math.abs(v), Math.max(...r.said.slice(0, 2).map((t) => digitsOf(t!, f))), f)}`), less = aim(c.name) < 0 ? -1 : 1;
    const long = (of: (r: Line) => string, bold: boolean) => most(rows.map((r) => this.wide(of(r), size, bold))), title = (k: number) => this.wide(series[k]!.name, 12.5);
    const a = Math.max(long((r) => r.said[0]!, true), title(0)), b = Math.max(long((r) => r.said[1]!, false), title(1)), d = long((r) => { const v = by(r); return v === null ? "" : words(r, v); }, true), gap = 16 * s;
    // Names and numbers get what they need, and the bars at least a fifth.
    const longest = Math.min(long((r) => r.name, false), Math.max(this.w - a - b - d - 4 * gap - this.w * 0.2, this.w * 0.2)), room = Math.max(0, this.w - longest - a - b - d - 4 * gap);
    // Where there is little room only the two numbers stand, and where there is none nothing does.
    const narrow = room < 26 * s, free = narrow ? 0 : room, name = narrow ? this.w - a - b - 2 * gap : longest;
    if (narrow && name < this.w * 0.15) return;
    // Names stand near their numbers, and what is left is for the bars.
    const more = Math.min(free * 0.12, 40 * s), bar = free - more, first = name + gap + more + a, second = first + gap + b, from = second + gap;
    if (head) for (const [k, x] of [[0, first], [1, second]] as const) this.put(this.label(series[k]!.name, x, this.top + 8 * s + head * 0.4, 1, 12.5, false));
    rows.forEach((r, n) => {
      const y = top + (n + 0.5) * step, t = this.broken(r.name, name + more, size, false, 1)[0];
      if (t !== undefined) this.put({ ...this.label(t, 0, y, 0, size, false), ink: "text" });
      for (const [k, x, bold] of [[0, first, true], [1, second, false]] as const) this.put(this.label(r.said[k]!, x, y, 1, size, bold));
      const v = by(r);
      if (v === null || narrow) return;
      const ink = v * less < 0 ? "down" : "up", l = furthest > 0 ? Math.max(2 * s, (Math.abs(v) / furthest) * bar) : 2 * s, high = 9 * s;
      this.mark("bar", ink, [from, y - high / 2, l, high, l > high ? 6 : 0], n, 0);
      this.put({ ...this.label(words(r, v), this.w, y, 1, size, true), ink: v === 0 ? "soft" : `${ink} words` });
    });
  }

  /** The last number, large, and how it got there. */
  number(): void {
    const { s, c } = this, { rows, format: f } = c, there = rows.map((r, n) => [n, r.values[0]] as const).filter((r): r is [number, number] => typeof r[1] === "number");
    if (!there.length) return;
    const [n, now] = there[there.length - 1]!, said = rows[n]!.said[0]!, big = (size: number) => wide(said, size, "heading", false, this.font);
    let size = Math.min(58 * s, (this.h - this.top) * 0.45);
    const long = big(size);
    if (long > this.w) size *= this.w / long;
    if (size < 11 * s) return;
    const y0 = this.top + 8 * s + size * 0.75;
    this.put({ text: said, x: 0, y: y0, side: 0, size, role: "heading", bold: false, ink: "text", w: big(size) });
    let below = y0 + size * 0.72 + 9 * s, words = "", turn: number | null = null;
    if (there.length > 1) {
      const [k, was] = there[there.length - 2]!, by = now - was, a = Math.abs(by);
      // Parts of a hundred change by points.
      const much = f.tail.trim() === "%" ? `${say(a, { ...f, lead: "", tail: "" })} point${a === 1 ? "" : "s"}` : was > 0 ? `${Math.floor((a / was) * 100 + 0.5 + 1e-9)}%` : say(a, f);
      words = `${by === 0 ? "the same as" : `${much} on`} ${rows[k]!.name || "the one before"}`;
      turn = by === 0 ? null : by > 0 ? 0 : 2;
    } else if (rows[n]!.name && rows[n]!.name !== c.name) words = rows[n]!.name;
    if (c.goal) words = words ? `${words}, ${c.goal[1].toLowerCase()}` : c.goal[1];
    const from = turn === null ? 0 : 16 * s, lines = this.broken(words, this.w - from, 15, false, 2);
    lines.forEach((t, k) => {
      if (this.put(this.label(t, from, below + k * 18 * s, 0, 15, false)) && k === 0 && turn !== null) this.mark("arrow", "soft", [6 * s, below, 11 * s, turn]);
    });
    below += Math.max(1, lines.length) * 18 * s;
    const top = below + 6 * s;
    let base = this.h - 10 * s;
    if (there.length < 3 || base - top < 18 * s) return;
    base = Math.min(base, top + 70 * s);
    const v = there.map((p) => p[1]), lo = v.reduce((a, b) => Math.min(a, b)), hi = v.reduce((a, b) => Math.max(a, b)), end = v.length - 1;
    const y = (v: number) => (hi > lo ? base - ((v - lo) / (hi - lo)) * (base - top) : (top + base) / 2), x = (k: number) => 2 + (k * (this.w - 10 * s)) / end;
    this.mark("line", "rest", v.flatMap((v, k) => [x(k), y(v)]), -1, 0);
    this.mark("dot", "one", [x(end), y(now), 5.5 * s], n, 0);
  }
}

/** The name of a chart is a heading over it, as that of a table. */
export const nameRows = (i: Item, name: string, w = i.w): Row[] => (name ? layout({ ...blank("cell", "text"), text: i.snug ? nameOf(name)[0] : name, size: i.size, font: i.font, snug: i.snug }, w, i.snug ? "name" : "heading") : []);
const scaleOf = (i: Item) => fontSize("text", i.size) / fontSize("text", "m");

/** While somebody pulls a mark the axis stays as it was, or the mark would run away from the hand. */
export const held = { id: "", axis: null as Axis | null, range: [0, 0] as [number, number] };
/** By what goes in, so that the same chart is laid out once, also where items are copied for a level that stands open. */
const plans = new Map<string, Plan>();
export function planOf(i: Item): Plan {
  const key = `${i.snug}|${i.style}|${i.w}|${i.h}|${i.size}|${i.font}|${i.goal}|${i.text}${held.id === i.id ? "|held" : ""}`;
  let plan = plans.get(key);
  if (!plan) {
    if (plans.size > 500) plans.clear();
    plans.set(key, (plan = make(i)));
  }
  return plan;
}
const make = (i: Item) => laid(chartOf(i), i);
/** Holds the axis of a chart as it is now, until `letGo`. */
export function holdAxis(i: Item): void {
  const pen = penFor(chartOf(i), i);
  Object.assign(held, { id: i.id, axis: pen.axis, range: pen.range });
}
export function letGo(): void {
  held.id = "";
  for (const key of plans.keys()) if (key.endsWith("|held")) plans.delete(key);
}
const laid = (c: Chart, i: Item): Plan => penFor(c, i).out;
function penFor(c: Chart, i: Item): Pen {
  const pen = new Pen(c, i, height(nameRows(i, c.name)));
  if (!c.series.length || DRAWN.includes(c.kind as Drawn)) return pen;
  if (c.kind === "bars") pen.lying();
  else if (c.kind === "share") pen.share();
  else if (c.kind === "ring") pen.ring();
  else if (c.kind === "dots") pen.dots(false);
  else if (c.kind === "number") pen.number();
  else if (c.kind === "compare") pen.compare();
  else pen.upright(false);
  // A name never goes missing: where they do not fit below the columns, the columns lie down.
  if (i.snug && c.kind === "columns" && !c.rows.every((r) => r.name.split(" ").filter(Boolean).every((w) => pen.out.labels.some((l) => l.text.split(" ").includes(w))))) {
    const other = new Pen(c, i, height(nameRows(i, c.name)));
    other.lying();
    return other;
  }
  return pen;
}

/** The room of one row, for an arrow that ends there. Only lying bars have their rows below each other, as a table has. */
export function rowBand(i: Item, name: string): Rect | null {
  const c = chartOf(i), n = c.kind === "bars" ? c.rows.findIndex((r) => key(r.name) === name) : -1, s = n < 0 ? null : planOf(i).scale;
  return s && { x: i.x, y: i.y + s.from + n * s.slot, w: i.w, h: s.slot };
}
/** The size a chart has when nobody chose one. It grows with its rows, so that names and numbers find room. */
/** The room of a chart that ECharts draws, below its name. */
function roomOf(kind: string, n: number, many: number): [w: number, h: number] | undefined {
  switch (kind) {
    case "funnel": return [456, clamp(n * 48, 150, 480)];
    case "sankey": return [600, clamp(n * 34, 250, 640)];
    case "heatmap": return [clamp(many * 52 + 90, 408, 960), clamp(n * 40 + 34, 150, 800)];
    case "radar": return [408, many > 1 ? 320 : 292];
    case "treemap": return [552, clamp(n * 24, 276, 420)];
    case "sunburst": return [408, 396];
    case "candles": case "boxplot": return [clamp(n * 44, 408, 960), 252];
    case "gauge": return [312, 220];
    case "custom": return [552, 324];
  }
}
export function usualSize(i: Item): [w: number, h: number] {
  const c = chartOf(i), s = scaleOf(i), at = (w: number) => height(nameRows(i, c.name, w)) / s, n = c.rows.length, many = c.series.length;
  const w_ = (t: string, size: number, bold = false) => wide(t, size, "words", bold, i.font), long = (size: number, bold: boolean, of: (r: Line) => string) => most(c.rows.map((r) => w_(of(r), size, bold)));
  const own = roomOf(c.kind, n, many);
  if (own) {
    const w = up(own[0] * s, 24);
    return [w, up((at(w) + own[1]) * s, 12)];
  }
  if (!many) return [408, 252];
  const key = many > 1 ? 22 : 0;
  let w = 408, h = 0;
  if (c.kind === "bars") {
    const far = c.rows.some((r) => w_(r.name, 13.5) > 330 || r.name.split(" ").some((t) => w_(t, 13.5) > 170));
    const each = (many > 1 ? 19 * many + 12 : 36) + (far ? 14 : 0), step = n <= 12 ? each : Math.max(Math.min(24, each), (each * 12) / n);
    if (long(13.5, false, (r) => r.name) > 150) w = 504;
    h = at(w) + 14 + key + (c.goal ? 19 : 0) + Math.min(900, Math.max(1, n) * step);
  } else if (c.kind === "share") {
    const need = most(c.rows.map((r) => w_(r.name, 13.5) + w_(r.said[0]!, 13.5, true))) + 32;
    h = at(w) + 88 + 27 * Math.max(1, need > 190 ? Math.min(7, n) : Math.ceil(Math.min(7, n) / 2));
  } else if (c.kind === "ring") h = at(w) + 206;
  else if (c.kind === "compare") [w, h] = [384, at(384) + 38 + 24 * Math.min(n, 40)];
  else if (c.kind === "number") [w, h] = [288, at(288) + (n > 2 ? 164 : 100)];
  else if (c.kind === "dots") [w, h] = [n > 20 ? 552 : 408, at(n > 20 ? 552 : 408) + 237];
  else {
    // As wide as names and numbers need, up to a point.
    const slot = Math.max(Math.min(104, long(12.5, false, (r) => r.name) + 12), many > 1 && c.kind !== "stacked" ? (22 * many) / 0.72 : long(13.5, true, (r) => r.said[0]!) + 6);
    w = c.kind === "line" ? clamp(n * 24, 408, 720) : clamp(n * slot + (many > 1 ? 40 : 0), 408, 960);
    h = at(w) + 203 + key;
  }
  w = up(w * s, 24);
  return [w, named(c, { ...i, w }, up(h * s, 12))];
}
/** So high that no part of a whole stands there without its name. */
function named(c: Chart, i: Item, h: number): number {
  if ((c.kind !== "share" && c.kind !== "ring") || !c.series.length) return h;
  const there = Math.min(MOST + 1, c.rows.filter((r) => typeof r.values[0] === "number").length);
  while (h < 900 && laid(c, { ...i, h }).marks.filter((m) => m.what === "chip").length < there) h += 12;
  return h;
}
/** The smallest size that still shows something. */
export function leastHigh(i: Item): number {
  const c = chartOf(i);
  return named(c, i, up(height(nameRows(i, c.name)) + 84 * scaleOf(i), 12));
}
export const LEAST = 96;
/** The size after a change: one that had the usual size keeps the usual one, and one that somebody made larger or smaller stays so. */
export function refit(was: Item, i: Item): { w: number; h: number } {
  const [w, h] = isChart(was) ? usualSize(was) : [was.w, was.h];
  if (Math.abs(was.w - w) < 1 && Math.abs(was.h - h) < 1) [i.w, i.h] = usualSize(i);
  return { w: i.w, h: Math.max(i.h, leastHigh(i)) };
}
