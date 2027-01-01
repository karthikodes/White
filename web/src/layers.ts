// The parts of a neural network: a layer as a plate seen from the side, a block of several steps with stripes on its
// front, and the neurons of a plain network. The higher a plate, the larger its picture, and the thicker, the more
// channels it has. `src/draw/layers.rs` draws the same.
import type { Item, Point, Rect } from "./look.ts";
import { brightness, mix, type Body } from "./paint.ts";
import { height, rows } from "./rich.ts";

/** How far a plate goes back and up for each pixel of its height. */
const BACK = 0.36, UP = 0.17;
/** More of them than that are only a number at the corner. */
const MOST = 12;
/** Between the picture and the words below it. */
const GAP = 6;
/** How high the picture is when nobody has said so, and how small it may get. */
const USUAL = 96, LEAST = 12;

export const isLayer = (i: Pick<Item, "kind" | "shape">): boolean => i.kind === "box" && (i.shape === "layer" || i.shape === "block" || i.shape === "neurons");

/** The words may be wider than the picture, for a plate is thin. */
const room = (w: number) => Math.max(w, 120);
/** What the words take away from the height. */
export const below = (i: Item, w = i.w): number => (i.text.trim() ? height(rows(i, room(w))) + GAP : 0);
/** Space between the edge and the words, as `insets` in look.ts has it. */
export const layerInsets = (i: Item, r: Rect): [number, number, number] => [(r.w - room(r.w)) / 2, Math.max(LEAST, r.h - below(i, r.w)) + GAP, 0];
export const layerHeight = (i: Item): number => Math.ceil(below(i) + LEAST * 2);
/** Its size when nobody has said so: thin plates, or neurons in three columns. */
export function usualLayer(i: Item): [number, number] {
  const up = (v: number) => Math.ceil(v / 24 - 1e-6) * 24;
  return [up(i.shape === "neurons" ? USUAL : (USUAL / (1 + UP)) * BACK + 10 * (2 * Math.max(1, Math.min(i.times, MOST)) - 1)), up(USUAL + below(i))];
}

export interface Plates {
  high: number;
  thick: number;
  back: number;
  up: number;
  count: number;
}
/** As many plates as there are layers. Each is as thick as the gap to the next. */
export function plates(w: number, h: number, times: number): Plates {
  const count = Math.max(1, Math.min(times, MOST)), parts = 2 * count - 1, back = Math.max(0, Math.min((h / (1 + UP)) * BACK, w - 2 * parts)), up = (back * UP) / BACK;
  return { high: h - up, thick: (w - back) / parts, back, up, count };
}

/** The dots of a plain network, column by column from its corner, and how large they are. */
export function neurons(w: number, h: number): [Point[][], number] {
  const columns = Math.max(3, Math.min(8, Math.round((w / h) * 2.4 + 1))), most = Math.max(4, Math.min(9, Math.round(h / 26))), r = Math.min((h / most) * 0.31, (w / (columns - 1)) * 0.28);
  const column = (k: number): Point[] => {
    const many = k === 0 || k === columns - 1 ? most - 1 : most, x = r + 1 + ((w - 2 * r - 2) * k) / (columns - 1);
    return Array.from({ length: many }, (_, j) => [x, h / 2 + ((j - (many - 1) / 2) * h) / most]);
  };
  return [Array.from({ length: columns }, (_, k) => column(k)), r];
}

/** What the page lends for drawing: its canvas, how near one is, and lines by hand where the look has them. */
interface Hand {
  c: CanvasRenderingContext2D;
  zoom: number;
  byHand: ((points: Point[], part: number) => Path2D) | null;
}
export function drawLayer(i: Item, rect: Rect, b: Body, { c, zoom, byHand }: Hand): void {
  const r = { ...rect, h: Math.max(LEAST, rect.h - below(i, rect.w)) }, base = b.top || b.edge;
  // Lines on a plate are lighter than it, and darker on a light one.
  const light = brightness(base) > 0.6, line = light ? "#000000" : "#FFFFFF", alpha = c.globalAlpha, shade = (to: string, share: number) => (b.top ? mix(b.top, to, share) : ""), near = zoom > 0.15;
  const quiet = (color: string, width: number, share: number) => {
    c.strokeStyle = color;
    c.lineWidth = width;
    c.globalAlpha = alpha * share;
    c.stroke();
    c.globalAlpha = alpha;
  };
  const edge = () => {
    c.strokeStyle = b.edge;
    c.lineWidth = b.width;
    c.lineJoin = "round";
    if (b.dash) c.setLineDash([6, 5]);
  };
  if (i.shape === "neurons") {
    const [columns, dot] = neurons(r.w, r.h);
    if (near) {
      c.beginPath();
      for (let k = 1; k < columns.length; k++) for (const p of columns[k - 1]!) for (const q of columns[k]!) c.moveTo(r.x + p[0], r.y + p[1]), c.lineTo(r.x + q[0], r.y + q[1]);
      quiet(mix(base, line, 0.3), 1.3, 0.5);
    }
    c.beginPath();
    for (const [x, y] of columns.flat()) c.moveTo(r.x + x + dot, r.y + y), c.arc(r.x + x, r.y + y, dot, 0, 7);
    if (b.top) (c.fillStyle = b.top), c.fill();
    edge();
    c.stroke();
    return c.setLineDash([]);
  }
  const p = plates(r.w, r.h, i.times), top = r.y + p.up, low = top + p.high, grid = mix(base, line, 0.35);
  for (let k = 0; k < p.count; k++) {
    const x = r.x + k * 2 * p.thick, right = x + p.thick, far = right + p.back;
    const side = (part: number, points: Point[], fill: string) => {
      const d = byHand ? byHand([...points, points[0]!], k * 7 + part) : new Path2D();
      if (!byHand) points.forEach(([x, y], n) => (n ? d.lineTo(x, y) : d.moveTo(x, y))), d.closePath();
      if (fill) (c.fillStyle = fill), c.fill(d);
      if (!near) return;
      edge();
      c.stroke(d);
      c.setLineDash([]);
    };
    side(0, [[right, top], [far, top - p.up], [far, low - p.up], [right, low]], shade("#000000", light ? 0.14 : 0.38));
    side(1, [[x, top], [x + p.back, top - p.up], [far, top - p.up], [right, top]], shade("#FFFFFF", 0.34));
    side(2, [[x, top], [right, top], [right, low], [x, low]], b.top);
    if (zoom < 0.2) continue;
    const cells = Math.max(3, Math.round(p.high / 24));
    c.beginPath();
    for (let j = 1; j < cells; j++) {
      const t = j / cells;
      c.moveTo(right + p.back * t, top - p.up * t), c.lineTo(right + p.back * t, low - p.up * t);
      c.moveTo(right, top + p.high * t), c.lineTo(far, top - p.up + p.high * t);
    }
    quiet(grid, 1.1, 0.55);
    if (i.shape !== "block") continue;
    const many = Math.max(3, Math.min(9, Math.round(p.high / 9))), lean = Math.min(4, (p.high / many) * 0.4);
    c.beginPath();
    for (let j = 1; j < many; j++) c.moveTo(x, top + (p.high * j) / many + lean), c.lineTo(right, top + (p.high * j) / many - lean);
    quiet(line, 2, 0.75);
  }
}
