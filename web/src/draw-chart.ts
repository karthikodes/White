// Charts, as plot.ts laid them out. src/draw/chart.rs draws the same in pictures. After a change every mark glides to its new place.
import { isDrawn } from "./chart.ts";
import { need } from "./draw.ts";
import { drawn } from "./drawn.ts";
import { ease, still } from "./motion.ts";
import { hueOf, type Item, type Rect } from "./look.ts";
import { chartInk, faceOf, inLine, paint } from "./paint.ts";
import { planOf, type Label, type Mark, type Plan } from "./plot.ts";

type Canvas = CanvasRenderingContext2D;

/** What the person has under the pointer or in the hand: the mark, and whether the chart must not glide now. */
export const hand = { id: "", row: -1, series: -1, spot: null as [number, number] | null, holds: false };

// Gliding

const GLIDE = 420;
const shown = new Map<string, { plan: Plan; w: number; h: number; from: Plan | null; at: number }>();
export const gliding = (now = performance.now()) => [...shown.values()].some((s) => s.from && now - s.at < GLIDE);
const nameOf = (m: Mark, seen: Map<string, number>) => {
  const key = `${m.what}|${m.row}|${m.series}|${m.at.length}`, nth = seen.get(key) ?? 0;
  seen.set(key, nth + 1);
  return `${key}|${nth}`;
};
/** Everything on its way from one plan to another. What was not there before grows out of the ground. */
function between(from: Plan, to: Plan, t: number): Plan {
  const mix = (a: number, b: number) => a + (b - a) * t, was = new Map<string, Mark>(), seen = new Map<string, number>(), again = new Map<string, number>();
  for (const m of from.marks) was.set(nameOf(m, seen), m);
  const marks = to.marks.map((m) => {
    const old = was.get(nameOf(m, again)) ?? (m.what === "bar" ? { at: m.at[4] === 2 ? [m.at[0]!, m.at[1]!, 0, m.at[3]!, 2] : [m.at[0]!, m.at[1]! + m.at[3]!, m.at[2]!, 0, m.at[4]!] } : null);
    return old ? { ...m, at: m.at.map((v, k) => (m.what === "bar" && k === 4 ? v : mix(old.at[k]!, v))) } : m;
  });
  const same = from.labels.length === to.labels.length;
  return { ...to, marks, labels: same ? to.labels.map((l, k) => ({ ...l, x: mix(from.labels[k]!.x, l.x), y: mix(from.labels[k]!.y, l.y) })) : to.labels };
}
function now(i: Item): Plan {
  const plan = planOf(i), at = performance.now();
  let s = shown.get(i.id);
  if (!s || s.plan !== plan) {
    if (shown.size > 400) shown.clear();
    const moves = s && !still() && !(hand.holds && hand.id === i.id) && s.w === i.w && s.h === i.h;
    s = { plan, w: i.w, h: i.h, from: moves ? (s!.from && at - s!.at < GLIDE ? between(s!.from, s!.plan, ease((at - s!.at) / GLIDE)) : s!.plan) : null, at };
    shown.set(i.id, s);
  }
  if (!s.from) return plan;
  const t = (at - s.at) / GLIDE;
  if (t >= 1) s.from = null;
  return t >= 1 ? plan : between(s.from!, plan, ease(t));
}

// Drawing

function bar(c: Canvas, [x, y, w, h, side]: number[]): void {
  const max = side === 1 || side === 3 ? Math.min(w! / 2, h!) : side === 2 || side === 4 ? Math.min(h! / 2, w!) : side ? Math.min(w!, h!) / 2 : 0;
  const r = Math.max(0, Math.min(paint.chart.round + (side === 5 ? 3 : 0), max)), on = (a: number, b: number) => (side! > 4 || side === a || side === b ? r : 0);
  c.roundRect(x!, y!, w!, h!, [on(1, 4), on(1, 2), on(2, 3), on(3, 4)]);
}
/** A part of a ring, with a thin gap to its neighbours. */
function arc(c: Canvas, [x, y, outer, inner, from, to, alone]: number[]): void {
  const turn = 2 * Math.PI, a = from! * turn - turn / 4, b = to! * turn - turn / 4;
  if (alone) {
    c.arc(x!, y!, outer!, 0, turn);
    c.moveTo(x! + inner!, y!);
    c.arc(x!, y!, inner!, turn, 0, true);
    return;
  }
  const gap = (r: number) => Math.min(1.6 / r, (b - a) / 2.2);
  c.arc(x!, y!, outer!, a + gap(outer!), b - gap(outer!));
  c.arc(x!, y!, inner!, b - gap(inner!), a + gap(inner!), true);
  c.closePath();
}
function along(c: Canvas, at: number[]): void {
  c.moveTo(at[0]!, at[1]!);
  for (let k = 2; k < at.length; k += 2) c.lineTo(at[k]!, at[k + 1]!);
}
const ARROWS = ["M12 21V3M5 10l7-7 7 7", "M3 12h18M14 5l7 7-7 7", "M12 3v18M5 14l7 7 7-7"].map((d) => new Path2D(d));

function mark(c: Canvas, m: Mark, ink: string, zoom: number): void {
  const at = m.at, alpha = c.globalAlpha;
  c.beginPath();
  switch (m.what) {
    case "bar":
      if (at[2]! <= 0 || at[3]! <= 0) return;
      if (paint.chart.round * zoom < 0.8) {
        // Nobody sees corners this small, and a board with a hundred charts draws thousands of them.
        c.fillStyle = ink;
        c.fillRect(at[0]!, at[1]!, at[2]!, at[3]!);
        return;
      }
      bar(c, at);
      break;
    case "chip": c.roundRect(at[0]!, at[1]!, at[2]!, at[2]!, at[2]! * 0.29); break;
    case "arc": arc(c, at); break;
    case "wash":
      along(c, at);
      c.globalAlpha = alpha * 0.12;
      break;
    case "dot": c.arc(at[0]!, at[1]!, at[2]!, 0, 7); break;
    case "arrow":
      c.save();
      c.translate(at[0]! - at[2]! / 2, at[1]! - at[2]! / 2);
      c.scale(at[2]! / 24, at[2]! / 24);
      c.strokeStyle = ink;
      c.lineWidth = 2;
      c.lineCap = c.lineJoin = "round";
      c.stroke(ARROWS[at[3]!]!);
      c.restore();
      return;
    default:
      along(c, at);
      c.strokeStyle = m.what === "rule" ? paint.between : m.what === "goal" ? paint.second : ink;
      c.lineWidth = m.what === "rule" ? 1 : m.what === "goal" ? 1.5 : m.what === "dash" ? 3 : 2.6;
      c.lineCap = m.what === "line" || m.what === "dash" ? "round" : "butt";
      c.lineJoin = "round";
      if (m.what === "goal" && zoom > 0.3) c.setLineDash([6, 4]);
      c.stroke();
      c.setLineDash([]);
      return;
  }
  c.fillStyle = ink;
  c.fill();
  c.globalAlpha = alpha;
  if (m.what === "dot" && zoom > 0.25) {
    c.strokeStyle = paint.board;
    c.lineWidth = 2;
    c.stroke();
  }
}
function label(c: Canvas, l: Label, i: Item, zoom: number): void {
  const color = chartInk(l.ink);
  if (l.size * zoom < 4) {
    // Too small to read: a bar keeps the shape of the words.
    const alpha = c.globalAlpha;
    c.globalAlpha = alpha * 0.35;
    c.fillStyle = color;
    c.fillRect(l.x - l.w * l.side, l.y - l.size * 0.2, l.w, l.size * 0.42);
    c.globalAlpha = alpha;
    return;
  }
  const [f, scale, lower] = faceOf(i.font, l.role, l.bold), size = l.size * scale;
  let units = 0;
  if (l.side) for (const t of l.text) units += f.wide(t);
  const font = need(f).css(size);
  if (c.font !== font) c.font = font;
  c.fillStyle = color;
  c.fillText(l.text, l.x - units * size * l.side, l.y - ((f.up + f.down) * size) / 2 + f.up * size + lower * l.size);
}

/** Only the marks, as a small picture to point at. */
export function picture(canvas: HTMLCanvasElement, i: Item, wide: number, high: number): void {
  const d = Math.min(3, devicePixelRatio || 1), p = planOf(i), marks = p.marks.filter((m) => !["rule", "goal", "chip", "dash", "arrow"].includes(m.what)), big = p.labels.find((l) => l.role === "heading");
  let [x0, y0, x1, y1] = big ? [0, big.y - big.size * 0.5, big.w, big.y] : [Infinity, Infinity, -Infinity, -Infinity];
  for (const m of marks) {
    const [x, y, w, h] = m.at as [number, number, number, number];
    const xs = m.what === "bar" ? [x, x + w] : m.what === "dot" || m.what === "arc" ? [x - w, x + w] : m.at.filter((_, k) => k % 2 === 0), ys = m.what === "bar" ? [y, y + h] : m.what === "dot" || m.what === "arc" ? [y - w, y + w] : m.at.filter((_, k) => k % 2);
    [x0, y0, x1, y1] = [Math.min(x0, ...xs), Math.min(y0, ...ys), Math.max(x1, ...xs), Math.max(y1, ...ys)];
  }
  [canvas.width, canvas.height] = [wide * d, high * d];
  Object.assign(canvas.style, { width: `${wide}px`, height: `${high}px` });
  const c = canvas.getContext("2d")!, k = Math.min((wide - 6) / (x1 - x0), (high - 6) / (y1 - y0), 1);
  c.scale(d, d);
  c.translate(wide / 2 - ((x0 + x1) / 2) * k, high / 2 - ((y0 + y1) / 2) * k);
  c.scale(k, k);
  for (const m of marks) mark(c, m.what === "line" ? { ...m, what: "dash" } : m, chartInk(m.ink), 1);
  if (big) label(c, big, i, 1);
}
/** Whether the marks of a chart wear the colour of the item. Otherwise its name does. */
export const wearsColor = (i: Item) => planOf(i).marks.some((m) => m.ink === "one");
export function chart(c: Canvas, i: Item, r: Rect, zoom: number): void {
  if (isDrawn(i)) {
    c.save();
    c.translate(r.x, r.y);
    c.textAlign = "left";
    drawn(c, i, r.w, r.h, zoom);
    c.restore();
    return;
  }
  const p = now(i), one = hueOf(i) === "ink" ? chartInk("one") : inLine(hueOf(i));
  c.save();
  c.translate(r.x, r.y);
  c.textAlign = "left";
  for (const m of p.marks) {
    // What cannot be seen from far away is not drawn there.
    if (zoom < 0.12 && (m.what === "rule" || m.what === "goal" || m.what === "arrow")) continue;
    mark(c, m, m.ink === "one" ? one : m.what === "rule" || m.what === "goal" ? "" : chartInk(m.ink), zoom);
    if (hand.id === i.id && m.row >= 0 && m.row === hand.row && m.series === hand.series) {
      c.strokeStyle = paint.text;
      c.lineWidth = 1.5 / Math.min(1, zoom);
      if (m.what === "bar" || m.what === "arc" || m.what === "dot") c.stroke();
    }
  }
  const at = hand.id === i.id && hand.spot;
  if (at && !p.marks.some((m) => m.row === hand.row && m.series === hand.series)) {
    // A place on a line that has no dot of its own.
    c.beginPath();
    c.arc(at[0], at[1], 4.5, 0, 7);
    c.fillStyle = paint.text;
    c.fill();
  }
  if (zoom >= 0.12) for (const l of p.labels) label(c, l, i, zoom);
  c.restore();
}
