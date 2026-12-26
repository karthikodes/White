// Where arrows go. The same algorithm as src/route.rs, which explains it; a test keeps the two equal.
import { key, rowRect } from "./table.ts";
import { labelOf, lid, title, wallName, type Item, type Point, type Rect, type Shape } from "./look.ts";

export interface Route {
  points: Point[];
  label: Point;
}

const STUB = 22;
const TIP = 1;
const DIRS: Point[] = [[1, 0], [0, 1], [-1, 0], [0, -1], [0, 0]];
const TURNED = 48; const AROUND = 200;
const LANE = 11;
/** A line so close to a frame looks like a part of it. */
const NEAR = 5, ALONG = 160;
const FREE = 4;
const ALL = [0, 1, 2, 3];
const NONE = [FREE];
const ACROSS = [0, 2];
const sidesOf = (e: End) => (e.row ? ACROSS : e.shape === null ? NONE : ALL);

interface End {
  r: Rect;
  shape: Shape | null;
  /** A row of a table, which can only be reached from the left and the right. */
  row?: string;
}
/** Where an arrow turns, counted from the edge of the item it turns next to. */
interface Bend {
  atStart: boolean;
  by: number;
}
const PLAIN: Bend = { atStart: false, by: 0 };
interface Path {
  points: Point[];
  cost: number;
}

const grow = (r: Rect, by: number): Rect => ({ x: r.x - by, y: r.y - by, w: r.w + 2 * by, h: r.h + 2 * by });

function reach(e: End, side: number): number {
  const l = side % 2 === 0 ? e.r.h : e.r.w;
  if (e.shape === null) return 0;
  if (e.shape === "ellipse" || e.shape === "diamond") return l * 0.22;
  if (e.shape === "pill" && side % 2 === 0) return l * 0.37;
  return Math.max(l / 2 - 9, 0);
}

function at(e: End, side: number, off: number): Point {
  const r = e.r;
  const cx = r.x + r.w / 2, cy = r.y + r.h / 2, a = r.w / 2, b = r.h / 2;
  const round = (t: number) => Math.sqrt(Math.max(1 - t * t, 0));
  const [dx, dy] = DIRS[side]!;
  const across = side % 2 === 0;
  let inset = 0;
  if (e.shape === "ellipse") inset = across ? a - a * round(off / b) : b - b * round(off / a);
  else if (e.shape === "diamond") inset = across ? (a * Math.abs(off)) / b : (b * Math.abs(off)) / a;
  else if (e.shape === "pill" && across) {
    const c = Math.min(b, a);
    inset = c - c * round(off / c);
  } else if (e.shape === "cylinder" && !across) inset = lid(r) - lid(r) * round(off / a);
  return across ? [cx + dx * (a - inset), cy + off] : [cx + off, cy + dy * (b - inset)];
}

const crosses = (p: Point, q: Point, r: Rect) =>
  Math.min(p[0], q[0]) < r.x + r.w && Math.max(p[0], q[0]) > r.x && Math.min(p[1], q[1]) < r.y + r.h && Math.max(p[1], q[1]) > r.y;

function tidy(points: Point[]): [Point[], number] {
  const out: Point[] = [];
  let back = 0;
  for (const p of points) {
    const l = out[out.length - 1];
    if (l && Math.abs(l[0] - p[0]) < 0.5 && Math.abs(l[1] - p[1]) < 0.5) continue;
    if (out.length >= 2) {
      const a = out[out.length - 2]!, b = out[out.length - 1]!;
      const ux = b[0] - a[0], uy = b[1] - a[1], vx = p[0] - b[0], vy = p[1] - b[1];
      if (Math.abs(ux * vy - uy * vx) < 0.5) {
        if (ux * vx + uy * vy < 0) back += 1;
        out.pop();
      }
    }
    out.push(p);
  }
  // Two items that almost touch: all points lie on one spot. A way still needs its end, or it has no direction.
  if (out.length === 1) out.push(points[points.length - 1]!);
  return [out, back];
}

/** A section or an opened box nearby, how often the arrow has to go through its frame, and what each time more costs. */
type Wall = [Rect, 0 | 1, number];
/** How often a way goes through a wall. */
function crossings(points: Point[], r: Rect): number {
  const inside = (p: Point) => p[0] > r.x && p[0] < r.x + r.w && p[1] > r.y && p[1] < r.y + r.h;
  let count = 0;
  for (let k = 1; k < points.length; k++) {
    const a = inside(points[k - 1]!), b = inside(points[k]!);
    count += a !== b ? 1 : !a && crosses(points[k - 1]!, points[k]!, r) ? 2 : 0;
  }
  return count;
}

/** How far a way runs on one of the edges of a frame, or so near that it looks like it. */
function along(points: Point[], r: Rect): number {
  const shared = (a: number, b: number, from: number, to: number) => Math.max(Math.min(Math.max(a, b), to) - Math.max(Math.min(a, b), from), 0);
  let sum = 0;
  for (let k = 1; k < points.length; k++) {
    const p = points[k - 1]!, q = points[k]!;
    if (Math.abs(p[1] - q[1]) < 0.5 && (Math.abs(p[1] - r.y) < NEAR || Math.abs(p[1] - r.y - r.h) < NEAR)) sum += shared(p[0], q[0], r.x, r.x + r.w);
    else if (Math.abs(p[0] - q[0]) < 0.5 && (Math.abs(p[0] - r.x) < NEAR || Math.abs(p[0] - r.x - r.w) < NEAR)) sum += shared(p[1], q[1], r.y, r.y + r.h);
  }
  return sum;
}

function best(a: End, sa: number, pa: Point, b: End, sb: number, pb: Point, bend: Bend, blocks: Rect[], walls: Wall[], beat: number): Path | null {
  const da = DIRS[sa]!, db = DIRS[sb]!;
  const p = pa;
  const q: Point = [pb[0] + db[0] * TIP, pb[1] + db[1] * TIP];
  const facing = sa !== FREE && sb !== FREE && (sa + 2) % 4 === sb;
  const ahead = (q[0] - p[0]) * da[0] + (q[1] - p[1]) * da[1];
  // Around something in a section, a way runs half way between the boxes and the frame. It does not start between them.
  const home = walls.some(([w]) => holds(w, a.r) && holds(w, b.r));
  const stub = facing && ahead > 0 ? Math.min(STUB, ahead / 2) : home && sa === sb ? 12 : STUB;
  const p1: Point = [p[0] + da[0] * stub, p[1] + da[1] * stub];
  const q1: Point = [q[0] + db[0] * stub, q[1] + db[1] * stub];
  const mx = (p1[0] + q1[0]) / 2, my = (p1[1] + q1[1]) / 2;
  const room = facing ? Math.max(ahead - 2 * stub, 0) : 0;
  const most = Math.max(0, Math.min(bend.by, room));
  const from = bend.atStart ? p1 : q1, by = bend.atStart ? most : -most;
  const turn: Point = [from[0] + da[0] * by, from[1] + da[1] * by];
  let turned = facing || sa === FREE || sb === FREE ? 0 : TURNED;
  // Into the next line of a flow, far back to the left: out at the bottom and in at the top. At the sides others come and go.
  if (a.r.x - b.r.x - b.r.w > 240 && b.r.y - a.r.y - a.r.h >= 48) turned += (sa === 2 ? a.r.w / 2 : 0) + (sb === 0 ? b.r.w / 2 : 0);
  const left = Math.min(a.r.x, b.r.x) - STUB, right = Math.max(a.r.x + a.r.w, b.r.x + b.r.w) + STUB;
  const top = Math.min(a.r.y, b.r.y) - STUB, bottom = Math.max(a.r.y + a.r.h, b.r.y + b.r.h) + STUB;
  const shapes: [Point, Point][] = [
    da[1] === 0 ? [[turn[0], p1[1]], [turn[0], q1[1]]] : [[p1[0], turn[1]], [q1[0], turn[1]]],
    [[q1[0], p1[1]], [q1[0], p1[1]]],
    [[p1[0], q1[1]], [p1[0], q1[1]]],
    [[mx, p1[1]], [mx, q1[1]]],
    [[p1[0], my], [q1[0], my]],
    [[right, p1[1]], [right, q1[1]]],
    [[left, p1[1]], [left, q1[1]]],
    [[p1[0], bottom], [q1[0], bottom]],
    [[p1[0], top], [q1[0], top]],
  ];
  for (const [r] of walls) {
    for (const x of [r.x - LANE, r.x + LANE, r.x + r.w - LANE, r.x + r.w + LANE]) shapes.push([[x, p1[1]], [x, q1[1]]]);
    for (const y of [r.y - LANE, r.y + LANE, r.y + r.h - LANE, r.y + r.h + LANE]) shapes.push([[p1[0], y], [q1[0], y]]);
  }
  const ownA = grow(a.r, -1), ownB = grow(b.r, -1);
  let found: Path | null = null;
  for (const s of shapes) {
    const [points, back] = tidy([p, p1, s[0], s[1], q1, q]);
    let cost = turned + back * 5000 + (points.length - 2) * 36 + (home && facing && points.length > 4 ? AROUND : 0);
    for (let k = 1; k < points.length; k++) {
      const u = points[k - 1]!, v = points[k]!;
      cost += Math.abs(u[0] - v[0]) + Math.abs(u[1] - v[1]);
      if (a.shape !== null && crosses(u, v, ownA)) cost += 3000;
      if (b.shape !== null && crosses(u, v, ownB)) cost += 3000;
    }
    // Equally good ways differ in the last digits. The first one stays.
    const limit: number = (found ? found.cost : beat) - 0.01;
    if (cost >= limit) continue;
    for (const r of blocks) {
      for (let k = 1; k < points.length; k++) {
        if (crosses(points[k - 1]!, points[k]!, r)) {
          cost += 900;
          break;
        }
      }
    }
    for (const [r, free, each] of walls) cost += each * Math.max(crossings(points, r) - free, 0) + (along(points, r) > 24 ? ALONG : 0);
    if (cost < limit) found = { points, cost };
  }
  return found;
}

function labelAt(points: Point[]): Point {
  let long = 0, spot = points[0]!;
  for (let k = 1; k < points.length; k++) {
    const p = points[k - 1]!, q = points[k]!;
    const l = Math.abs(p[0] - q[0]) * 1.3 + Math.abs(p[1] - q[1]);
    if (l > long) {
      long = l;
      spot = [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2];
    }
  }
  return spot;
}

interface Plan {
  id: string;
  /** What it hangs on at both ends: an item, or a row of a table. */
  from: string;
  to: string;
  a: End;
  b: End;
  sides: [number, number];
  off: [number, number];
  nth: [number, number];
  count: [number, number];
  back: boolean;
  blocks: Rect[];
  walls: Wall[];
}

/** Sides chosen before, kept while nothing near the arrow has changed. */
interface Kept {
  around: number[];
  sides: [number, number];
}
export type Memory = Map<string, Kept>;

const SHAPE_NUMBER: Record<string, number> = { rounded: 1, rectangle: 2, ellipse: 3, diamond: 4, pill: 5, cylinder: 6 };

const byId = (a: { id: string }, b: { id: string }) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0);

/** `open`: boxes that are open in this view. Their walls weigh more than the frame of a section. */
export function routes(items: ReadonlyMap<string, Item>, memory: Memory = new Map(), open: ReadonlySet<string> = new Set()): Map<string, Route> {
  const out = new Map<string, Route>();
  const plans: Plan[] = [];
  const walls: Item[] = [], arrows: Item[] = [];
  for (const i of items.values()) {
    if (i.kind === "arrow") arrows.push(i);
    else if (i.kind === "box" || i.kind === "note" || i.kind === "text" || i.kind === "image" || i.kind === "table" || (i.kind === "section" && i.text)) walls.push(i);
  }
  arrows.sort(byId);
  walls.sort(byId);
  const rooms = walls.map((i) => ({ id: i.id, r: open.has(i.id) ? wallName(i) : i.kind === "section" ? title(i) : grow(i, 8) }));
  const end = (id: string | null, row: string, p: Point | null): End | null => {
    const i = id ? items.get(id) : undefined, part = i && row ? rowRect(i, row) : null;
    if (part) return { r: part, shape: "rectangle", row: `|${key(row)}` };
    if (i && i.kind !== "arrow") return { r: i, shape: i.kind === "box" && !open.has(i.id) ? i.shape : "rectangle" };
    return p ? { r: { x: p[0], y: p[1], w: 0, h: 0 }, shape: null } : null;
  };
  // Going through a section one has nothing to do with is bad, but better than a way around the whole board.
  const frames = [...items.values()].filter((i) => i.kind === "section" || open.has(i.id)).sort((p, q) => (p.id < q.id ? -1 : 1));
  const between = new Map<string, [number, number]>();
  for (const w of arrows) {
    const a = end(w.from, w.from_row, w.start), b = end(w.to, w.to_row, w.end);
    if (!a || !b) continue;
    const from = `${w.from ?? ""}${a.row ?? ""}`, to = `${w.to ?? ""}${b.row ?? ""}`;
    if (a.shape === null && b.shape === null) {
      const points: Point[] = [[a.r.x, a.r.y], [b.r.x, b.r.y]];
      out.set(w.id, { points, label: labelAt(points) });
      continue;
    }
    const x = Math.min(a.r.x, b.r.x) - 60, y = Math.min(a.r.y, b.r.y) - 60;
    const right = Math.max(a.r.x + a.r.w, b.r.x + b.r.w) + 60, bottom = Math.max(a.r.y + a.r.h, b.r.y + b.r.h) + 60;
    const blocks: Rect[] = [];
    const around = [a.r.x, a.r.y, a.r.w, a.r.h, a.row ? 7 : SHAPE_NUMBER[a.shape ?? ""] ?? 0, b.r.x, b.r.y, b.r.w, b.r.h, b.row ? 7 : SHAPE_NUMBER[b.shape ?? ""] ?? 0];
    for (const { id, r } of rooms) {
      if (r.x < right && x < r.x + r.w && r.y < bottom && y < r.y + r.h && id !== w.from && id !== w.to) {
        blocks.push(r);
        around.push(r.x, r.y, r.w, r.h);
      }
    }
    const passes: Wall[] = [];
    for (const r of frames) {
      const id = r.id;
      if (id === w.from || id === w.to || !(r.x < right && x < r.x + r.w && r.y < bottom && y < r.y + r.h)) continue;
      const within = (e: End) => { const cx = e.r.x + e.r.w / 2, cy = e.r.y + e.r.h / 2; return cx >= r.x && cx <= r.x + r.w && cy >= r.y && cy <= r.y + r.h; };
      const free = within(a) !== within(b) ? 1 : 0;
      passes.push([{ x: r.x, y: r.y, w: r.w, h: r.h }, free, open.has(id) ? 900 : 260]);
      around.push(r.x, r.y, r.w, r.h, free);
    }
    const kept = memory.get(w.id);
    const there = between.get(`${from}>${to}`), back = between.get(`${to}>${from}`);
    let sides: [number, number] = [0, 0];
    if (a.shape !== null && b.shape !== null && (there || back)) {
      sides = there ?? [back![1], back![0]];
    } else if (kept && kept.around.length === around.length && kept.around.every((v, k) => v === around[k])) {
      sides = kept.sides;
    } else {
      let cost = Infinity;
      for (const sa of sidesOf(a)) {
        for (const sb of sidesOf(b)) {
          const path = best(a, sa, at(a, sa, 0), b, sb, at(b, sb, 0), PLAIN, blocks, passes, cost);
          if (path) {
            cost = path.cost;
            sides = [sa, sb];
          }
        }
      }
      memory.set(w.id, { around, sides });
    }
    between.set(`${from}>${to}`, sides);
    plans.push({ id: w.id, from, to, a, b, sides, off: [0, 0], nth: [0, 0], count: [1, 1], back: false, blocks, walls: passes });
  }

  const shared = new Map<string, [number, number, 0 | 1][]>();
  plans.forEach((p, n) => {
    for (const which of [0, 1] as const) {
      const side = p.sides[which];
      if (side === FREE) continue;
      const far = which === 0 ? at(p.b, p.sides[1], 0) : at(p.a, p.sides[0], 0);
      const key = `${side}${which === 0 ? p.from : p.to}`;
      const list = shared.get(key) ?? [];
      list.push([side % 2 === 0 ? far[1] : far[0], n, which]);
      shared.set(key, list);
    }
  });
  for (const ends of shared.values()) {
    ends.sort((p, q) => p[0] - q[0] || p[1] - q[1] || p[2] - q[2]);
    const count = ends.length;
    ends.forEach(([, n, which], i) => {
      const p = plans[n]!;
      const side = p.sides[which];
      const step = count > 1 ? Math.min((2 * reach(which === 0 ? p.a : p.b, side)) / (count - 1), 30) : 0;
      p.nth[which] = i - (count - 1) / 2;
      p.off[which] = p.nth[which] * step;
      p.count[which] = count;
    });
  }

  const middle = (p: Plan, k: number) => {
    const r = (k === 0 ? p.a : p.b).r;
    return p.sides[0] % 2 === 0 ? r.y + r.h / 2 : r.x + r.w / 2;
  };
  const endKey = (p: Plan, k: 0 | 1) => `${p.sides[k]}${k === 0 ? p.from : p.to}`;
  const bundles = new Map<string, Plan[]>();
  for (const p of plans) {
    const [sa, sb] = p.sides;
    if (sa === FREE || sb === FREE || (sa + 2) % 4 !== sb) continue;
    const key = [endKey(p, 0), endKey(p, 1)].sort().join("|");
    bundles.set(key, [...(bundles.get(key) ?? []), p]);
  }
  for (const members of bundles.values()) {
    const first = members[0]!;
    for (const p of members) p.back = p.from !== first.from;
    for (const k of [0, 1] as const) {
      const here = endKey(first, k);
      if (shared.get(here)!.length !== members.length) continue;
      const moved = members.map((p): [Plan, 0 | 1, number] => {
        const mine = endKey(p, 0) === here ? 0 : 1, other = mine === 0 ? 1 : 0;
        return [p, mine, middle(p, other) + p.off[other] - middle(p, mine)];
      });
      if (moved.every(([p, mine, off]) => Math.abs(off) <= reach(mine === 0 ? p.a : p.b, p.sides[mine]))) {
        for (const [p, mine, off] of moved) p.off[mine] = off;
        break;
      }
    }
  }
  for (const p of plans) {
    const [sa, sb] = p.sides;
    const pa = at(p.a, sa, p.off[0]), pb = at(p.b, sb, p.off[1]);
    const ahead = sa % 2 === 0 ? pb[1] - pa[1] : pb[0] - pa[0];
    const way = ahead > 0.5 ? 1 : ahead < -0.5 ? -1 : 0;
    const most = (p.count[0] + p.count[1]) / 2 - 1, lane = (p.nth[0] + p.nth[1]) * way;
    const path = best(p.a, sa, pa, p.b, sb, pb, { atStart: p.back, by: LANE * (p.back ? most - lane : most + lane) }, p.blocks, p.walls, Infinity);
    if (path) out.set(p.id, { points: path.points, label: labelAt(path.points) });
  }
  placeLabels(items, walls, open, out);
  return out;
}

const touches = (a: Rect, b: Rect) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;

const holds = (a: Rect, b: Rect) => a.x <= b.x && a.y <= b.y && a.x + a.w >= b.x + b.w && a.y + a.h >= b.y + b.h;

/** Moves labels that would cover another arrow, another label, an item or the frame of a section. */
function placeLabels(items: ReadonlyMap<string, Item>, walls: Item[], open: ReadonlySet<string>, routes: Map<string, Route>): void {
  const ids = [...routes.keys()].sort((a, b) => (a < b ? -1 : 1));
  const lines: { id: string; p: Point; q: Point }[] = [];
  for (const id of ids) {
    const { points } = routes.get(id)!;
    for (let k = 1; k < points.length; k++) lines.push({ id, p: points[k - 1]!, q: points[k]! });
  }
  const framed = (i: Item) => i.kind === "section" || open.has(i.id);
  const rooms = walls.map((i): Rect => (framed(i) ? grow(open.has(i.id) ? wallName(i) : title(i), 6) : i)), frames = walls.filter(framed);
  const taken: Rect[] = [];
  for (const id of ids) {
    const l = labelOf(items.get(id)!), route = routes.get(id)!;
    if (!l) continue;
    const parts = route.points
      .slice(1)
      .map((q, k) => ({ p: route.points[k]!, q, weight: Math.abs(route.points[k]![0] - q[0]) * 1.3 + Math.abs(route.points[k]![1] - q[1]) }))
      .sort((a, b) => b.weight - a.weight);
    const longest = Math.max(parts[0]!.weight, 1);
    let least = Infinity, found = route.label;
    // Only what is near can be in the way, and most labels are fine where they are.
    const xs = route.points.map((p) => p[0]), ys = route.points.map((p) => p[1]), more = l.w + l.h + 20;
    const x0 = Math.min(...xs) - more, y0 = Math.min(...ys) - more;
    const reach = { x: x0, y: y0, w: Math.max(...xs) + more - x0, h: Math.max(...ys) + more - y0 };
    const nearLines = lines.filter((n) => crosses(n.p, n.q, reach)), nearRooms = rooms.filter((r) => touches(r, reach));
    const nearTaken = taken.filter((r) => touches(r, reach)), nearFrames = frames.filter((r) => touches(r, reach));
    search: for (const { p, q, weight } of parts) {
      const dx = Math.abs(p[0] - q[0]), dy = Math.abs(p[1] - q[1]);
      const flat = dx > dy;
      const [len, along, half] = flat ? [dx, l.w, l.h / 2] : [dy, l.h, l.w / 2];
      for (const t of [0.5, 0.35, 0.65, 0.2, 0.8]) {
        // Above a line that runs across, to the right of one that runs down, and on the line only where nothing else is free.
        for (const [beside, extra] of (flat ? [[-1, 0], [1, 14], [0, 34]] : [[1, 0], [-1, 6], [0, 18]]) as [number, number][]) {
          let cost = (1 - weight / longest) * 60 + Math.abs(t - 0.5) * 40 + extra;
          if (beside === 0 && Math.min(t, 1 - t) * len < along / 2 + 14) cost += 50;
          if (cost >= least) continue;
          const away = beside * (half + 7);
          const x = p[0] + (q[0] - p[0]) * t, y = p[1] + (q[1] - p[1]) * t;
          const c: Point = flat ? [x, y + away] : [x + away, y];
          const r = { x: c[0] - l.w / 2, y: c[1] - l.h / 2, w: l.w, h: l.h };
          const near = grow(r, 1), close = grow(r, 3), wide = grow(r, 4);
          for (const n of nearLines) {
            if (cost >= least) break;
            if (n.id === id) {
              if (beside !== 0 && crosses(n.p, n.q, near)) cost += 80;
            } else if (crosses(n.p, n.q, close)) cost += 200;
          }
          for (const o of nearTaken) if (touches(o, wide)) cost += 400;
          for (const o of nearRooms) if (touches(o, near)) cost += 300;
          for (const o of nearFrames) if (touches(o, near) && !holds(o, near)) cost += 120;
          if (cost < least) {
            least = cost;
            found = c;
          }
          if (least <= 0) break search;
        }
      }
    }
    route.label = found;
    taken.push({ x: found[0] - l.w / 2, y: found[1] - l.h / 2, w: l.w, h: l.h });
  }
}
