// Drawing freely: what an item says itself about its letters, its edge and its path. The same measures as in src/free.rs.
import { LINE, face, plainFace, type Font, type Item, type Point, type Rect, type Role } from "./look.ts";

const tenth = (v: number) => Math.round(v * 10) / 10;

/** Painted plainly: what it says itself and nothing of the look. Everything that White places itself keeps the depth of the look. */
export const isPlain = (i: Item) => !!i.path || (i.exact && !!(i.fill || i.line));
/** Letters as large as somebody said, in lines that do not break, and with no sign in them that means something. */
export const isLiteral = (i: Item) => i.exact && i.kind === "text" && !!i.letters;

// Letters

/** Size and weight, where an item says them. */
export function letters(i: Item): [size: number, weight: number] | null {
  if (!i.letters) return null;
  const [size, weight] = i.letters.split(" ").map(Number);
  return [size!, weight ?? 400];
}
export const roleOf = (weight: number): Role => (weight < 450 ? "words" : weight < 550 ? "label" : "name");
/** How wide the longest line is, on an even tenth so that the middle is on a tenth, too. */
export function wide(text: string, size: number, weight: number, font: Font): number {
  // Whoever writes SVG counts on letters as wide as those of Arial and Helvetica. Ours give way a little where they are wider.
  const f = font === "plain" ? face(weight < 600 ? "svg-400" : "svg-700") : plainFace(font, roleOf(weight), false);
  const most = Math.max(0, ...text.split("\n").map((l) => [...l].reduce((n, c) => n + f.wide(c), 0))) * size;
  return Math.max(0.2, Math.ceil(most * 5 - 0.001) / 5);
}
export const high = (text: string, size: number) => tenth(text.split("\n").length * size * LINE);
/** Where a line of text hangs: its left end, its middle or its right end. */
export const hang = (i: Item) => (i.align === "center" ? i.x + i.w / 2 : i.align === "right" ? i.x + i.w : i.x);
/** The room for new words or other letters: as large as they are, and hanging where they did. */
export function refit(was: Item, i: Item): { x: number; y: number; w: number; h: number } {
  const [size, weight] = letters(i)!, at = hang(was), w = wide(i.text, size, weight, i.font), h = high(i.text, size);
  const x = tenth(i.align === "center" ? at - w / 2 : i.align === "right" ? at - w : at), y = was.y;
  return { x, y, w, h };
}

// The edge

export interface Pen { color: string; width: number; dash: number[]; round: boolean }
const pens = new Map<string, Pen | null>();
/** How an edge or a stroke looks. Null for none. */
export function penOf(line: string): Pen | null {
  let p = pens.get(line);
  if (p === undefined) {
    const [color, width, ...rest] = line.split(" ");
    p = !color || color === "none" ? null : { color, width: Number(width ?? 1), dash: rest.filter((r) => r !== "round").map(Number), round: rest.includes("round") };
    pens.set(line, p);
  }
  return p;
}
export const penWords = (p: Pen) => [p.color, Math.round(p.width * 100) / 100, ...p.dash, ...(p.round ? ["round"] : [])].join(" ");

// Paths

type Seg = [kind: "M" | "L" | "C" | "Z", ...numbers: number[]];
interface Way { all: Seg[]; w: number; h: number; drawn: Path2D | null }
const ways = new Map<string, Way>();
/** Where a curve turns back in one direction. */
function turns(p: number, q: number, r: number, s: number): number[] {
  const a = 3 * (s - 3 * r + 3 * q - p), b = 6 * (r - 2 * q + p), c = 3 * (q - p), d = b * b - 4 * a * c;
  const all = Math.abs(a) < 1e-9 ? (Math.abs(b) < 1e-9 ? [] : [-c / b]) : d < 0 ? [] : [(-b + Math.sqrt(d)) / (2 * a), (-b - Math.sqrt(d)) / (2 * a)];
  return all.filter((t) => t > 0 && t < 1);
}
/** A path as the program writes it: M, L, C and Z in absolute numbers, from the corner of the item. */
function read(path: string): Way {
  let way = ways.get(path);
  if (way) return way;
  const all: Seg[] = [...path.matchAll(/([MLCZ])([^MLCZ]*)/g)].map((m) => [m[1] as Seg[0], ...(m[2]!.match(/-?[\d.]+/g) ?? []).map(Number)]);
  let [x0, y0, x1, y1, ax, ay, sx, sy] = [Infinity, Infinity, -Infinity, -Infinity, 0, 0, 0, 0];
  const add = (x: number, y: number) => ([x0, y0, x1, y1] = [Math.min(x0, x), Math.min(y0, y), Math.max(x1, x), Math.max(y1, y)]);
  all.forEach(([kind, ...n], k) => {
    if (kind === "Z") return void ([ax, ay] = [sx, sy]);
    if (kind === "M") {
      [sx, sy] = [n[0]!, n[1]!];
      if (all[k + 1] && all[k + 1]![0] !== "M") add(sx, sy);
    } else if (kind === "L") add(n[0]!, n[1]!);
    else {
      const [a, b, c, d, x, y] = n as [number, number, number, number, number, number];
      for (const t of [...turns(ax, a, c, x), ...turns(ay, b, d, y)]) {
        const u = 1 - t, of = (p: number, q: number, r: number, s: number) => u * u * u * p + 3 * u * u * t * q + 3 * u * t * t * r + t * t * t * s;
        add(of(ax, a, c, x), of(ay, b, d, y));
      }
      add(x, y);
    }
    [ax, ay] = [n[n.length - 2]!, n[n.length - 1]!];
  });
  if (ways.size > 4000) ways.clear();
  ways.set(path, (way = { all, w: x1 > x0 ? x1 - x0 : 0, h: y1 > y0 ? y1 - y0 : 0, drawn: null }));
  return way;
}
/** How much larger than it was somebody has pulled it, along both axes. */
function pulled(i: Item, r: Rect): [number, number] {
  const p = read(i.path), much = (is: number, was: number) => (was < 0.05 || Math.abs(is - was) < 0.11 ? 1 : is / was);
  return [much(r.w, p.w), much(r.h, p.h)];
}
/** The path of an item where it lies on the board. */
export function pathOf(i: Item, r: Rect): Path2D {
  const p = read(i.path), [sx, sy] = pulled(i, r);
  p.drawn ??= new Path2D(i.path);
  const out = new Path2D();
  out.addPath(p.drawn, new DOMMatrix([sx, 0, 0, sy, r.x, r.y]));
  return out;
}
/** Its points on the board, curves by their handles: near enough for heads, and for whoever points at it. */
export function pointsOf(i: Item, r: Rect = i): Point[][] {
  const [sx, sy] = pulled(i, r), out: Point[][] = [];
  for (const [kind, ...n] of read(i.path).all) {
    if (kind === "M") out.push([]);
    const now = out[out.length - 1];
    if (!now) continue;
    if (kind === "Z") now[0] && now.push(now[0]);
    if (kind === "C") {
      const [ax, ay] = [(now[now.length - 1]![0] - r.x) / sx, (now[now.length - 1]![1] - r.y) / sy], [a, b, c, d, x, y] = n as [number, number, number, number, number, number];
      for (let k = 1; k <= 8; k++) {
        const t = k / 8, u = 1 - t, of = (p: number, q: number, s: number, e: number) => u * u * u * p + 3 * u * u * t * q + 3 * u * t * t * s + t * t * t * e;
        now.push([r.x + of(ax, a, c, x) * sx, r.y + of(ay, b, d, y) * sy]);
      }
    } else if (n.length) now.push([r.x + n[0]! * sx, r.y + n[1]! * sy]);
  }
  return out;
}
/** The heads at the ends of a path, three points each. As in src/draw.rs. */
export function headsOf(i: Item, r: Rect): Point[][] {
  const pen = penOf(i.line);
  if (!pen || i.heads === "none") return [];
  const [sx, sy] = pulled(i, r), p: Point[] = [];
  for (const [, ...n] of read(i.path).all) for (let k = 0; k < n.length; k += 2) p.push([r.x + n[k]! * sx, r.y + n[k + 1]! * sy]);
  const long = 8 + pen.width * 2.2, one = (tip: Point | undefined, all: Point[]): Point[][] => {
    const from = tip && all.find((q) => Math.hypot(q[0] - tip[0], q[1] - tip[1]) > 0.5);
    if (!from) return [];
    const l = Math.hypot(tip[0] - from[0], tip[1] - from[1]), ux = (tip[0] - from[0]) / l, uy = (tip[1] - from[1]) / l, t: Point = [tip[0] + ux * pen.width, tip[1] + uy * pen.width];
    const [bx, by, half] = [t[0] - ux * long, t[1] - uy * long, long * 0.55];
    return [[t, [bx - uy * half, by + ux * half], [bx + uy * half, by - ux * half]]];
  };
  return [...one(p[p.length - 1], [...p].reverse()), ...(i.heads === "both" ? one(p[0], p) : [])];
}

/** Where the 0,0 of a drawing lies on its level. */
export const originOf = (d: Item): Point => [tenth(d.x - (d.start?.[0] ?? 0)), tenth(d.y - (d.start?.[1] ?? 0))];
