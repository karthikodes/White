// Where arrows go. The same algorithm as src/route.rs, which explains it; a test keeps the two equal.
import { settleLabels } from "./label.ts";
import { nameRoom, shortWays, type Way } from "./snug.ts";
import { key, rowRect } from "./table.ts";
import { labelOf, lid, wallName, type Item, type Point, type Rect, type Shape } from "./look.ts";

export interface Route {
  points: Point[];
  label: Point;
  /** Where a line that runs down pauses behind the name of a section: after which point, from where to where. */
  pauses: Pause[];
}
export type Pause = [after: number, from: number, to: number];

const STUB = 22;
/** The least before a head: the head itself, and a corner. */
const LAST = 18;
const TIP = 1;
const DIRS: Point[] = [[1, 0], [0, 1], [-1, 0], [0, -1], [0, 0]];
const TURNED = 48; const AROUND = 200;
const LANE = 11;
/** A line so close to a frame looks like a part of it. */
const NEAR = 5, ALONG = 160;
/** How often a way is mended that goes through something, and what it costs then to lie on another arrow or to cross it. */
const DODGES = 2, SHARED = 120, OVER = 40;
/** So many pairs of sides may try a way round, and so many arrows on one board. Beyond that it is a tangle, and only takes time. */
const PAIRS = 3, ROUND = 10, APART = 8;
/** So far beside something a straight arrow passes it. */
const ASIDE = 8, SLIP = 6;
/** So much longer has the way round the name of a section to be, before a line goes on behind the name. */
const MUCH = 2;
type Piece = [Point, Point];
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
  /** It goes through something. */
  through: boolean;
}
/** What a detour has to look at: `alone`, while the sides are chosen, or where all others run. */
/** `apart` is for one that lies on another: it may turn a little earlier or later. */
type Round = "never" | "alone" | Piece[] | { apart: Piece[] };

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

/** Whether a piece that runs across goes over one that runs down. */
const cuts = ([a, c]: Piece, [b, d]: Piece) =>
  Math.abs(a[1] - c[1]) < 0.5 && Math.abs(b[0] - d[0]) < 0.5 && b[0] > Math.min(a[0], c[0]) && b[0] < Math.max(a[0], c[0]) && a[1] > Math.min(b[1], d[1]) && a[1] < Math.max(b[1], d[1]);
/** Whether two pieces run so close to each other for a while that one cannot tell them apart. */
function liesOn([a, c]: Piece, [b, d]: Piece): boolean {
  const shared = (k: 0 | 1) => Math.min(Math.max(a[k], c[k]), Math.max(b[k], d[k])) - Math.max(Math.min(a[k], c[k]), Math.min(b[k], d[k])) > 12;
  const even = (p: Point, q: Point, k: 0 | 1) => Math.abs(p[k] - q[k]) < 0.5;
  return (even(a, c, 1) && even(b, d, 1) && Math.abs(a[1] - b[1]) < 6 && shared(0)) || (even(a, c, 0) && even(b, d, 0) && Math.abs(a[0] - b[0]) < 6 && shared(1));
}
const pieces = (points: Point[]): Piece[] => points.slice(1).map((q, k) => [points[k]!, q]);

function best(a: End, sa: number, pa: Point, b: End, sb: number, pb: Point, bend: Bend, blocks: Rect[], walls: Wall[], around: Round, beat: number): Path | null {
  const da = DIRS[sa]!, db = DIRS[sb]!;
  const p = pa;
  const q: Point = [pb[0] + db[0] * TIP, pb[1] + db[1] * TIP];
  const facing = sa !== FREE && sb !== FREE && (sa + 2) % 4 === sb;
  const ahead = (q[0] - p[0]) * da[0] + (q[1] - p[1]) * da[1];
  // Around something in a section, a way runs half way between the boxes and the frame. It does not start between them.
  const home = walls.some(([w]) => holds(w, a.r) && holds(w, b.r));
  // The last piece is longer than the head, with a corner before it.
  const last = facing && ahead > 0 ? Math.max(Math.min(STUB, ahead / 2), Math.min(LAST, ahead - 6)) : home && sa === sb ? LAST - 2 : STUB;
  const first = facing && ahead > 0 ? Math.min(STUB, ahead - last) : last;
  const p1: Point = [p[0] + da[0] * first, p[1] + da[1] * first];
  const q1: Point = [q[0] + db[0] * last, q[1] + db[1] * last];
  const mx = (p1[0] + q1[0]) / 2, my = (p1[1] + q1[1]) / 2;
  const room = facing ? Math.max(ahead - first - last, 0) : 0;
  const most = Math.max(0, Math.min(bend.by, room));
  const from = bend.atStart ? p1 : q1, by = bend.atStart ? most : -most;
  const turn: Point = [from[0] + da[0] * by, from[1] + da[1] * by];
  let turned = facing || sa === FREE || sb === FREE ? 0 : TURNED;
  // Into the next line of a flow, far back to the left: out at the bottom and in at the top. At the sides others come and go.
  if (a.r.x - b.r.x - b.r.w > 240 && b.r.y - a.r.y - a.r.h >= 48) turned += (sa === 2 ? a.r.w / 2 : 0) + (sb === 0 ? b.r.w / 2 : 0);
  const left = Math.min(a.r.x, b.r.x) - STUB, right = Math.max(a.r.x + a.r.w, b.r.x + b.r.w) + STUB;
  const top = Math.min(a.r.y, b.r.y) - STUB, bottom = Math.max(a.r.y + a.r.h, b.r.y + b.r.h) + STUB;
  const shapes: Point[][] = [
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
  if (typeof around === "object" && "apart" in around) {
    for (const by of [LANE, 2 * LANE]) {
      for (const x of [right + by, left - by, mx - by, mx + by]) shapes.push([[x, p1[1]], [x, q1[1]]]);
      for (const y of [bottom + by, top - by, my - by, my + by]) shapes.push([[p1[0], y], [q1[0], y]]);
    }
  }
  // The corners of a diamond are drawn in. Whoever turns to go round something first leaves all of it behind.
  const clear = ({ r, shape }: End, at: Point, d: Point, stub: number): Point => {
    const past = d[0] > 0 ? r.x + r.w - at[0] : d[0] < 0 ? at[0] - r.x : d[1] > 0 ? r.y + r.h - at[1] : at[1] - r.y, by = shape !== null && past > stub - 6 ? past + 10 : stub;
    return [at[0] + d[0] * by, at[1] + d[1] * by];
  };
  const ownA = grow(a.r, -1), ownB = grow(b.r, -1);
  // What a way costs by itself, wherever it leads through.
  const alone = (s: Point[], p1: Point, q1: Point): Alone => {
    const [points, back] = tidy([p, p1, ...s, q1, q]);
    let cost = turned + back * 5000 + (points.length - 2) * 36 + (home && facing && points.length > 4 ? AROUND : 0);
    for (let k = 1; k < points.length; k++) {
      const u = points[k - 1]!, v = points[k]!;
      cost += Math.abs(u[0] - v[0]) + Math.abs(u[1] - v[1]);
      if (a.shape !== null && crosses(u, v, ownA)) cost += 3000;
      if (b.shape !== null && crosses(u, v, ownB)) cost += 3000;
    }
    return { cost, points };
  };
  const seen = typeof around !== "string", apart = typeof around === "object" && "apart" in around, taken: Piece[] = typeof around === "string" ? [] : "apart" in around ? around.apart : around;
  let found: Path | null = null;
  // The least bad way so far, and what it goes through.
  let least = Infinity, hits: Rect[] = [];
  let ways = shapes.map((s) => alone(s, p1, q1));
  for (let round = 0; ; round++) {
    for (const way of ways) {
      const { points } = way;
      let { cost } = way;
      // Equally good ways differ in the last digits. The first one stays.
      const limit: number = (found ? found.cost : beat) - 0.01;
      if (cost >= limit) continue;
      const hit: Rect[] = [];
      for (const r of blocks) {
        for (let k = 1; k < points.length; k++) {
          if (crosses(points[k - 1]!, points[k]!, r)) {
            hit.push(r);
            break;
          }
        }
      }
      cost += 900 * hit.length;
      for (const [r, free, each] of walls) cost += each * Math.max(crossings(points, r) - free, 0) + (along(points, r) > 24 ? ALONG : 0);
      // Beside what is in the way others may run already, and on one of its two sides fewer are crossed.
      if ((round > 0 || apart) && cost < limit) {
        const own = pieces(points);
        for (const t of taken) if (cost < limit) cost += (own.some((w) => liesOn(w, t)) ? SHARED : 0) + (own.some((w) => cuts(w, t) || cuts(t, w)) ? OVER : 0);
      }
      if (cost < least) [least, hits] = [cost, hit];
      if (cost < limit) found = { points, cost, through: hit.length > 0 };
    }
    // Something is in every way: right beside it, on either side, there is one that goes round.
    const [r] = hits;
    if (!r || round === DODGES || around === "never" || apart) return found;
    const p1 = clear(a, p, da, first), q1 = clear(b, q, db, last), xs = [p1[0], q1[0], mx], ys = [p1[1], q1[1], my];
    for (let k = 0; k < (seen ? 3 : 1); k++) {
      const by = 4 + LANE * k;
      xs.push(r.x - by, r.x + r.w + by);
      ys.push(r.y - by, r.y + r.h + by);
    }
    ways = xs.flatMap((x) => ys.flatMap((y) => [alone([[x, p1[1]], [x, y], [q1[0], y]], p1, q1), alone([[p1[0], y], [x, y], [x, q1[1]]], p1, q1)]));
  }
}
interface Alone {
  cost: number;
  points: Point[];
}

/** The sides that face each other, across and down, where the two stand like that. */
function straight(a: End, b: End): [number, number][] {
  const r = a.r, q = b.r, out: [number, number][] = [];
  if (a.shape === null || b.shape === null) return out;
  if (q.x > r.x + r.w) out.push([0, 2]);
  else if (r.x > q.x + q.w) out.push([2, 0]);
  if (a.row || b.row) return out;
  if (q.y > r.y + r.h) out.push([1, 3]);
  else if (r.y > q.y + q.h) out.push([3, 1]);
  return out;
}

const lengthOf = (p: Point[]) => p.reduce((sum, q, k) => sum + (k ? Math.abs(q[0] - p[k - 1]![0]) + Math.abs(q[1] - p[k - 1]![1]) : 0), 0);
/** Where lines that run down cross the name of a section. There is always some line left before and after, and room for a head. */
function pausesOf(p: Point[], names: Rect[]): Pause[] {
  const out: Pause[] = [];
  for (let k = 0; k < p.length - 1; k++) {
    const [x, a] = p[k]!, [x2, b] = p[k + 1]!, top = Math.min(a, b) + LAST, end = Math.max(a, b) - LAST;
    if (Math.abs(x - x2) >= 0.5) continue;
    const here = names.filter((r) => r.x - 3 < x && x < r.x + r.w + 3 && r.y - 1 > top && r.y + r.h + 1 < end).map((r): Pause => [k, r.y - 1, r.y + r.h + 1]).sort((q, r) => q[1] - r[1]);
    // In the direction of the line.
    out.push(...(a > b ? here.reverse().map(([k, a, b]): Pause => [k, b, a]) : here));
  }
  return out;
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
  /** Where it leaves and arrives beside the middle, to run straight past something that is in the way there. */
  aside: [number, number] | null;
  behind: Behind;
  paused: boolean;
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
  aside: [number, number] | null;
  behind: Behind;
  paused: boolean;
}
/** The way straight on behind the name of a section, if there is one. */
type Behind = { sides: [number, number]; aside: [number, number] } | null;
export type Memory = Map<string, Kept>;

const SHAPE_NUMBER: Record<string, number> = { rounded: 1, rectangle: 2, ellipse: 3, diamond: 4, pill: 5, cylinder: 6, layer: 7, block: 8, neurons: 9 };

const byId = (a: { id: string }, b: { id: string }) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0);

/** `open`: boxes that are open in this view. Their walls weigh more than the frame of a section. */
export function routes(items: ReadonlyMap<string, Item>, memory: Memory = new Map(), open: ReadonlySet<string> = new Set()): Map<string, Route> {
  const out = new Map<string, Route>();
  const plans: Plan[] = [];
  const walls: Item[] = [], arrows: Item[] = [];
  // The pieces of a drawing are in nobody's way, all of it is.
  const drawing = (id: string | null) => { const d = id ? items.get(items.get(id)?.inside ?? "") : undefined; return d?.kind === "drawing" ? d.id : null; };
  for (const i of items.values()) {
    if (i.kind === "arrow") arrows.push(i);
    else if (drawing(i.id)) continue;
    else if (i.kind === "drawing" || i.kind === "box" || i.kind === "note" || i.kind === "text" || i.kind === "image" || i.kind === "table" || (i.kind === "section" && i.text)) walls.push(i);
  }
  arrows.sort(byId);
  walls.sort(byId);
  const rooms = walls.map((i) => ({ id: i.id, r: open.has(i.id) ? wallName(i) : i.kind === "section" ? nameRoom(i) : grow(i, 8) }));
  const end = (id: string | null, row: string, p: Point | null): End | null => {
    const i = id ? items.get(id) : undefined, part = i && row ? rowRect(i, row) : null;
    if (part) return { r: part, shape: "rectangle", row: `|${key(row)}` };
    if (i && i.kind !== "arrow") return { r: i, shape: i.kind === "box" && !open.has(i.id) ? i.shape : "rectangle" };
    return p ? { r: { x: p[0], y: p[1], w: 0, h: 0 }, shape: null } : null;
  };
  // Going through a section one has nothing to do with is bad, but better than a way around the whole board.
  const frames = [...items.values()].filter((i) => i.kind === "section" || open.has(i.id)).sort((p, q) => (p.id < q.id ? -1 : 1));
  // The names of sections, and of boxes that are open.
  const names = rooms.filter(({ id }) => { const i = items.get(id)!; return (i.kind === "section" || open.has(id)) && !!i.text.trim(); }).map(({ r }) => r), called = new Set(names), named = (r: Rect) => called.has(r);
  const between = new Map<string, [number, number]>(), short = shortWays(items, open, (id) => !!drawing(id));
  for (const w of arrows) {
    if (short.has(w.id)) continue;
    const a = end(w.from, w.from_row, w.start), b = end(w.to, w.to_row, w.end);
    if (!a || !b) continue;
    const from = `${w.from ?? ""}${a.row ?? ""}`, to = `${w.to ?? ""}${b.row ?? ""}`;
    if (a.shape === null && b.shape === null) {
      const points: Point[] = [[a.r.x, a.r.y], [b.r.x, b.r.y]];
      out.set(w.id, { points, label: labelAt(points), pauses: [] });
      continue;
    }
    const x = Math.min(a.r.x, b.r.x) - 60, y = Math.min(a.r.y, b.r.y) - 60;
    const right = Math.max(a.r.x + a.r.w, b.r.x + b.r.w) + 60, bottom = Math.max(a.r.y + a.r.h, b.r.y + b.r.h) + 60;
    const blocks: Rect[] = [];
    const around = [a.r.x, a.r.y, a.r.w, a.r.h, a.row ? 7 : SHAPE_NUMBER[a.shape ?? ""] ?? 0, b.r.x, b.r.y, b.r.w, b.r.h, b.row ? 7 : SHAPE_NUMBER[b.shape ?? ""] ?? 0];
    const own = [drawing(w.from), drawing(w.to)];
    for (const { id, r } of rooms) {
      if (own.includes(id)) continue;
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
    const kept = memory.get(w.id), words = labelOf(w)?.h ?? 0;
    around.push(words);
    const there = between.get(`${from}>${to}`), back = between.get(`${to}>${from}`);
    let sides: [number, number] = [0, 0], aside: [number, number] | null = null, behind: Behind = null, paused = false;
    if (a.shape !== null && b.shape !== null && (there || back)) {
      sides = there ?? [back![1], back![0]];
    } else if (kept && kept.around.length === around.length && kept.around.every((v, k) => v === around[k])) {
      ({ sides, aside, behind, paused } = kept);
    } else {
      let cost = Infinity, through = false, long = Infinity;
      const leads = (sa: number, sb: number, oa: number, ob: number, around: Round, beat: number) => best(a, sa, at(a, sa, oa), b, sb, at(b, sb, ob), PLAIN, blocks, passes, around, beat);
      const way = (sa: number, sb: number, around: Round, beat: number) => leads(sa, sb, 0, 0, around, beat);
      for (const sa of sidesOf(a)) {
        for (const sb of sidesOf(b)) {
          const path = way(sa, sb, "never", cost);
          if (path) {
            ({ cost, through } = path);
            long = lengthOf(path.points);
            sides = [sa, sb];
          }
        }
      }
      // Straight on, but not through the middle of both: through that of one of them, or right beside the name of a section, or
      // a box, that is in the way there.
      for (const [sa, sb] of straight(a, b)) {
        const flat = sa % 2 === 0, middle = (r: Rect) => (flat ? r.y + r.h / 2 : r.x + r.w / 2);
        const ca = middle(a.r), cb = middle(b.r), ra = reach(a, sa), rb = reach(b, sb);
        const low = Math.max(ca - ra, cb - rb), high = Math.min(ca + ra, cb + rb);
        const spots = [ca, cb, ...blocks.flatMap((r) => (flat ? [r.y - ASIDE, r.y + r.h + ASIDE] : [r.x - ASIDE, r.x + r.w + ASIDE]))].filter((v) => v >= low && v <= high);
        spots.sort((p, q) => Math.abs(p - ca) - Math.abs(q - ca));
        for (const v of spots.slice(0, 6)) {
          const path = leads(sa, sb, v - ca, v - cb, "never", cost - 24);
          if (path && !path.through) [cost, through, long, sides, aside] = [path.cost + 24, false, lengthOf(path.points), [sa, sb], [v - ca, v - cb]];
        }
      }
      // The name of a section over the middle of a box: in or out beside it, at that end only.
      for (const [sa, sb] of straight(a, b)) {
        if (sa % 2 === 0) continue;
        for (const k of [0, 1]) {
          const e = k ? b : a, mid = e.r.x + e.r.w / 2;
          for (const r of blocks) {
            if (!named(r) || r.x >= mid + ASIDE || mid - ASIDE >= r.x + r.w) continue;
            for (const v of [r.x - ASIDE, r.x + r.w + ASIDE]) {
              if (Math.abs(v - mid) > reach(e, k ? sb : sa)) continue;
              const off: [number, number] = k ? [0, v - mid] : [v - mid, 0], path = leads(sa, sb, off[0], off[1], "never", cost - 24);
              if (path && !path.through) [cost, through, long, sides, aside] = [path.cost + 24, false, lengthOf(path.points), [sa, sb], off];
            }
          }
        }
      }
      // Something is in the way from every side. The best few get a chance to go round it.
      if (through) {
        const all = sidesOf(a).flatMap((sa) => sidesOf(b).map((sb) => ({ sa, sb, cost: way(sa, sb, "never", Infinity)?.cost ?? Infinity }))).sort((x, y) => x.cost - y.cost);
        for (const { sa, sb } of all.slice(0, PAIRS)) {
          const path = way(sa, sb, "alone", cost);
          if (path) [cost, long, sides, aside] = [path.cost, lengthOf(path.points), [sa, sb], null];
        }
      }
      // The name of a section over all of the box: where the way round is much longer, the line runs straight down and pauses
      // behind the words, as it does at its own.
      if (blocks.some(named)) for (const [sa, sb] of straight(a, b)) {
        if (sa % 2 === 0) continue;
        const ca = a.r.x + a.r.w / 2, cb = b.r.x + b.r.w / 2;
        for (const v of [ca, cb]) {
          if (Math.abs(v - ca) > reach(a, sa) || Math.abs(v - cb) > reach(b, sb)) continue;
          const path = best(a, sa, at(a, sa, v - ca), b, sb, at(b, sb, v - cb), PLAIN, blocks.filter((r) => !named(r)), passes, "never", Infinity);
          if (!path || path.through || path.points.length !== 2 || lengthOf(path.points) >= long) continue;
          // Its own words stand beside a piece of it, and not on the name.
          if (words) {
            const [[px, py], [, qy]] = path.points as [Point, Point], top = Math.min(py, qy), end = Math.max(py, qy);
            const over = names.filter((r) => r.x < px && px < r.x + r.w && r.y > top && r.y + r.h < end);
            if (Math.max(Math.min(end, ...over.map((r) => r.y)) - top, end - Math.max(top, ...over.map((r) => r.y + r.h))) <= words + 20) continue;
          }
          if (lengthOf(path.points) * MUCH < long) [long, sides, aside, paused] = [lengthOf(path.points), [sa, sb], [v - ca, v - cb], true];
          else if (!paused) behind ??= { sides: [sa, sb], aside: [v - ca, v - cb] };
        }
      }
      memory.set(w.id, { around, sides, aside, behind, paused });
    }
    between.set(`${from}>${to}`, sides);
    plans.push({ id: w.id, from, to, a, b, sides, off: [0, 0], aside, nth: [0, 0], count: [1, 1], back: false, blocks, walls: passes, behind, paused });
  }
  // Where one line goes on behind a name to reach a box, the others that come from there do the same.
  const reached = new Set(plans.filter((p) => p.paused).flatMap((p) => [p.from, p.to]));
  for (const p of plans) {
    if (!p.paused && p.behind && (reached.has(p.from) || reached.has(p.to))) Object.assign(p, p.behind, { paused: true });
    if (p.paused) p.blocks = p.blocks.filter((r) => !named(r));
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

  // Several that come straight from where they are, into a wide side: each goes straight on, if they do not get too close.
  for (const ends of shared.values()) {
    if (ends.length < 2) continue;
    const to = ends.map(([, n, which]) => {
      const p = plans[n]!, side = p.sides[which], other = which ? 0 : 1, mine = which ? p.b : p.a, mid = ({ r }: End) => (side % 2 === 0 ? r.y + r.h / 2 : r.x + r.w / 2), off = mid(which ? p.a : p.b) - mid(mine);
      return { p, which, off, alone: (side + 2) % 4 === p.sides[other] && p.count[other] === 1 && p.a.shape !== null && p.b.shape !== null && Math.abs(off) <= reach(mine, side) };
    });
    if (to.every((t, k) => t.alone && (!k || t.off - to[k - 1]!.off >= 24))) for (const t of to) t.p.off[t.which] = t.off;
  }

  // Beside the middle only where no other arrow needs the room.
  for (const p of plans) if (p.aside?.every((v, k) => !v || p.count[k] === 1)) p.off = [p.aside[0] || p.off[0], p.aside[1] || p.off[1]];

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
  // First all whose way is free, then those that have to go round something: they see where the others run.
  const lead = (p: Plan, around: Round): Path | null => {
    const [sa, sb] = p.sides;
    let pa = at(p.a, sa, p.off[0]), pb = at(p.b, sb, p.off[1]);
    // A step of a few points looks like a slip. One end moves over, and the line is straight.
    const step = sa % 2 === 0 ? pb[1] - pa[1] : pb[0] - pa[0];
    if (sa !== FREE && sb !== FREE && (sa + 2) % 4 === sb && Math.abs(step) < SLIP) {
      if (Math.abs(p.off[1] - step) <= reach(p.b, sb)) pb = at(p.b, sb, p.off[1] - step);
      else if (Math.abs(p.off[0] + step) <= reach(p.a, sa)) pa = at(p.a, sa, p.off[0] + step);
    }
    const ahead = sa % 2 === 0 ? pb[1] - pa[1] : pb[0] - pa[0];
    const way = ahead > 0.5 ? 1 : ahead < -0.5 ? -1 : 0;
    const most = (p.count[0] + p.count[1]) / 2 - 1, lane = (p.nth[0] + p.nth[1]) * way;
    return best(p.a, sa, pa, p.b, sb, pb, { atStart: p.back, by: LANE * (p.back ? most - lane : most + lane) }, p.blocks, p.walls, around, Infinity);
  };
  const later: number[] = [], ways = plans.map((p, n): Point[] | null => {
    const path = lead(p, "never");
    if (path?.through && later.length < ROUND) return later.push(n), null;
    return path && path.points;
  });
  const taken = ways.flatMap((w) => (w ? pieces(w) : []));
  for (const n of later) {
    const w = (ways[n] = lead(plans[n]!, taken)?.points ?? null);
    if (w) taken.push(...pieces(w));
  }
  // Two that have nothing to do with each other and lie on one line read like one arrow. The later one moves over.
  const cut = ways.map((w) => (w ? pieces(w) : []));
  let moved = 0;
  plans.forEach((p, n) => {
    const own = cut[n]!, apart = (q: Plan) => p.from !== q.from && p.from !== q.to && p.to !== q.from && p.to !== q.to;
    if (moved === APART || !own.length || !plans.some((q, m) => m < n && apart(q) && cut[m]!.some((t) => own.some((o) => liesOn(o, t))))) return;
    moved++;
    const path = lead(p, { apart: cut.flatMap((w, m) => (m === n ? [] : w)) });
    if (path && !path.through) [ways[n], cut[n]] = [path.points, pieces(path.points)];
  });
  plans.forEach((p, n) => {
    const points = ways[n];
    if (points) out.set(p.id, { points, label: labelAt(points), pauses: pausesOf(points, names) });
  });
  for (const [id, { points, label }] of short) out.set(id, { points, label, pauses: pausesOf(points, names) });
  placeLabels(items, walls, open, out, short);
  settleLabels(items, walls, open, drawing, out);
  return out;
}

const touches = (a: Rect, b: Rect) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;

const holds = (a: Rect, b: Rect) => a.x <= b.x && a.y <= b.y && a.x + a.w >= b.x + b.w && a.y + a.h >= b.y + b.h;

/** Moves labels that would cover another arrow, another label, an item or the frame of a section. */
function placeLabels(items: ReadonlyMap<string, Item>, walls: Item[], open: ReadonlySet<string>, routes: Map<string, Route>, short: ReadonlyMap<string, Way>): void {
  const ids = [...routes.keys()].sort((a, b) => (a < b ? -1 : 1));
  const lines: { id: string; p: Point; q: Point }[] = [];
  for (const id of ids) {
    const { points } = routes.get(id)!;
    for (let k = 1; k < points.length; k++) lines.push({ id, p: points[k - 1]!, q: points[k]! });
  }
  const framed = (i: Item) => i.kind === "section" || open.has(i.id);
  const rooms = walls.map((i): Rect => (framed(i) ? grow(open.has(i.id) ? wallName(i) : nameRoom(i), 6) : i)), frames = walls.filter(framed);
  const taken: Rect[] = [];
  for (const [id, { label }] of short) {
    const l = labelOf(items.get(id)!);
    if (l) taken.push({ x: label[0] - l.w / 2, y: label[1] - l.h / 2, w: l.w, h: l.h });
  }
  for (const id of ids) {
    if (short.has(id)) continue;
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
