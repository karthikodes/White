// Mouse, touch, pen and keyboard on the board.
import { born, blank, nameOf, onGrid, heightFor, type Item, type Font, type Kind, type Point, type Rect, type Shape, type Size } from "./look.ts";
import { isLayer, usualLayer } from "./layers.ts";
import { decide } from "./maybe.ts";
import { DOTS, HANDLES, canvas, choiceAt, corners, dotsOf, dotted, doorOf, drawnWays, labelBox, nameBox, overlay, plusAt, totalOf, wordsUnder } from "./draw.ts";
import { fitted, follow, startEditing, stopEditing, tick } from "./edit.ts";
import { pageId } from "./key.ts";
import { safe } from "./rich.ts";
import { addColumn, addRow, enter, pullBorder } from "./cells.ts";
import { cellAt, grid, tint, cells as cellsOf } from "./table.ts";
import { chartOf, isChart, isGrid } from "./chart.ts";
import { markAt, onName, pull, rest, type Spot } from "./numbers.ts";
import { LEAST } from "./plot.ts";
import { arrive, fit, goTo, hasArrived, overview, slideAll, stopTrip, takeView, zoomAt } from "./motion.ts";
import { ALL, back, enter as goInside, hasLevels, levelItems, showThem, toLevel, toggle } from "./levels.ts";
import { bring, fetchFrom, openFile, takeWords, titleIn } from "./files.ts";
import { branch, forget, keepTidy, linesNow, pointAt, pointed, putBack, quick, tidying } from "./more.ts";
import { isLiteral, letters, originOf, pointsOf } from "./free.ts";
import { pieceOf, drawingNow, allSums,
  all, app, around, bottom, boundsOf, boxAt, commit, contents, has, here, hold, hooks, inner, inOrder, isDeep, items, newId, opened, preview, refold, right, select, selection, send, shiftAt, stands, tell, touched,
  toWorld, touches, view, within,
  type Op, sourceOf,
} from "./state.ts";

export type Tool = "select" | "hand" | "point" | "eraser" | Kind;
export const tool = {
  now: "select" as Tool,
  shape: "rounded" as Shape,
  /** Free words, or a heading. Only for the next one. */
  size: "m" as Size,
  /** What the last chosen colour was, for the next item of the same kind. */
  color: {} as Partial<Record<Kind, string>>,
  /** The same for arrows and the pen. */
  arrow: { heads: "end", style: "fill" } as Pick<Item, "heads" | "style">,
  pen: "m" as Size,
  font: {} as Partial<Record<Kind, Font>>,
  /** Where an arrow made with two clicks starts, between the first click and the second. */
  from: null as string | null,
  fromRow: "",
  changed: () => {},
};
export function pick(t: Tool, shape?: Shape): void {
  tool.size = "m";
  if (app.editing) stopEditing();
  tool.now = t;
  tool.from = null;
  tool.fromRow = overlay.row = "";
  overlay.draft = null;
  if (shape) tool.shape = shape;
  if (t !== "select" && t !== "hand" && t !== "point") select([]);
  tool.changed();
  cursor();
}

const round = Math.round;
const DEFAULT: Partial<Record<Kind, [number, number]>> = { box: [144, 72], note: [192, 120], section: [456, 312], text: [60, 20] };

const usual = (kind: Kind): [number, number] => (kind === "box" && isLayer({ kind, shape: tool.shape }) ? usualLayer({ ...blank("", kind), shape: tool.shape } as Item) : born.snug && kind === "box" ? [168, 44] : born.snug && kind === "note" ? [216, 44] : DEFAULT[kind]!);

// Finding things

type Hit =
  | { at: "corner"; which: number }
  | { at: "dot"; which: number }
  | { at: "end"; id: string; which: 0 | 1 }
  /** Between two columns of the chosen table. */
  | { at: "border"; which: number }
  /** `piece` is what lies there of a drawing that is chosen as a whole. */
  | { at: "item"; id: string; piece?: string }
  | { at: "inside"; id: string }
  /** The sign on a closed box that goes in. */
  | { at: "door"; id: string }
  | { at: "offer"; id: string; keep: boolean }
  /** The end of a mark in the chosen chart. */
  | { at: "pull"; id: string; spot: Spot }
  | null;

function near(p: Point, x: number, y: number, far: number): boolean {
  return Math.hypot(p[0] - x, p[1] - y) <= far / view.zoom;
}
function toLine(p: Point, a: Point, b: Point): number {
  const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
  const t = Math.max(0, Math.min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy || 1)));
  return Math.hypot(p[0] - a[0] - dx * t, p[1] - a[1] - dy * t);
}

function frame(): { r: Rect; off: number } | null {
  const solids = [...selection].map((i) => items.get(i)).filter((i): i is Item => !!i && i.kind !== "arrow");
  const r = around(solids);
  return r && { r, off: (solids.length > 1 ? 12 : 4) / view.zoom };
}

/** So large in its drawing that it is the ground for the others. */
const isGround = (i: Item): boolean => { const d = items.get(pieceOf(i.id) ?? ""); return !!d && i.w * i.h > d.w * d.h * 0.8; };
/** What lies there. A drawing is one thing, until somebody has chosen a piece of it: then its pieces are. */
export function hit(x: number, y: number, touch: boolean): Hit {
  const h = hitOne(x, y, touch), d = h?.at === "item" ? pieceOf(h.id) : null;
  if (!d || h?.at !== "item") return h;
  if (drawingNow() !== d) return { at: "item", id: d, piece: h.id };
  // The ground is not pulled away by accident: only a click takes it.
  return isGround(items.get(h.id)!) && !selection.has(h.id) ? { at: "inside", id: h.id } : h;
}
function hitOne(x: number, y: number, touch: boolean): Hit {
  const reach = touch ? 20 : 9;
  if (!app.editing && tool.now === "select") {
    const offer = choiceAt(x, y, touch ? 9 : 2);
    if (offer) return { at: "offer", ...offer };
    if (selection.size === 1) {
      const id = [...selection][0]!, r = drawnWays.get(id);
      if (r && items.get(id)?.kind === "arrow") {
        if (near(r.points[r.points.length - 1]!, x, y, reach + 3)) return { at: "end", id, which: 1 };
        if (near(r.points[0]!, x, y, reach + 3)) return { at: "end", id, which: 0 };
      }
    }
    const f = overlay.quiet ? null : frame();
    if (f) {
      const { r, off } = f;
      for (const k of corners(r)) {
        const [u, v] = HANDLES[k]!;
        if (near([r.x + r.w * u + (u ? off : -off), r.y + r.h * v + (v ? off : -off)], x, y, reach)) return { at: "corner", which: k };
      }
    }
    const one = dotted();
    if (one) {
      const mark = isChart(one) && !one.maybe && markAt(one, x - one.x, y - one.y, (touch ? 15 : 7) / view.zoom, true);
      if (mark) return { at: "pull", id: one.id, spot: mark };
      if (isGrid(one) && y > one.y && y < bottom(one)) {
        const k = grid(one).xs.findIndex((to, n) => n > 0 && Math.abs(one.x + to - x) < (touch ? 12 : 5) / view.zoom);
        if (k > 0) return { at: "border", which: k - 1 };
      }
      if (!overlay.quiet) for (const k of dotsOf(one, one)) {
        if (near(plusAt(one, one, k), x, y, reach + 2)) return { at: "dot", which: k };
      }
    }
  }
  const order = inOrder(), now = performance.now(), more = (touch ? 10 : 3) / view.zoom;
  for (let k = order.length - 1; k >= 0; k--) {
    const i = order[k]!;
    // Of a drawing only what is in it can be pointed at.
    if (!hasArrived(i.id, now) || i.kind === "drawing") continue;
    const d = tool.now === "select" ? doorOf(i) : null;
    if (d && has({ x: d.x - more, y: d.y - more, w: d.w + 2 * more, h: d.h + 2 * more }, x, y)) return { at: "door", id: i.id };
    if (i.kind === "arrow") {
      const r = drawnWays.get(i.id);
      if (!r) continue;
      const l = labelBox(i, r);
      if (l && has(l.rect, x, y)) return { at: "item", id: i.id };
      for (let n = 1; n < r.points.length; n++) {
        if (toLine([x, y], r.points[n - 1]!, r.points[n]!) < (touch ? 14 : 7) / view.zoom) return { at: "item", id: i.id };
      }
    } else if (i.kind === "section" || opened.has(i.id)) {
      const name = i.kind === "section" ? nameBox(i) : { x: i.x + 12, y: i.y, w: i.w - 24 };
      if (i.kind !== "section" && has({ ...name, h: 44 }, x, y)) return { at: "item", id: i.id };
      if (i.kind === "section" && i.text && has({ x: name.x - 6, y: name.y - 3, w: name.w + 12, h: i.y - name.y + 3 }, x, y)) return { at: "item", id: i.id };
      if (!has({ x: i.x - more, y: i.y - more, w: i.w + 2 * more, h: i.h + 2 * more }, x, y)) continue;
      const edge = 8 / view.zoom;
      const border = x < i.x + edge || x > right(i) - edge || y < i.y + edge || y > bottom(i) - edge;
      return border || selection.has(i.id) ? { at: "item", id: i.id } : { at: "inside", id: i.id };
    } else if (i.kind === "pen" && i.path) {
      const far = (touch ? 16 : 8) / view.zoom;
      if (!has({ x: i.x - far, y: i.y - far, w: i.w + 2 * far, h: i.h + 2 * far }, x, y)) continue;
      const lines = pointsOf(i), crossed = (l: Point[]) => l.filter((p, n) => { const q = l[n ? n - 1 : l.length - 1]!; return p[1] > y !== q[1] > y && x < ((q[0] - p[0]) * (y - p[1])) / (q[1] - p[1]) + p[0]; }).length;
      if ((i.fill && i.fill !== "none" && lines.some((l) => crossed(l) % 2)) || lines.some((l) => l.some((p, n) => n > 0 && toLine([x, y], l[n - 1]!, p) < far))) return { at: "item", id: i.id };
    } else if (i.kind === "pen") {
      if (onStroke(i, x, y, touch)) return { at: "item", id: i.id };
    } else if (has({ x: i.x - more, y: i.y - more, w: i.w + 2 * more, h: i.h + 2 * more }, x, y)) return { at: "item", id: i.id };
  }
  return null;
}

/** Whether a line of the pen goes through here. */
function onStroke(i: Item, x: number, y: number, touch: boolean): boolean {
  const p = i.points, far = (touch ? 16 : 8) / view.zoom;
  if (!has({ x: i.x - far, y: i.y - far, w: i.w + 2 * far, h: i.h + 2 * far }, x, y)) return false;
  let [mx, my] = [1, 1];
  for (let n = 0; n < p.length; n += 2) [mx, my] = [Math.max(mx, p[n]!), Math.max(my, p[n + 1]!)];
  for (let n = 2; n < p.length; n += 2) {
    const at = (q: number): Point => [i.x + (p[q]! * i.w) / mx, i.y + (p[q + 1]! * i.h) / my];
    if (toLine([x, y], at(n - 2), at(n)) < far) return true;
  }
  return false;
}

/** What an arrow would hang on here: items first, then a section. */
function under(x: number, y: number, not: string | null): Item | null {
  const order = inOrder();
  for (let k = order.length - 1; k >= 0; k--) {
    const i = order[k]!;
    if (i.id === not || i.kind === "arrow" || i.kind === "pen" || !has({ x: i.x - 10, y: i.y - 10, w: i.w + 20, h: i.h + 20 }, x, y)) continue;
    // In a drawing a shape, and only the ground stands for all of it.
    if ((pieceOf(i.id) && (i.kind === "text" || isGround(i))) || (i.kind === "drawing" && pieceOf(not ?? "") === i.id)) continue;
    return i;
  }
  return null;
}

/** The box that shares an inside or has numbers in it, or the section with a sum, that the pointer is on: a section only at its sum. */
function withNumbers(x: number, y: number): string {
  const sums = allSums();
  const on = (i: Item) => { const d = inner.has(i.id) && !opened.has(i.id) ? doorOf(i) : null; return d ? has(i, x, y) || has(d, x, y) : has(totalOf(i) ?? { x: 0, y: 0, w: 0, h: 0 }, x, y); };
  return inOrder().findLast((i) => (sums.has(i.id) || i.same) && on(i))?.id ?? "";
}
/** The words of the first cell of the row at this height, if arrows can hang on it. */
function rowAt(i: Item | null, x: number, y: number): string {
  if (!i || !isGrid(i)) return "";
  const row = cellAt(i, x, y)[0];
  return row > 0 ? tint(cellsOf(i.text.split("\n")[row + 1] ?? "")[0]!)[0] : "";
}

// Snapping

function snap(r: Rect, skip: Set<string>, lines: { x: number[]; y: number[] }, free: boolean): Point {
  overlay.guides = [];
  if (free) return [0, 0];
  const far = 6 / view.zoom;
  const seen = { x: view.x, y: view.y, w: innerWidth / view.zoom, h: innerHeight / view.zoom };
  // The pieces of a drawing line up with each other, and everything else with the drawing.
  const home = [...skip].map(pieceOf)[0] ?? null;
  const others = inOrder().filter((i) => i.kind !== "arrow" && i.kind !== "pen" && !skip.has(i.id) && pieceOf(i.id) === home && touches(i, seen));
  const best = { x: far, y: far, dx: 0, dy: 0 };
  for (const o of others) {
    for (const mine of lines.x) for (const its of [o.x, o.x + o.w / 2, right(o)]) {
      const d = its - (r.x + r.w * mine);
      if (Math.abs(d) < best.x) [best.x, best.dx] = [Math.abs(d), d];
    }
    for (const mine of lines.y) for (const its of [o.y, o.y + o.h / 2, bottom(o)]) {
      const d = its - (r.y + r.h * mine);
      if (Math.abs(d) < best.y) [best.y, best.dy] = [Math.abs(d), d];
    }
  }
  // Where nothing is near to line up with, things stand on the dots or half way between.
  const [ex, ey] = [r.x + r.w * lines.x[0]!, r.y + r.h * lines.y[0]!];
  if (best.x >= far) best.dx = home ? 0 : onGrid(ex) - ex;
  if (best.y >= far) best.dy = home ? 0 : onGrid(ey) - ey;
  const to = { ...r, x: r.x + best.dx, y: r.y + best.dy };
  const same = (a: number, b: number) => Math.abs(a - b) < 0.6;
  for (const mine of lines.x) {
    const x = to.x + to.w * mine;
    const on = others.filter((o) => [o.x, o.x + o.w / 2, right(o)].some((v) => same(v, x)));
    if (!on.length || best.x >= far) continue;
    overlay.guides.push([[x, Math.min(to.y, ...on.map((o) => o.y)) - 14], [x, Math.max(bottom(to), ...on.map(bottom)) + 14]]);
  }
  for (const mine of lines.y) {
    const y = to.y + to.h * mine;
    const on = others.filter((o) => [o.y, o.y + o.h / 2, bottom(o)].some((v) => same(v, y)));
    if (!on.length || best.y >= far) continue;
    overlay.guides.push([[Math.min(to.x, ...on.map((o) => o.x)) - 14, y], [Math.max(right(to), ...on.map(right)) + 14, y]]);
  }
  return [best.dx, best.dy];
}

// Gestures: each pointer press starts one, which hears about every move and about the end.

interface Gesture {
  move(x: number, y: number, e: PointerEvent): void;
  end(x: number, y: number, e: PointerEvent): void;
  cancel?(): void;
}
let doing: Gesture | null = null;
const fingers = new Map<number, Point>();
let pinch: { far: number; zoom: number; at: Point } | null = null;
let space = false;
let press = 0;

/** Sends at most every 33 ms while something is dragged, and once more at the end. */
function stream(gesture: string): (ops: Op[], last?: boolean) => void {
  let sent = 0;
  return (ops, last = false) => {
    const now = performance.now();
    if (!last && now - sent < 33) {
      // Show it here now. The next message carries the newest place anyway.
      return preview(ops, gesture);
    }
    sent = now;
    commit(ops, gesture);
  };
}

/** The person moves the board: from now on the view is theirs. */
function byHand(to: typeof view): void {
  takeView();
  goTo(to, false);
}
function zoomBy(x: number, y: number, zoom: number, smooth = false): void {
  takeView();
  zoomAt(x, y, zoom, smooth);
}

function pan(sx: number, sy: number): Gesture {
  const from = { ...view };
  document.body.classList.add("grabbing");
  return {
    move: (_x, _y, e) => byHand({ ...from, x: from.x - (e.clientX - sx) / from.zoom, y: from.y - (e.clientY - sy) / from.zoom }),
    end: () => document.body.classList.remove("grabbing"),
    cancel: () => document.body.classList.remove("grabbing"),
  };
}

function marquee(x0: number, y0: number, add: boolean): Gesture {
  const start = add ? new Set(selection) : new Set<string>(), home = drawingNow();
  if (!add) select([]);
  return {
    move(x, y) {
      const m = { x: Math.min(x, x0), y: Math.min(y, y0), w: Math.abs(x - x0), h: Math.abs(y - y0) };
      overlay.marquee = m;
      const inside = [...items.values()].filter((i) => {
        // From within a drawing its pieces, and from outside only all of it.
        if (pieceOf(i.id) !== home) return false;
        const b = boundsOf(i);
        if (!b) return false;
        // Sections and arrows only when the whole of them is in the frame.
        const whole = b.x >= m.x && b.y >= m.y && right(b) <= right(m) && bottom(b) <= bottom(m);
        return i.kind === "section" || i.kind === "arrow" || opened.has(i.id) ? whole : touches(b, m);
      });
      select([...start, ...inside.map((i) => i.id)]);
      tell("paint");
    },
    end: () => {
      overlay.marquee = null;
      tell("paint");
    },
    cancel: () => (overlay.marquee = null),
  };
}

/** What is in these boxes, as it is stored, and the arrows from and to it. */
function deepOf(list: Item[]): Item[] {
  const ids = new Set(list.map((i) => i.id)), deep = within(ids), known = new Set([...ids, ...deep.map((i) => i.id)]);
  if (deep.length) for (const a of all.values()) if (a.kind === "arrow" && a.from && a.to && !ids.has(a.id) && known.has(a.from) && known.has(a.to)) deep.push(a);
  return deep;
}
/** Whether something in it has the inside of a box that does not come along. */
const withShares = (list: Item[]) => { const all_ = [...list, ...deepOf(list)], ids = new Set(all_.map((i) => i.id)); return all_.some((i) => i.same && !ids.has(sourceOf(i.same))); };
/** The same for another board, where the box that has a shared inside is not: the first one that shares it gets it as its own, the others share it from there. */
function onItsOwn(list: Item[]): { list: Item[]; deep: Item[] } {
  const out = [...list, ...deepOf(list)].map((i) => ({ ...i })), has = new Map<string, string>(), mine = new Set(out.map((i) => i.id));
  // What comes along can share an inside again. There is an end, as nothing is inside itself.
  for (let k = 0; k < out.length && out.length < 20_000; k++) {
    const i = out[k]!, real = i.same && sourceOf(i.same);
    if (!real || mine.has(real)) continue;
    i.same = has.get(real) ?? null;
    if (i.same) continue;
    has.set(real, i.id);
    const inside = deepOf([all.get(real)!]), names = new Map(inside.map((o) => [o.id, newId(`${o.id.slice(0, 24)}_`)])), name = (id: string | null) => id && (names.get(id) ?? (id === real ? i.id : id));
    out.push(...inside.map((o) => ({ ...o, id: names.get(o.id)!, inside: name(o.inside), same: name(o.same), from: name(o.from), to: name(o.to) })));
  }
  return { list: out.slice(0, list.length), deep: out.slice(list.length) };
}
/** A copy of a piece stays in its drawing, in the numbers of that. */
function inDrawing(i: Item, dx: number, dy: number): Partial<Item> {
  const home = pieceOf(i.id), d = items.get(home ?? "");
  if (!d) return {};
  const [ox, oy] = originOf(d), fine = (v: number) => Math.round(v * 10) / 10;
  return { inside: home, x: fine(i.x + dx - ox), y: fine(i.y + dy - oy) };
}
function copies(list: Item[], dx: number, dy: number, deep = deepOf(list)): Item[] {
  const names = new Map(list.map((i) => [i.id, newId(i.id.replace(/_[a-z0-9]{6}$/, "").slice(0, 24) + "_")] as const));
  let z = Math.max(0, ...[...items.values()].map((i) => i.z));
  const shift = (p: Point | null): Point | null => p && [p[0] + dx, p[1] + dy];
  // What is in a box that is copied comes along, at the same places in the new one.
  for (const i of deep) names.set(i.id, newId(i.id.replace(/_[a-z0-9]{6}$/, "").slice(0, 24) + "_"));
  const name = (id: string | null) => id && (names.get(id) ?? id);
  const inner = [...deep].sort((a, b) => Number(a.kind === "arrow") - Number(b.kind === "arrow")).map((i) => ({ ...structuredClone(i), id: names.get(i.id)!, inside: name(i.inside), same: name(i.same), from: name(i.from), to: name(i.to), edited_by: "" }));
  // Boxes first, then what is in them.
  const outer: Item[] = [...list]
    .sort((a, b) => Number(a.kind === "arrow") - Number(b.kind === "arrow") || a.z - b.z)
    .flatMap((i) => {
      const way = i.kind === "arrow" ? drawnWays.get(i.id)?.points : null;
      const link = (id: string | null, p: Point | null, end: Point | undefined): [string | null, Point | null] => {
        if (!id) return [null, shift(p)];
        const copy = names.get(id);
        return copy ? [copy, null] : [null, shift(end ?? null)];
      };
      const [from, start] = link(i.from, i.start, way?.[0]);
      const [to, end] = link(i.to, i.end, way?.[way.length - 1]);
      if (i.kind === "arrow" && !((from || start) && (to || end))) return [];
      return [{ ...structuredClone(i), id: names.get(i.id)!, from, to, start, end, x: round(i.x + dx), y: round(i.y + dy), z: ++z, edited_by: "", inside: null, same: name(i.same), ...inDrawing(i, dx, dy) }];
    });
  // Those that share an inside come after the one that has it, and arrows after both their ends.
  const all_ = [...outer.filter((i) => i.kind !== "arrow"), ...inner, ...outer.filter((i) => i.kind === "arrow")], late = (i: Item) => (i.kind === "arrow" ? 2 : i.same ? 1 : 0);
  return all_.sort((a, b) => late(a) - late(b));
}
export const adding = (list: Item[]): Op[] => list.map((i) => ({ add: Object.fromEntries(Object.entries(i).filter(([, v]) => v !== null && v !== "")) }));

/** One more box with the same inside as this one, beside it. */
export function shareInside(one: Item): void {
  const [next] = copies([one], one.w + 56, 0, []);
  Object.assign(next!, { same: sourceOf(one.id), times: 0 });
  const taken = () => [...items.values()].some((o) => o.kind !== "arrow" && o.kind !== "section" && o.x < next!.x + next!.w && next!.x < o.x + o.w && o.y < next!.y + next!.h && next!.y < o.y + o.h);
  for (let k = 0; k < 40 && taken(); k++) next!.y += one.h + 32;
  commit(adding([next!]));
  select([next!.id]);
  startEditing(next!.id);
}
/** What it shared is copied into it, and from now on both go their own way. */
export function ownInside(one: Item): void {
  const [box, ...inside] = copies([all.get(sourceOf(one.id))!], 0, 0);
  commit([{ set: one.id, to: { same: null } }, ...adding(inside.map((i) => (i.inside === box!.id ? { ...i, inside: one.id } : i)))]);
}

/** The chosen items and what sections among them carry, and arrows that run between them. */
function carried(ids: Iterable<string>): Item[] {
  const all = new Set<Item>();
  for (const id of ids) {
    const i = items.get(id);
    if (!i) continue;
    all.add(i);
    contents(i).forEach((c) => all.add(c));
  }
  // What is in a box goes with it, and is not carried a second time.
  const own = new Set(within([...all].map((i) => i.id)).map((i) => i.id));
  return [...all].filter((i) => !own.has(i.id));
}
/** These items, what is in them, and the arrows between them. */
export const withAll = (ids: Iterable<string>): Item[] => withArrows(carried(ids));
function withArrows(list: Item[]): Item[] {
  const ids = new Set(list.map((i) => i.id));
  return [...new Set([...list, ...[...items.values()].filter((i) => i.kind === "arrow" && !stands.has(i.id) && ids.has(i.from ?? "") && ids.has(i.to ?? ""))])];
}

function moveThem(x0: number, y0: number, e: PointerEvent): Gesture {
  if (e.altKey) {
    const list = copies(withArrows(carried(selection)), 0, 0);
    commit(adding(list));
    select(list.map((i) => i.id));
  }
  const them = carried(selection).filter((i) => i.kind !== "arrow" || i.start || i.end);
  const fine = them.some((i) => i.exact) ? (v: number) => Math.round(v * 10) / 10 : round;
  const from = them.map((i) => ({ i: i.id, x: i.x, y: i.y, start: i.start, end: i.end, arrow: i.kind === "arrow" }));
  const skip = new Set(them.map((i) => i.id));
  const box = around([...selection].map((s) => items.get(s)).filter((i): i is Item => !!i && i.kind !== "arrow"));
  hold(them.map((i) => i.id));
  const gesture = newId("m"), push = stream(gesture);
  // Into another box, or out of the one they are in: where the pointer lets go.
  const own = new Set([...skip, ...within(skip).map((i) => i.id)]), home = them[0]?.inside ?? null;
  const goal = (x: number, y: number): string | null => {
    if (!isDeep() || them.some((i) => pieceOf(i.id))) return home;
    const order = inOrder();
    for (let k = order.length - 1; k >= 0; k--) {
      const i = order[k]!;
      if (own.has(i.id) || i.kind === "arrow" || i.kind === "pen" || i.kind === "section" || i.kind === "drawing" || pieceOf(i.id) || opened.has(i.id) || !has(i, x, y)) continue;
      if (inner.has(i.id)) return i.id;
      break;
    }
    return boxAt(x, y, own, walls ?? undefined);
  };
  /** Where boxes stand open nothing makes room while something is in the air: it would run away from the hand. */
  const walls = opened.size ? new Map([...opened].filter((id) => !own.has(id)).map((id) => [id, { ...items.get(id)! }])) : null, air = walls && [...own].map((id) => items.get(id)).filter((i): i is Item => !!i).map((i) => ({ ...i }));
  const lift = (dx: number, dy: number) => {
    const p = (q: Point | null): Point | null => q && [q[0] + dx, q[1] + dy];
    for (const i of air!) if (items.has(i.id)) items.set(i.id, { ...i, x: i.x + dx, y: i.y + dy, ...(i.kind === "arrow" ? { start: p(i.start), end: p(i.end) } : {}) });
    touched();
    tell("paint", "items");
  };
  const ops = (dx: number, dy: number): Op[] =>
    from.map((f) => {
      if (!f.arrow) return { set: f.i, to: { x: fine(f.x + dx), y: fine(f.y + dy) } };
      const to: Partial<Item> = {};
      if (f.start) to.start = [round(f.start[0] + dx), round(f.start[1] + dy)];
      if (f.end) to.end = [round(f.end[0] + dx), round(f.end[1] + dy)];
      return { set: f.i, to };
    });
  const shift = (x: number, y: number, e: PointerEvent): Point => {
    let [dx, dy] = [x - x0, y - y0];
    if (e.shiftKey) Math.abs(dx) > Math.abs(dy) ? (dy = 0) : (dx = 0);
    // By whole points, so that a place stays easy to read.
    if (fine !== round) [dx, dy] = [round(dx), round(dy)];
    if (!box) return [dx, dy];
    const [sx, sy] = snap({ ...box, x: box.x + dx, y: box.y + dy }, skip, { x: [0, 0.5, 1], y: [0, 0.5, 1] }, e.metaKey || e.ctrlKey);
    return [dx + sx, dy + sy];
  };
  const done = () => {
    overlay.guides = [];
    overlay.target = null;
    overlay.sinks = false;
    hold([]);
    tell("paint", "select");
  };
  return {
    move(x, y, e) {
      if (walls) lift(...shift(x, y, e));
      else push(ops(...shift(x, y, e)));
      const to = goal(x, y);
      overlay.target = to !== home && to !== here.inside ? to : null;
      // What is about to go into a box lets one see that box.
      overlay.sinks = !!overlay.target;
    },
    end(x, y, e) {
      const to = goal(x, y), by = shift(x, y, e), was = new Map([...items].map(([id, i]) => [id, { ...i }]));
      const them = from.map((f) => was.get(f.i)).filter((i): i is Item => !!i);
      if (walls) refold();
      if (to === home || !walls) push(ops(...by), to === home);
      if (to !== home) moveInto(them, to, gesture);
      if (walls) slideAll(was, () => null, 300);
      done();
    },
    cancel() {
      if (walls) refold();
      else push(ops(0, 0), true);
      done();
    },
  };
}

/** Puts things into a box, or on the level around one. Where that can be seen they stay where they are on the screen. */
export function moveInto(list: Item[], to: string | null, gesture = newId("i"), tellIt = true): void {
  const r = around(list.filter((i) => i.kind !== "arrow")) ?? around(list.flatMap((i) => [i.start, i.end]).filter((p) => p !== null).map(([x, y]) => ({ x, y, w: 0, h: 0 })));
  if (!r || list.some((i) => i.id === to)) return;
  const ids = new Set(list.map((i) => i.id)), name = to ? nameOf(all.get(to)!) || "the box" : app.title;
  let [dx, dy] = [0, 0];
  if (to === here.inside || opened.has(to ?? "")) {
    const [a, b] = shiftAt(to, r.x + r.w / 2, r.y + r.h / 2, ids);
    [dx, dy] = [-a, -b];
  } else {
    // Out of sight: under what is there, or beside the box it comes out of.
    const l = levelItems(to), from = list[0]!.inside ? l.items.get(list[0]!.inside) : undefined, solid = [...l.items.values()].filter((i) => i.kind !== "arrow" && i.kind !== "legend" && !ids.has(i.id));
    const b = around(solid), at = { x: from ? from.x + from.w + 48 : b ? b.x : 0, y: from ? from.y : b ? b.y + b.h + 48 : 0, w: r.w, h: r.h };
    while (solid.some((i) => touches(i, { x: at.x - 20, y: at.y - 20, w: at.w + 40, h: at.h + 40 }))) at.y += 24;
    [dx, dy] = [onGrid(at.x) - r.x, onGrid(at.y) - r.y];
  }
  const p = (q: Point | null) => q && [round(q[0] + dx), round(q[1] + dy)] as Point;
  commit(list.map((i) => ({ set: i.id, to: { inside: to, ...(i.kind === "arrow" ? { start: p(i.start), end: p(i.end) } : { x: round(i.x + dx), y: round(i.y + dy) }) } })), gesture);
  if (tellIt && !list.some((i) => items.has(i.id))) hooks.note(to ? `Put into ${name}.` : `Now on ${name || "the page"}.`, 4000, ["Show", () => showThem([list[0]!.id])]);
}
/** A new box around what is chosen: outside only its name shows. */
export function boxUp(): void {
  const list = carried(selection), r = around(list.filter((i) => i.kind !== "arrow"));
  if (!r) return;
  const gesture = newId("i"), box = { ...blank(newId("b"), "box"), w: 216, h: 96, color: list.find((i) => i.kind === "box")?.color ?? "ink" } as Item;
  [box.x, box.y] = [onGrid(r.x + r.w / 2 - 108), onGrid(r.y + r.h / 2 - 48)];
  const home = list[0]!.inside;
  commit([...adding([{ ...box, ...(home && !opened.size ? { inside: home } : {}) }]), ...list.map((i) => ({ set: i.id, to: { inside: box.id } }))], gesture);
  select([box.id]);
  startEditing(box.id, { gesture });
}
/** Out of the box they are in, and beside it. */
export function takeOutOf(): void {
  const list = carried(selection), box = all.get(list[0]?.inside ?? "");
  if (box) moveInto(list.filter((i) => i.inside === box.id), box.inside);
}

function resizeThem(which: number, x0: number, y0: number): Gesture {
  const them = [...selection].map((i) => items.get(i)).filter((i): i is Item => !!i && i.kind !== "arrow").map((i) => ({ ...i }));
  const box = around(them)!;
  const skip = new Set(them.map((i) => i.id));
  const [u, v] = HANDLES[which]!;
  const one = them.length === 1 ? them[0]! : null;
  // The corner sits a little outside the item, and nobody grabs it exactly.
  const [gx, gy] = [box.x + box.w * u - x0, box.y + box.h * v - y0];
  hold(them.map((i) => i.id));
  const push = stream(newId("r"));
  const ops = (px: number, py: number, e: PointerEvent): Op[] => {
    const [x, y] = [px + gx, py + gy];
    const corner = { x, y, w: 0, h: 0 };
    const [sx, sy] = snap(corner, skip, { x: [0], y: [0] }, e.metaKey || e.ctrlKey);
    const fixed: Point = [u ? box.x : right(box), v ? box.y : bottom(box)];
    if (one?.exact) {
      // Without a least size, and letters grow with their room.
      let [w, h] = [Math.max(1, u ? x + sx - fixed[0] : fixed[0] - x - sx), Math.max(1, v ? y + sy - fixed[1] : fixed[1] - y - sy)];
      if (e.shiftKey || one.kind === "image" || isLiteral(one)) {
        const k = Math.max(w / Math.max(1, box.w), h / Math.max(1, box.h));
        [w, h] = [box.w * k, box.h * k];
      }
      if (one.kind === "pen") [w, h] = [box.w < 1 ? box.w : w, box.h < 1 ? box.h : h];
      const own = letters(one), size = own && isLiteral(one) ? { letters: `${Math.max(1, Math.round(own[0] * (h / Math.max(1, box.h)) * 10) / 10)} ${own[1]}` } : null;
      const room = size ? (fitted({ ...one, ...size }, false) as { w: number; h: number }) : { w: round(w), h: round(h) };
      return [{ set: one.id, to: { ...size, x: u ? fixed[0] : fixed[0] - room.w, y: v ? fixed[1] : fixed[1] - room.h, w: room.w, h: room.h } }];
    }
    let w = Math.max(one ? 24 : 60, u ? x + sx - fixed[0] : fixed[0] - x - sx);
    let h = Math.max(one ? 20 : 40, v ? y + sy - fixed[1] : fixed[1] - y - sy);
    if (e.shiftKey || !one || one.kind === "image") {
      const k = Math.max(w / box.w, h / box.h);
      [w, h] = [box.w * k, box.h * k];
    }
    if (one) {
      const next = { ...one, w: round(w), h: round(h) };
      if (one.kind === "section") [next.w, next.h] = [Math.max(120, next.w), Math.max(80, next.h)];
      if (one.kind === "text") [next.w, next.h] = [Math.max(30, next.w), heightFor(next)];
      if (isChart(one)) [next.w, next.h] = [Math.max(next.w, LEAST), heightFor({ ...next, w: Math.max(next.w, LEAST) })];
      if (isGrid(one)) {
        next.w = Math.max(next.w, one.cols.length * 44);
        next.h = heightFor(next);
      }
      if (one.kind === "box" || one.kind === "note") {
        next.w = Math.max(next.w, 48);
        next.h = Math.max(next.h, heightFor(next));
      }
      return [{ set: one.id, to: { x: round(u ? fixed[0] : fixed[0] - next.w), y: round(v || one.kind === "text" ? box.y : fixed[1] - next.h), w: next.w, h: next.h } }];
    }
    const k = w / box.w, [ox, oy] = [u ? box.x : right(box) - w, v ? box.y : bottom(box) - h];
    return them.map((i) => {
      const next = { ...i, w: round(i.w * k), h: round(i.h * k) };
      if (i.kind !== "pen" && i.kind !== "section") next.h = i.kind === "text" || isGrid(i) ? heightFor(next) : Math.max(next.h, heightFor(next));
      return { set: i.id, to: { x: round(ox + (i.x - box.x) * k), y: round(oy + (i.y - box.y) * k), w: next.w, h: next.h } };
    });
  };
  const done = () => {
    overlay.guides = [];
    hold([]);
    tell("paint", "select");
  };
  return {
    move: (x, y, e) => push(ops(x, y, e)),
    end(x, y, e) {
      push(ops(x, y, e), true);
      done();
    },
    cancel() {
      push(them.map((i) => ({ set: i.id, to: { x: i.x, y: i.y, w: i.w, h: i.h } })), true);
      done();
    },
  };
}

const SIDES = ["right of", "below", "left of", "above"];

/** Pulls the border after a column of a table. */
function border(i: Item, column: number, x0: number): Gesture {
  const old = structuredClone(i), push = stream(newId("c"));
  hold([i.id]);
  const end = (x: number) => {
    push([pullBorder(old, column, x - x0)], true);
    hold([]);
  };
  return { move: (x) => push([pullBorder(old, column, x - x0)]), end: (x) => end(x), cancel: () => end(x0) };
}

/** Pulls an arrow from an item, from an empty spot, or by one of its ends. */
function connect(x0: number, y0: number, from: Item | null, old: { arrow: Item; which: 0 | 1 } | null, dot: Point | null): Gesture {
  const draft = old ? structuredClone(old.arrow) : { ...blank(newId("a"), "arrow"), ...tool.arrow };
  // The second of two clicks: the arrow has started already.
  const second = !old && !dot && tool.from !== null;
  if (second) from = items.get(tool.from!) ?? null;
  const fromRow = second ? tool.fromRow : dot ? "" : rowAt(from, x0, y0);
  if (!old) {
    draft.color = tool.color.arrow ?? "ink";
    if (from) [draft.from, draft.from_row] = [from.id, fromRow];
    else draft.start = [round(x0), round(y0)];
    draft.end = [round(x0), round(y0)];
  }
  const which = old?.which ?? 1;
  const other = () => (which ? draft.from : draft.to);
  let far = second;
  if (old) hold([old.arrow.id]);
  const aim = (x: number, y: number) => {
    const t = under(x, y, other());
    const row = rowAt(t, x, y);
    [overlay.target, overlay.row] = [t?.id ?? null, row];
    const [id, p]: [string | null, Point | null] = t ? [t.id, null] : [null, [round(x), round(y)]];
    if (which) [draft.to, draft.end, draft.to_row] = [id, p, row];
    else [draft.from, draft.start, draft.from_row] = [id, p, row];
  };
  const clear = () => {
    overlay.draft = overlay.target = null;
    overlay.row = "";
    if (old) hold([]);
    tell("paint", "items");
  };
  return {
    move(x, y) {
      far ||= Math.hypot(x - x0, y - y0) * view.zoom > 6;
      if (!far) return;
      aim(x, y);
      overlay.draft = draft;
      tell("paint");
    },
    end(x, y) {
      if (!far) {
        clear();
        // A click does it too: on a dot for the next item, on an item to go on to another one.
        if (dot && from && isGrid(from)) (dot[0] ? addColumn : addRow)(from);
        else if (dot) void branch(false, SIDES[DOTS.findIndex((d) => d.dir === dot)]);
        else if (from && !old) {
          [tool.from, tool.fromRow] = [from.id, fromRow];
          tool.changed();
        }
        return;
      }
      aim(x, y);
      overlay.draft = overlay.target = null;
      if (old) {
        commit([{ set: draft.id, to: { from: draft.from, to: draft.to, start: draft.start, end: draft.end, from_row: draft.from_row, to_row: draft.to_row } }]);
      } else if ((dot || second) && from && !draft.to) {
        // Let go over nothing: the next box, already joined.
        const next = { ...blank(newId("b"), "box"), shape: from.kind === "box" ? from.shape : "rounded", style: from.kind === "box" ? from.style : "outline", color: from.kind === "box" ? from.color : "ink" } as Item;
        [next.w, next.h] = from.kind === "box" ? [from.w, Math.min(from.h, 120)] : [144, next.h];
        [next.x, next.y] = [onGrid(x - next.w / 2), onGrid(y - next.h / 2)];
        const gesture = newId("n");
        commit([...adding([next]), ...adding([{ ...draft, to: next.id, end: null }])], gesture);
        clear();
        pick("select");
        startEditing(next.id, { gesture });
        return;
      } else {
        commit(adding([draft]));
        pick("select");
      }
      select([draft.id]);
      clear();
    },
    cancel: clear,
  };
}

type Placed = "box" | "note" | "section" | "text";
function fresh(kind: Placed): Item {
  const i = blank(newId(kind[0]), kind);
  i.shape = tool.shape;
  i.color = tool.color[kind] ?? i.color;
  i.font = tool.font[kind] ?? "plain";
  if (kind === "text") i.size = tool.size;
  return i;
}
function putDown(i: Item): void {
  overlay.draft = null;
  overlay.guides = [];
  // The item and its first words are one step.
  const gesture = newId("n");
  commit(adding([i]), gesture);
  arrive([i.id]);
  pick("select");
  startEditing(i.id, { gesture });
}
/** Carries a new item from a button to the board. `x` and `y` are on the screen. */
export function carry(kind: Placed | "arrow"): { move(x: number, y: number): void; end(there: boolean): void } {
  if (app.editing) stopEditing();
  select([]);
  const i = kind === "arrow" ? ({ ...blank(newId("a"), kind), ...tool.arrow, color: tool.color.arrow ?? "ink" } as Item) : fresh(kind);
  if (kind !== "arrow") [i.w, i.h] = usual(kind);
  return {
    move(sx, sy) {
      const [x, y] = toWorld(sx, sy);
      if (kind === "arrow") Object.assign(i, { start: [round(x - 80), round(y)], end: [round(x + 80), round(y)] });
      else {
        const r = { x: x - i.w / 2, y: y - i.h / 2, w: i.w, h: i.h };
        const [dx, dy] = snap(r, new Set(), { x: [0, 0.5, 1], y: [0, 0.5, 1] }, false);
        Object.assign(i, { x: round(r.x + dx), y: round(r.y + dy) });
      }
      overlay.draft = i;
      tell("paint");
    },
    end(there) {
      if (there && kind !== "arrow") return putDown(i);
      overlay.draft = null;
      overlay.guides = [];
      if (there) {
        commit(adding([i]));
        pick("select");
        select([i.id]);
      }
      tell("paint");
    },
  };
}
/** Joins the chosen items one after the other in reading order. With one, the next click says where the arrow goes. */
export function join(): void {
  const list = [...selection].map((id) => items.get(id)).filter((i): i is Item => !!i && i.kind !== "arrow" && i.kind !== "pen");
  if (!list.length) return;
  if (list.length === 1) {
    pick("arrow");
    tool.from = list[0]!.id;
    return tool.changed();
  }
  // Row by row, each from left to right. Whatever stands about as high as the first of a row belongs to it.
  const mid = (i: Item) => i.y + i.h / 2, rows: Item[][] = [];
  for (const i of [...list].sort((a, b) => mid(a) - mid(b))) {
    const row = rows.at(-1);
    row && mid(i) - mid(row[0]!) < row[0]!.h * 0.7 ? row.push(i) : rows.push([i]);
  }
  list.splice(0, list.length, ...rows.flatMap((row) => row.sort((a, b) => a.x - b.x)));
  const there = new Set([...items.values()].filter((i) => i.kind === "arrow").map((a) => `${a.from} ${a.to}`));
  const made = list.slice(1).flatMap((to, k) => (there.has(`${list[k]!.id} ${to.id}`) ? [] : [{ ...blank(newId("a"), "arrow"), ...tool.arrow, color: tool.color.arrow ?? "ink", from: list[k]!.id, to: to.id } as Item]));
  commit(adding(made));
  arrive(made.map((a) => a.id));
}

function place(kind: Placed, x0: number, y0: number): Gesture {
  const i = fresh(kind);
  let far = false;
  const drag = kind === "box" || kind === "section" || kind === "note";
  return {
    move(x, y, e) {
      far ||= Math.hypot(x - x0, y - y0) * view.zoom > 6;
      if (!far || !drag) return;
      let [w, h] = [Math.abs(x - x0), Math.abs(y - y0)];
      if (e.shiftKey) w = h = Math.max(w, h);
      const near = e.metaKey || e.ctrlKey ? round : onGrid;
      Object.assign(i, { x: near(x < x0 ? x0 - w : x0), y: near(y < y0 ? y0 - h : y0), w: Math.max(12, near(w)), h: Math.max(12, near(h)) });
      overlay.draft = i;
      tell("paint");
    },
    end() {
      const [w, h] = usual(kind);
      if (!far || !drag) {
        const mid = kind === "text" ? [0, h / 2] : kind === "section" ? [0, 0] : [w / 2, h / 2];
        Object.assign(i, { x: onGrid(x0 - mid[0]!), y: kind === "text" ? round(y0 - mid[1]!) : onGrid(y0 - mid[1]!), w, h });
      } else if (kind !== "section") {
        i.w = Math.max(i.w, 60);
        i.h = Math.max(i.h, heightFor(i));
      } else [i.w, i.h] = [Math.max(i.w, 160), Math.max(i.h, 100)];
      putDown(i);
    },
    cancel: () => (overlay.draft = null),
  };
}

function write(x0: number, y0: number): Gesture {
  const raw: Point[] = [[x0, y0]];
  const i = { ...blank(newId("p"), "pen"), color: tool.color.pen ?? "ink", size: tool.pen } as Item;
  const settle = (list: Point[]) => {
    const r = around(list.map(([x, y]) => ({ x, y, w: 0, h: 0 })))!;
    const n = (v: number) => round(v * 10) / 10;
    Object.assign(i, { x: n(r.x), y: n(r.y), w: Math.max(1, n(r.w)), h: Math.max(1, n(r.h)), points: list.flatMap(([x, y]) => [n(x - r.x), n(y - r.y)]) });
  };
  return {
    move(_x, _y, e) {
      const all = e.getCoalescedEvents?.() ?? [];
      for (const c of all.length ? all : [e]) {
        const p = toWorld(c.clientX, c.clientY), l = raw[raw.length - 1]!;
        if (Math.hypot(p[0] - l[0], p[1] - l[1]) * view.zoom > 1.5) raw.push(p);
      }
      settle(raw);
      overlay.draft = i;
      tell("paint");
    },
    end() {
      overlay.draft = null;
      if (raw.length === 1) raw.push([x0 + 0.5, y0 + 0.5]);
      settle(thin(raw, 0.7 / view.zoom));
      commit(adding([i]));
    },
    cancel: () => (overlay.draft = null),
  };
}
/** Takes away every pen line it touches, and nothing else. One undo brings all of them back. */
function wipe(x0: number, y0: number, touch: boolean): Gesture {
  const gesture = newId("e"), gone = new Set<string>();
  let [lx, ly] = [x0, y0];
  const at = (x: number, y: number) => {
    // A quick hand leaves gaps between the points, so the way between them counts too.
    const steps = Math.max(1, Math.ceil((Math.hypot(x - lx, y - ly) * view.zoom) / 6)), list: string[] = [];
    for (let k = 1; k <= steps; k++) {
      const [px, py] = [lx + ((x - lx) * k) / steps, ly + ((y - ly) * k) / steps];
      for (const i of inOrder()) if (i.kind === "pen" && !i.path && !gone.has(i.id) && onStroke(i, px, py, touch)) gone.add(i.id), list.push(i.id);
    }
    [lx, ly] = [x, y];
    if (list.length) commit(list.map((id) => ({ remove: id })), gesture);
  };
  at(x0, y0);
  return {
    move(_x, _y, e) {
      const all = e.getCoalescedEvents?.() ?? [];
      for (const c of all.length ? all : [e]) at(...toWorld(c.clientX, c.clientY));
    },
    end() {},
  };
}
/** Leaves out points that lie on the line anyway (Ramer, Douglas and Peucker). */
function thin(p: Point[], far: number): Point[] {
  if (p.length < 3) return p;
  let [at, most] = [0, 0];
  for (let k = 1; k < p.length - 1; k++) {
    const d = toLine(p[k]!, p[0]!, p[p.length - 1]!);
    if (d > most) [at, most] = [k, d];
  }
  if (most <= far) return [p[0]!, p[p.length - 1]!];
  return [...thin(p.slice(0, at + 1), far).slice(0, -1), ...thin(p.slice(at), far)];
}

/** Press on the end of a mark: a drag pulls it to another number, two clicks open the numbers, and one is as anywhere on the chart. */
function pulled(i: Item, spot: Spot, x0: number, y0: number, e: PointerEvent, twice: boolean): Gesture {
  let g: ReturnType<typeof pull> | null = null;
  return {
    move(x, y, e) {
      if (!g && Math.hypot(x - x0, y - y0) * view.zoom > (e.pointerType === "mouse" ? 2 : 7)) {
        clearTimeout(press);
        g = pull(i, spot, x0, y0, stream(newId("m")));
      }
      g?.move(x, y, e);
    },
    end(x, y, e) {
      if (g) return g.end(x, y, e), rest(null, null);
      if (twice) startEditing(i.id);
      else if (e.pointerType !== "mouse") rest(items.get(i.id)!, spot);
    },
    cancel: () => g?.cancel(),
  };
}
/** Press on an item: a click chooses it, a drag moves it. */
function press1(id: string, x0: number, y0: number, e: PointerEvent, twice: boolean, piece?: string): Gesture {
  const was = selection.has(id), add = e.shiftKey || e.metaKey || e.ctrlKey;
  if (add) was ? select([...selection].filter((i) => i !== id)) : select([...selection, id]);
  else if (!was) select([id]);
  let moving: Gesture | null = null;
  return {
    move(x, y, e) {
      if (!moving && Math.hypot(x - x0, y - y0) * view.zoom > (e.pointerType === "mouse" ? 3 : 8) && selection.has(id)) {
        clearTimeout(press);
        moving = moveThem(x0, y0, e);
      }
      moving?.move(x, y, e);
    },
    end(x, y, e) {
      if (moving) moving.end(x, y, e);
      // A drawing: the first click takes all of it and the second the piece, and two quick ones write in it.
      else if (piece && twice) select([piece]), startEditing(piece);
      else if (piece && was && !add) select([piece]);
      else if (twice) inner.has(id) && !opened.has(id) ? goInside(items.get(id)!) : items.get(id)?.kind === "box" && items.get(id)!.src ? void openFile(items.get(id)!) : startEditing(id);
      else if (!add && act(id, x, y, was)) return;
      // A finger has nothing to rest with, so a tap on a mark says its number.
      else if (e.pointerType !== "mouse" && !add && isChart(items.get(id)!)) rest(items.get(id)!, markAt(items.get(id)!, x - items.get(id)!.x, y - items.get(id)!.y, 12 / view.zoom));
      // Where boxes stand open, a click opens one more.
      else if (!add && opened.size && inner.has(id) && !opened.has(id)) last.t = 0, toggle(id);
      else if (was && !add && selection.size > 1) select([id]);
    },
    cancel: () => moving?.cancel?.(),
  };
}

/** What a click on the words does: a checkbox gets its tick, a link of a chosen item opens. */
function act(id: string, x: number, y: number, was: boolean): boolean {
  const i = items.get(id), u = i && wordsUnder(i, x, y);
  if (u?.lead) return tick(i!, u.row.line), true;
  if (u?.run?.mark.link && was) return follow(u.run.mark.link), true;
  return false;
}

let last = { t: 0, x: 0, y: 0 };

canvas.addEventListener("pointerdown", (e) => {
  stopTrip();
  closeMenus();
  if (app.editing) stopEditing();
  canvas.focus({ preventScroll: true });
  canvas.setPointerCapture(e.pointerId);
  fingers.set(e.pointerId, [e.clientX, e.clientY]);
  const [x, y] = toWorld(e.clientX, e.clientY), touch = e.pointerType === "touch";
  if (fingers.size === 2) {
    clearTimeout(press);
    doing?.cancel?.();
    doing = null;
    overlay.guides = [];
    const [a, b] = [...fingers.values()] as [Point, Point];
    pinch = { far: Math.hypot(a[0] - b[0], a[1] - b[1]), zoom: view.zoom, at: toWorld((a[0] + b[0]) / 2, (a[1] + b[1]) / 2) };
    return;
  }
  if (fingers.size > 2) return;
  if (space || e.button === 1 || e.button === 2 || tool.now === "hand") {
    doing = pan(e.clientX, e.clientY);
    return;
  }
  const t = tool.now;
  quick.last = "";
  if (t === "point") doing = pointAt(x, y, touch);
  else if (t === "pen") doing = write(x, y);
  else if (t === "eraser") doing = wipe(x, y, touch);
  else if (t === "arrow") doing = connect(x, y, under(x, y, null), null, null);
  else if (t === "box" || t === "note" || t === "section" || t === "text") doing = place(t, x, y);
  else {
    const h = hit(x, y, touch), one = dotted();
    if (h?.at === "end" && stands.has(h.id)) return;
    // Two quick presses on the same spot: write.
    const twice = e.timeStamp - last.t < 380 && Math.hypot(e.clientX - last.x, e.clientY - last.y) < (touch ? 24 : 6);
    last = { t: twice ? 0 : e.timeStamp, x: e.clientX, y: e.clientY };
    if (twice) e.preventDefault();
    // A click in a table is about one cell of it.
    const table = h?.at === "item" ? items.get(h.id) : undefined;
    if (table && isChart(table)) enter(table.id, onName(table, y) ? -1 : 0, 0);
    else if (table?.kind === "table") enter(table.id, ...cellAt(table, x, y));
    rest(null, null);
    if (h?.at === "border") doing = border(one!, h.which, x);
    else if (h?.at === "corner") doing = resizeThem(h.which, x, y);
    else if (h?.at === "pull") doing = pulled(items.get(h.id)!, h.spot, x, y, e, twice);
    else if (h?.at === "dot" && one) doing = connect(x, y, one, null, DOTS[h.which]!.dir);
    else if (h?.at === "end") doing = connect(x, y, null, { arrow: items.get(h.id)!, which: h.which }, null);
    else if (h?.at === "offer") doing = { move: () => {}, end: () => (last.t = 0, decide([items.get(h.id)!], h.keep)) };
    else if (h?.at === "door") doing = { move: () => {}, end: () => (last.t = 0, opened.size ? toggle(h.id) : goInside(items.get(h.id)!)) };
    else if (h?.at === "item") doing = press1(h.id, x, y, e, twice, h.piece);
    else {
      const start = () => marquee(x, y, e.shiftKey);
      const frame = touch ? pan(e.clientX, e.clientY) : start();
      let far = false;
      doing = {
        move(x1, y1, e1) {
          far ||= Math.hypot(e1.clientX - e.clientX, e1.clientY - e.clientY) > (touch ? 8 : 3);
          if (far) {
            clearTimeout(press);
            frame.move(x1, y1, e1);
          }
        },
        end(x1, y1, e1) {
          frame.end(x1, y1, e1);
          if (far) return;
          if (twice) place("text", x, y).end(x, y, e1);
          else select(h?.at === "inside" ? [h.id] : []);
        },
        cancel: () => frame.cancel?.(),
      };
    }
    if (touch) {
      // Hold a finger still: on an item it joins the choice, on the board it draws a frame.
      press = window.setTimeout(() => {
        navigator.vibrate?.(12);
        doing?.cancel?.();
        if (h?.at === "item") {
          doing = null;
          select(selection.has(h.id) && selection.size > 1 ? [...selection].filter((i) => i !== h.id) : [...selection, h.id]);
        } else doing = marquee(x, y, true);
      }, 480);
    }
  }
});

canvas.addEventListener("pointermove", (e) => {
  if (fingers.has(e.pointerId)) fingers.set(e.pointerId, [e.clientX, e.clientY]);
  if (pinch && fingers.size >= 2) {
    const [a, b] = [...fingers.values()] as [Point, Point];
    const zoom = Math.max(0.05, Math.min(hooks.leads(innerWidth / 2, innerHeight / 2) ? 60 : 6, (pinch.zoom * Math.hypot(a[0] - b[0], a[1] - b[1])) / Math.max(pinch.far, 1)));
    byHand({ x: pinch.at[0] - (a[0] + b[0]) / 2 / zoom, y: pinch.at[1] - (a[1] + b[1]) / 2 / zoom, zoom });
    return;
  }
  const [x, y] = toWorld(e.clientX, e.clientY);
  if (doing) doing.move(x, y, e);
  else {
    if (tool.now === "arrow") {
      const t = under(x, y, tool.from)?.id ?? null;
      if (tool.from && items.has(tool.from)) overlay.draft = { ...blank("draft", "arrow"), ...tool.arrow, color: tool.color.arrow ?? "ink", from: tool.from, from_row: tool.fromRow, to: t, to_row: t ? rowAt(items.get(t)!, x, y) : "", end: t ? null : [round(x), round(y)] };
      const row = t ? rowAt(items.get(t)!, x, y) : "";
      if (t !== overlay.target || row !== overlay.row || tool.from) {
        [overlay.target, overlay.row] = [t, row];
        tell("paint");
      }
    }
    cursor(x, y);
  }
});

function lift(e: PointerEvent): void {
  fingers.delete(e.pointerId);
  clearTimeout(press);
  if (pinch) {
    // The finger that stays does not start anything new.
    if (fingers.size === 0) pinch = null, tell("view");
    return;
  }
  const g = doing;
  doing = null;
  if (e.type === "pointercancel") g?.cancel?.();
  else g?.end(...toWorld(e.clientX, e.clientY), e);
  tell("paint");
}
canvas.addEventListener("pointerup", lift);
canvas.addEventListener("pointercancel", lift);
canvas.addEventListener("contextmenu", (e) => e.preventDefault());
export const isBusy = () => doing !== null || pinch !== null;
canvas.addEventListener("pointerleave", () => doing || rest(null, null));
hooks.busy = () => isBusy() || app.editing !== null;
hooks.held = () => doing !== null || app.editing !== null;
// Two fingers may go on into a box and out of it again.
hooks.rebased = (by) => {
  if (!pinch) return;
  const v = by({ x: pinch.at[0], y: pinch.at[1], zoom: pinch.zoom });
  [pinch.at, pinch.zoom] = [[v.x, v.y], v.zoom];
};

function cursor(x?: number, y?: number): void {
  let c = "default", dot = -1, offer = "", under: Item | null = null;
  if (space || tool.now === "hand") c = "grab";
  else if (tool.now === "text") c = "text";
  else if (tool.now !== "select") c = "crosshair";
  else if (x !== undefined && y !== undefined) {
    const h = hit(x, y, false);
    if (h?.at === "border") c = "col-resize";
    else if (h?.at === "corner") c = h.which % 2 ? "nesw-resize" : "nwse-resize";
    else if (h?.at === "dot") [c, dot] = ["pointer", h.which];
    else if (h?.at === "offer") [c, offer] = ["pointer", `${h.id} ${h.keep}`];
    else if (h?.at === "door") c = "pointer";
    else if (h?.at === "pull") [c, under] = [chartOf(items.get(h.id)!).kind === "bars" ? "ew-resize" : "ns-resize", items.get(h.id)!];
    else if (h?.at === "end") c = "crosshair";
    else if (h?.at === "item") {
      const i = items.get(h.id)!, u = wordsUnder(i, x, y);
      c = u?.lead || (u?.run?.mark.link && selection.has(i.id)) ? "pointer" : "move";
      if (isChart(i)) under = i;
    }
  }
  canvas.style.cursor = c;
  rest(under, under && x !== undefined && y !== undefined ? markAt(under, x - under.x, y - under.y, 8 / view.zoom) : null);
  if (offer !== overlay.offer) overlay.offer = offer, tell("paint");
  const over = x === undefined || y === undefined || tool.now !== "select" ? "" : withNumbers(x, y);
  if (over !== overlay.over) overlay.over = over, tell("paint");
  if (dot !== overlay.dot) {
    overlay.dot = dot;
    tell("paint");
  }
}

let wheel = { t: 0, zooms: false };
canvas.addEventListener("wheel", (e) => {
  e.preventDefault();
  stopTrip();
  if (e.timeStamp - wheel.t > 180) {
    // A mouse wheel turns in fixed notches and zooms. Two fingers on a trackpad move the board.
    const notch = (e as WheelEvent & { wheelDeltaY?: number }).wheelDeltaY ?? 0;
    const mouse = e.deltaMode === 1 || (e.deltaX === 0 && notch !== 0 && notch % 120 === 0 && Math.abs(notch + 3 * e.deltaY) > 1);
    wheel.zooms = e.ctrlKey || e.metaKey || (mouse && !e.shiftKey);
  }
  wheel.t = e.timeStamp;
  if (wheel.zooms || e.ctrlKey || e.metaKey) {
    const step = Math.max(-60, Math.min(60, e.deltaMode === 1 ? e.deltaY * 16 : e.deltaY));
    zoomBy(e.clientX, e.clientY, view.zoom * Math.exp(-step * (e.ctrlKey ? 0.011 : 0.006)));
  } else {
    const [dx, dy] = e.shiftKey && !e.deltaX ? [e.deltaY, 0] : [e.deltaX, e.deltaY];
    byHand({ ...view, x: view.x + dx / view.zoom, y: view.y + dy / view.zoom });
  }
}, { passive: false });
// Safari's own pinch events would zoom the whole page.
for (const n of ["gesturestart", "gesturechange"]) document.addEventListener(n, (e) => e.preventDefault());

// Actions, also used by the buttons

let closeMenus = () => {};
export const onPress = (act: () => void) => (closeMenus = act);

export const undo = () => send({ t: "undo" });
export const redo = () => send({ t: "redo" });
export function removeChosen(): void {
  const list = [...selection].filter((id) => !stands.has(id)), lost = list.reduce((n, id) => n + (opened.has(id) ? 0 : inner.get(id)?.all ?? 0), 0);
  if (list.length < selection.size) hooks.note("This arrow stands for one further inside. Open the box to change it.");
  commit(list.map((id) => ({ remove: id })));
  if (lost) hooks.note(`Deleted, with the ${lost === 1 ? "one thing" : `${lost} things`} inside.`, 6000, ["Undo", undo]);
  select([]);
}
export function duplicate(): void {
  const list = copies(withArrows(carried(selection)), 28, 28);
  if (!list.length) return;
  commit(adding(list));
  select(list.map((i) => i.id));
}
export function restack(front: boolean): void {
  const home = drawingNow(), all = [...items.values()].filter((i) => pieceOf(i.id) === home), chosen = [...selection].map((i) => items.get(i)!).sort((a, b) => a.z - b.z);
  const edge = front ? Math.max(...all.map((i) => i.z)) + 1 : Math.min(...all.map((i) => i.z)) - chosen.length;
  commit(chosen.map((i, k) => ({ set: i.id, to: { z: edge + k } })));
}
export type Edge = "left" | "centre" | "right" | "top" | "middle" | "bottom" | "across" | "down";
/** What can be lined up: whole things. Arrows follow, and what is in a section or a box goes with it. */
export const lineable = (): Item[] => {
  const list = [...selection].map((id) => items.get(id)).filter((i): i is Item => !!i && i.kind !== "arrow");
  const taken = new Set(list.flatMap((i) => carried([i.id]).filter((o) => o.id !== i.id).map((o) => o.id)));
  return list.filter((i) => !taken.has(i.id));
};
/** Lines the chosen things up at an edge or their middle, or gives them equal gaps. */
export function lineUp(how: Edge): void {
  const list = lineable(), all = around(list);
  if (!all || list.length < 2) return;
  const to = new Map<string, Point>();
  if (how === "across" || how === "down") {
    const [at, size] = how === "across" ? (["x", "w"] as const) : (["y", "h"] as const);
    const row = [...list].sort((a, b) => a[at] + a[size] / 2 - (b[at] + b[size] / 2)), gap = (all[size] - row.reduce((n, i) => n + i[size], 0)) / (row.length - 1);
    let next = all[at];
    for (const i of row) {
      to.set(i.id, how === "across" ? [next - i.x, 0] : [0, next - i.y]);
      next += i[size] + gap;
    }
  } else for (const i of list) to.set(i.id, {
    left: [all.x - i.x, 0], centre: [all.x + (all.w - i.w) / 2 - i.x, 0], right: [right(all) - right(i), 0],
    top: [0, all.y - i.y], middle: [0, all.y + (all.h - i.h) / 2 - i.y], bottom: [0, bottom(all) - bottom(i)],
  }[how] as Point);
  commit([...to].flatMap(([id, [dx, dy]]) => (Math.abs(dx) < 0.5 && Math.abs(dy) < 0.5 ? [] : carried([id]).filter((i) => i.kind !== "arrow").map((i) => ({ set: i.id, to: { x: round(i.x + dx), y: round(i.y + dy) } })))));
}
export function toggleDone(): void {
  const chosen = [...selection].map((i) => items.get(i)!);
  const all = chosen.every((i) => i.done);
  commit(chosen.map((i) => ({ set: i.id, to: { done: all ? null : true } })));
}

const MARK = "board-items:";
function copy(e: ClipboardEvent, cut: boolean): void {
  if (writing() || !selection.size) return;
  e.preventDefault();
  const list = withArrows(carried(selection));
  // Other programs, and agents, get lines they can read. This page takes the exact items.
  const plain = () => list.map((i) => i.text).filter(Boolean).join("\n");
  e.clipboardData!.setData("text/plain", (app.linked && linesNow(list.map((i) => i.id))) || plain() || " ");
  e.clipboardData!.setData("text/html", `<meta name="${MARK}" content="${encodeURIComponent(JSON.stringify({ page: pageId, list, deep: deepOf(list), ...(withShares(list) ? { away: onItsOwn(list) } : {}) }))}">`);
  if (cut) removeChosen();
}
const writing = () => document.activeElement instanceof HTMLInputElement || document.activeElement instanceof HTMLTextAreaElement;
document.addEventListener("copy", (e) => copy(e, false));
document.addEventListener("cut", (e) => copy(e, true));
document.addEventListener("paste", async (e) => {
  if (writing()) return;
  e.preventDefault();
  const data = e.clipboardData!;
  const [x, y] = toWorld(mouse[0], mouse[1]);
  const files = [...data.files];
  const found = data.getData("text/html").match(new RegExp(`${MARK}" content="([^"]+)"`));
  if (found) {
    try {
      const clip = JSON.parse(decodeURIComponent(found[1]!)) as { page: string; list: Item[]; deep?: Item[]; away?: { list: Item[]; deep: Item[] } };
      const gone = clip.page !== pageId || [...clip.list, ...clip.deep ?? []].some((i) => i.same && !all.has(i.same));
      const said = gone && clip.away ? { page: clip.page, ...clip.away } : clip;
      // From another board: the files behind the items come along, or nothing does.
      if (said.page !== pageId && !(await fetchFrom(said.page, [...said.list, ...said.deep ?? []]))) return;
      const old = said.list.map((i) => ({ ...blank(i.id, i.kind), ...i, snug: !!i.snug }));
      const r = around(old.filter((i) => i.kind !== "arrow"));
      let [dx, dy] = r ? [onGrid(x - r.x - r.w / 2), onGrid(y - r.y - r.h / 2)] : [24, 24];
      // Not on top of what is there: a copy of something lies a step to the side of it, and the next one a step further.
      if (r && Math.abs(dx) < r.w * 0.7 && Math.abs(dy) < r.h * 0.9 && old.some((i) => items.has(i.id))) [dx, dy] = [24, 24];
      const taken = () => old.some((i) => i.kind !== "arrow" && [...items.values()].some((o) => o.kind === i.kind && o.text === i.text && Math.abs(o.x - i.x - dx) < 12 && Math.abs(o.y - i.y - dy) < 12));
      while (taken()) [dx, dy] = [dx + 24, dy + 24];
      const list = copies(old, dx, dy, (said.deep ?? []).map((i) => ({ ...blank(i.id, i.kind), ...i, snug: !!i.snug })));
      commit(adding(list));
      select(list.map((i) => i.id));
    } catch { /* not ours after all */ }
    return;
  }
  // A spreadsheet or a text editor may offer a picture of its words. The words are worth more.
  const text = data.getData("text/plain").replace(/^\s*\n|\s+$/g, "");
  if (!text) return void (files.length ? bring(files, [x, y]) : hooks.note("There is nothing to paste that a board can hold."));
  const one = selection.size === 1 ? items.get([...selection][0]!) : undefined;
  if (safe(text) && one && ["box", "note", "text"].includes(one.kind) && one.text && !/[\n[\]]/.test(one.text)) {
    // An address pasted on an item is its link.
    const linked = { ...one, text: `[${one.text}](${text})` };
    return commit([{ set: one.id, to: { text: linked.text, ...fitted(linked, false) } }]);
  }
  await takeWords(text, [x, y], titleIn(data.getData("text/html"), text));
});
let mouse: Point = [innerWidth / 2, innerHeight / 2];
addEventListener("pointermove", (e) => (mouse = [e.clientX, e.clientY]), { passive: true });

const KEYS: Record<string, Tool> = { v: "select", h: "hand", b: "box", r: "box", n: "note", t: "text", s: "section", a: "arrow", l: "arrow", p: "pen" };
export const extraKeys: Record<string, () => void> = {};

addEventListener("keydown", (e) => {
  if (writing() || document.querySelector("#wall[open]")) return;
  const command = e.metaKey || e.ctrlKey, key = e.key.toLowerCase();
  const act = (f: () => void) => {
    e.preventDefault();
    f();
  };
  if (command) {
    if (key === "z") return act(e.shiftKey ? redo : undo);
    if (key === "y") return act(redo);
    if (key === "a") return act(() => { const home = drawingNow(); select([...items.keys()].filter((i) => pieceOf(i) === home)); });
    if (key === "d") return act(duplicate);
    if (key === "=" || key === "+") return act(() => zoomBy(innerWidth / 2, innerHeight / 2, view.zoom * 1.25, true));
    if (key === "-") return act(() => zoomBy(innerWidth / 2, innerHeight / 2, view.zoom / 1.25, true));
    if (key === "0") return act(() => zoomBy(innerWidth / 2, innerHeight / 2, 1, true));
    return;
  }
  if (document.activeElement instanceof HTMLButtonElement && (key === " " || key === "enter")) return;
  if (key === " ") {
    space = true;
    cursor();
    return e.preventDefault();
  }
  if (key === "escape") {
    if (tidying.trial) return act(putBack);
    if (pointed.at && !doing) forget();
    if (doing) {
      doing.cancel?.();
      doing = null;
      tell("paint");
    } else if (tool.now !== "select") pick("select");
    // From a piece to all of its drawing, and then to nothing.
    else if (drawingNow()) select([drawingNow()!]);
    else if (selection.size) select([]);
    else back();
    return closeMenus();
  }
  if (key === "backspace" || key === "delete") return act(removeChosen);
  if (key === "enter" && tidying.trial) return act(keepTidy);
  if (selection.size === 1) {
    const one = [...selection][0]!, solid = items.get(one)?.kind !== "arrow";
    if (key === "enter") return act(() => (one === quick.last ? void branch(true) : inner.has(one) && !opened.has(one) ? goInside(items.get(one)!) : startEditing(one)));
    if (key === "f2") return act(() => startEditing(one));
    // Tab goes from button to button, but on the board it grows the map.
    if (key === "tab" && solid && !e.shiftKey && (document.activeElement === canvas || document.activeElement === document.body)) return act(() => void branch(false));
  }
  if (key === "k" && !e.altKey) {
    if (!e.repeat) {
      // Hold it to point once, or press it and then point.
      held = { since: e.timeStamp, before: tool.now };
      pick("point");
    }
    return e.preventDefault();
  }
  const arrows: Record<string, Point> = { arrowleft: [-1, 0], arrowright: [1, 0], arrowup: [0, -1], arrowdown: [0, 1] };
  const way = arrows[key];
  if (way) {
    const far = e.shiftKey ? 20 : 2;
    if (!selection.size) return act(() => byHand({ ...view, x: view.x + (way[0] * 60) / view.zoom, y: view.y + (way[1] * 60) / view.zoom }));
    nudging ||= newId("k");
    clearTimeout(nudged);
    nudged = window.setTimeout(() => (nudging = ""), 700);
    return act(() => commit(carried(selection).filter((i) => i.kind !== "arrow").map((i) => ({ set: i.id, to: { x: i.x + way[0] * far, y: i.y + way[1] * far } })), nudging));
  }
  if (hasLevels() && "0123".includes(key)) return act(() => toLevel(key === "0" ? ALL : Number(key)));
  if (key === "1" || key === "!") return act(() => overview());
  if (key === "2" && selection.size) return act(() => { takeView(); fit(true, around([...selection].map((i) => boundsOf(items.get(i)!)).filter((r) => r !== null))); });
  if (key === "0") return act(() => zoomBy(innerWidth / 2, innerHeight / 2, 1, true));
  if (key === "+" || key === "=") return act(() => zoomBy(innerWidth / 2, innerHeight / 2, view.zoom * 1.25, true));
  if (key === "-") return act(() => zoomBy(innerWidth / 2, innerHeight / 2, view.zoom / 1.25, true));
  if (key === "]" && selection.size) return act(() => restack(true));
  if (key === "[" && selection.size) return act(() => restack(false));
  if (key === "x" && selection.size) return act(toggleDone);
  if (extraKeys[key]) return act(extraKeys[key]);
  if (KEYS[key] && !e.altKey) act(() => pick(KEYS[key]!, key === "b" || key === "r" ? tool.shape : undefined));
});
let nudging = "", nudged = 0;
let held: { since: number; before: Tool } | null = null;
addEventListener("keyup", (e) => {
  if (e.key === " ") {
    space = false;
    cursor();
  } else if (e.key.toLowerCase() === "k" && held) {
    const long = e.timeStamp - held.since > 350;
    if (long && tool.now === "point" && !doing) pick(held.before === "point" ? "select" : held.before);
    held = null;
    pointed.changed();
  }
});
/** While the key is down its letters would land in the chat. */
export const pointing = () => held !== null;
addEventListener("blur", () => {
  space = false;
  held = null;
});
