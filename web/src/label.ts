// The words of arrows on a compact board: none lies on another one, on the head of an arrow, on a thing or on a name. Mirrors src/label.rs,
// which explains it; a test keeps the two equal.
import { labelOf, wallName, type Item, type Label, type Point, type Rect } from "./look.ts";
import type { Route } from "./route.ts";
import { PAD, nameRoom } from "./snug.ts";

const HEAD = [14, 7] as const, BESIDE = 9;

const grow = (r: Rect, by: number): Rect => ({ x: r.x - by, y: r.y - by, w: r.w + 2 * by, h: r.h + 2 * by });
const touches = (a: Rect, b: Rect) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
const holds = (a: Rect, b: Rect) => a.x <= b.x && a.y <= b.y && a.x + a.w >= b.x + b.w && a.y + a.h >= b.y + b.h;
const around = (c: Point, l: Label): Rect => ({ x: c[0] - l.w / 2, y: c[1] - l.h / 2, w: l.w, h: l.h });

/** Places beside a point of the line: at both sides, then more and more on it, and in the end away from it. */
const PLACES = 81, FAR = 400;
function placeBeside(k: number, half: number): number {
  const sign = k % 2 ? -1 : 1;
  return k < 2 ? sign * (half + BESIDE) : k < 4 ? sign * half * 0.7 : k < 6 ? sign * half * 0.4 : k === 6 ? 0 : -sign * (half + BESIDE + 10 * Math.floor((k - 5) / 2));
}

/** The heads of an arrow. */
function heads(a: Item, p: Point[]): Rect[] {
  const head = (tip: Point, from: Point): Rect => {
    const dx = from[0] - tip[0], dy = from[1] - tip[1];
    return Math.abs(dx) >= Math.abs(dy) ? { x: dx > 0 ? tip[0] : tip[0] - HEAD[0], y: tip[1] - HEAD[1], w: HEAD[0], h: HEAD[1] * 2 } : { x: tip[0] - HEAD[1], y: dy > 0 ? tip[1] : tip[1] - HEAD[0], w: HEAD[1] * 2, h: HEAD[0] };
  };
  const n = p.length;
  if (n < 2 || a.heads === "none") return [];
  return a.heads === "both" ? [head(p[n - 1]!, p[n - 2]!), head(p[0]!, p[1]!)] : [head(p[n - 1]!, p[n - 2]!)];
}

/** Finds a free place for each label that has none. */
export function settleLabels(items: ReadonlyMap<string, Item>, walls: Item[], open: ReadonlySet<string>, drawing: (id: string | null) => string | null, routes: Map<string, Route>): void {
  const ids = [...routes.keys()].sort((a, b) => (a < b ? -1 : 1)), mine: [string, Label][] = [];
  for (const id of ids) {
    const a = items.get(id)!, l = a.snug ? labelOf(a) : null;
    if (l) mine.push([id, l]);
  }
  if (!mine.length) return;
  const framed = (i: Item) => i.kind === "section" || open.has(i.id), solids = walls.filter((i) => i.w > 0);
  const tips = ids.flatMap((id) => heads(items.get(id)!, routes.get(id)!.points));
  type Frame = [Rect, boolean];
  const wallsOf = (a: Item): [Rect[], Frame[]] => {
    const f = a.from ? items.get(a.from) : undefined, t = a.to ? items.get(a.to) : undefined, own = [drawing(a.from ?? null), drawing(a.to ?? null)];
    const things: Rect[] = [...solids.filter((i) => !framed(i) && !own.includes(i.id)), ...solids.filter((i) => framed(i) && i.text.trim()).map((i) => { if (open.has(i.id)) return wallName(i); const n = nameRoom(i); return { ...n, w: Math.max(i.x + i.w - PAD - n.x, n.w) }; }), ...tips];
    return [things, solids.filter(framed).map((i): Frame => { const within = (e?: Item) => !!e && e.id !== i.id && holds(i, e); return [i, within(f) !== within(t)]; })];
  };
  const taken: Rect[] = [];
  const hits = (r: Rect, things: Rect[], frames: Frame[]) => {
    r = grow(r, 1);
    let n = 0;
    for (const o of things) if (touches(o, r)) n++;
    for (const o of taken) if (touches(o, r)) n++;
    for (const [o, crossed] of frames) if (!crossed && touches(o, r) && !holds(o, r)) n++;
    return n;
  };
  const later: [string, Label, Rect[], Frame[]][] = [];
  for (const [id, l] of mine) {
    const [things, frames] = wallsOf(items.get(id)!), r = around(routes.get(id)!.label, l);
    if (hits(r, things, frames)) later.push([id, l, things, frames]);
    else taken.push(r);
  }
  for (const [id, l, all, frames] of later) {
    const route = routes.get(id)!, points = route.points, more = l.w + l.h + 20 + 5 * PLACES, xs = points.map((p) => p[0]), ys = points.map((p) => p[1]);
    const x0 = Math.min(...xs) - more, y0 = Math.min(...ys) - more, near = { x: x0, y: y0, w: Math.max(...xs) + more - x0, h: Math.max(...ys) + more - y0 };
    const things = all.filter((o) => touches(o, near)), lines: Rect[] = [];
    let long = 1, best = Infinity, place = route.label;
    for (const o of ids) {
      if (o === id) continue;
      const p = routes.get(o)!.points;
      for (let k = 1; k < p.length; k++) { const [a, b] = [p[k - 1]!, p[k]!]; lines.push(grow({ x: Math.min(a[0], b[0]), y: Math.min(a[1], b[1]), w: Math.abs(a[0] - b[0]), h: Math.abs(a[1] - b[1]) }, 1)); }
    }
    for (let k = 1; k < points.length; k++) long = Math.max(long, Math.abs(points[k]![0] - points[k - 1]![0]) + Math.abs(points[k]![1] - points[k - 1]![1]));
    for (let n = 1; n < points.length; n++) {
      const p = points[n - 1]!, q = points[n]!, dx = Math.abs(p[0] - q[0]), dy = Math.abs(p[1] - q[1]), flat = dx > dy, half = flat ? l.h / 2 : l.w / 2;
      for (let step = 0; step < 19; step++) {
        // From the middle to both ends.
        const t = 0.5 + 0.05 * Math.floor((step + 1) / 2) * (step % 2 ? -1 : 1);
        for (let k = 0; k < PLACES; k++) {
          const away = placeBeside(k, half), c: Point = [p[0] + (q[0] - p[0]) * t + (flat ? 0 : away), p[1] + (q[1] - p[1]) * t + (flat ? away : 0)];
          let cost = (1 - (dx + dy) / long) * 30 + Math.abs(t - 0.5) * 40 + k * 4 + (k > 6 ? FAR : 0);
          if (cost >= best) continue;
          const r = around(c, l), r1 = grow(r, 1);
          cost += 1000 * hits(r, things, frames);
          for (const [o, crossed] of frames) if (crossed && touches(o, r1) && !holds(o, r1)) cost += 60;
          for (const o of lines) if (touches(o, r)) cost += 120;
          if (cost < best) (best = cost), (place = c);
        }
      }
    }
    route.label = [Math.round(place[0] * 100) / 100, Math.round(place[1] * 100) / 100];
    taken.push(around(route.label, l));
  }
}
