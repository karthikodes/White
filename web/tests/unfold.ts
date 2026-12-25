// Levels of a board in the page, the same as src/unfold.rs and src/inside.rs, which explain them. It is kept here, with its
// test, until the page draws levels, and then moves to web/src as it is. It needs nothing from the page.
import type { Point } from "../src/look.ts";

export interface Rect { x: number; y: number; w: number; h: number }
/** What it needs to know of an item. */
export interface Thing extends Rect {
  id: string;
  kind: string;
  inside?: string | null;
  text?: string;
  from?: string | null;
  to?: string | null;
  start?: Point | null;
  end?: Point | null;
  color?: string;
  style?: string;
  heads?: string;
  z?: number;
}
export interface Seen<T> {
  /** Where each thing is drawn. Loose ends of arrows are in `ends`. */
  places: Map<string, Rect>;
  ends: Map<string, [Point | null, Point | null]>;
  open: Set<string>;
  /** An arrow at the nearest things one can see, and how many it stands for. */
  arrows: { item: T; from: string | null; to: string | null; text: string; count: number }[];
}

export const BAND = 52, SIDE = 36;
const TITLE = 0.31, AIR = 0.05, LEAST = [900, 520] as const;

/** How the inside is drawn in its box while one zooms in: a point of it is at `x + px * scale`, `y + py * scale`. */
export function room(box: Rect, inside: Rect | null): { scale: number; x: number; y: number } {
  const b = inside ?? { x: 0, y: 0, w: 0, h: 0 };
  const rw = box.w * (1 - 2 * AIR), rh = box.h * (1 - TITLE - AIR);
  const scale = Math.min(rw / Math.max(b.w, LEAST[0]), rh / Math.max(b.h, LEAST[1]));
  return { scale, x: box.x + box.w / 2 - (b.x + b.w / 2) * scale, y: box.y + box.h * TITLE + rh / 2 - (b.y + b.h / 2) * scale };
}

interface Span { start: number; size: number; more: number }

/** How far each thing moves so that what came before another one still does, with the same gap at least. */
function spread(spans: Span[]): { by: number[]; all: number } {
  const start = spans.map((s) => Math.round(s.start * 10)), end = spans.map((s) => Math.round((s.start + s.size) * 10)), n = spans.length;
  const order = spans.map((_, k) => k), byStart = [...order].sort((a, b) => start[a]! - start[b]! || end[a]! - end[b]!), byEnd = [...order].sort((a, b) => end[a]! - end[b]! || start[a]! - start[b]!);
  const low: number[] = Array(n).fill(0), high: number[] = Array(n).fill(0);
  let done = 0, most = 0;
  for (const b of byStart) {
    for (let a = byEnd[done]!; done < n && end[a]! <= start[b]! && start[a]! < start[b]!; a = byEnd[++done]!) most = Math.max(most, low[a]! + spans[a]!.more);
    low[b] = most;
  }
  const all = spans.reduce((m, s, k) => Math.max(m, low[k]! + s.more), 0);
  let least = all;
  done = n;
  for (const a of byEnd.reverse()) {
    for (let b = byStart[done - 1]!; done > 0 && start[b]! >= end[a]! && start[b]! > start[a]!; b = byStart[--done - 1]!) least = Math.min(least, high[b]!);
    high[a] = least - spans[a]!.more;
  }
  return { by: low.map((v, k) => (v + high[k]!) / 2), all };
}

const union = (a: Rect | null, b: Rect): Rect => {
  if (!a) return { ...b };
  const x = Math.min(a.x, b.x), y = Math.min(a.y, b.y);
  return { x, y, w: Math.max(a.x + a.w, b.x + b.w) - x, h: Math.max(a.y + a.h, b.y + b.h) - y };
};
const has = (r: Rect, x: number, y: number) => x >= r.x && x <= r.x + r.w && y >= r.y && y <= r.y + r.h;

/** `inside` is the box to start in, null for the page. Level 1 opens nothing. `chosen` says of single boxes whether they are open. */
export function unfold<T extends Thing>(items: Map<string, T>, inside: string | null, level: number, chosen: Map<string, boolean>): Seen<T> {
  const levels = new Map<string | null, T[]>(), all = [...items.values()].sort((a, b) => (a.id < b.id ? -1 : 1));
  for (const i of all) {
    if (i.kind === "arrow" && i.from && i.to) continue;
    const home = i.inside ?? null;
    levels.get(home)?.push(i) ?? levels.set(home, [i]);
  }
  // A place is known by the item, and for a loose end by which one it is.
  type Spot = { key: string; id: string; end: 0 | 1 | null; r: Rect };
  const own = new Map<string, Rect>(), bounds = new Map<string | null, Rect>(), open = new Set<string>();

  function one(box: string | null, depth: number): Rect | null {
    const here = levels.get(box);
    if (!here) return null;
    const sections = here.filter((i) => i.kind === "section");
    const home = (r: Rect, me: T | null): string | null => {
      let best: T | null = null;
      for (const s of sections) {
        if (s === me) continue;
        const big = me?.kind === "section";
        const around = big ? s.w * s.h > r.w * r.h && r.x >= s.x - 1 && r.y >= s.y - 1 && r.x + r.w <= s.x + s.w + 1 && r.y + r.h <= s.y + s.h + 1 : has(s, r.x + r.w / 2, r.y + r.h / 2);
        if (around && (!best || s.w * s.h < best.w * best.h || (s.w * s.h === best.w * best.h && s.id < best.id))) best = s;
      }
      return best?.id ?? null;
    };
    const groups = new Map<string | null, Spot[]>();
    const put = (home: string | null, s: Spot) => void (groups.get(home)?.push(s) ?? groups.set(home, [s]));
    for (const i of here) {
      if (i.kind !== "arrow") put(home(i, i), { key: i.id, id: i.id, end: null, r: { x: i.x, y: i.y, w: i.w, h: i.h } });
      else for (const end of [0, 1] as const) {
        const p = end ? i.end : i.start;
        if (p) put(home({ x: p[0], y: p[1], w: 0, h: 0 }, null), { key: `${i.id} ${end}`, id: i.id, end, r: { x: p[0], y: p[1], w: 0, h: 0 } });
      }
    }
    const moved = new Map<string, Rect>();
    const group = (section: string | null): [number, number] => {
      const things = groups.get(section) ?? [];
      const more = things.map((t): [number, number] => {
        if (t.end !== null) return [0, 0];
        if (groups.has(t.id)) return group(t.id);
        if (!levels.has(t.id) || !(chosen.get(t.id) ?? depth + 1 < level)) return [0, 0];
        open.add(t.id);
        const inner = one(t.id, depth + 1) ?? { x: 0, y: 0, w: 0, h: 0 };
        return [Math.max(inner.w + 2 * SIDE - t.r.w, 0), Math.max(inner.h + BAND + SIDE - t.r.h, 0)];
      });
      const x = spread(things.map((t, k) => ({ start: t.r.x, size: t.r.w, more: more[k]![0] }))), y = spread(things.map((t, k) => ({ start: t.r.y, size: t.r.h, more: more[k]![1] })));
      things.forEach((t, k) => moved.set(t.key, { x: x.by[k]!, y: y.by[k]!, w: t.r.w + more[k]![0], h: t.r.h + more[k]![1] }));
      return [x.all, y.all];
    };
    group(null);
    let total: Rect | null = null;
    const down = (section: string | null, dx: number, dy: number) => {
      for (const t of groups.get(section) ?? []) {
        const m = moved.get(t.key)!, r = { x: t.r.x + dx + m.x, y: t.r.y + dy + m.y, w: m.w, h: m.h };
        own.set(t.key, r);
        total = union(total, r);
        if (t.end === null && groups.has(t.id)) down(t.id, dx + m.x, dy + m.y);
      }
    };
    down(null, 0, 0);
    if (total) bounds.set(box, total);
    return total;
  }
  one(inside, 0);

  const out: Seen<T> = { places: new Map(), ends: new Map(), open, arrows: [] };
  const loose: T[] = [];
  const place = (box: string | null, dx: number, dy: number) => {
    for (const i of levels.get(box) ?? []) {
      const at = (key: string): Point | null => { const r = own.get(key); return r ? [r.x + dx, r.y + dy] : null; };
      if (i.kind === "arrow") {
        out.ends.set(i.id, [at(`${i.id} 0`), at(`${i.id} 1`)]);
        loose.push(i);
        continue;
      }
      const o = own.get(i.id)!, r = { ...o, x: o.x + dx, y: o.y + dy };
      out.places.set(i.id, r);
      if (open.has(i.id)) {
        const b = bounds.get(i.id)!;
        place(i.id, r.x + (r.w - b.w) / 2 - b.x, r.y + BAND - b.y);
      }
    }
  };
  place(inside, 0, 0);

  // Arrows end at the nearest thing one can see. Several that fall together become one.
  const up = (id: string) => items.get(id)?.inside ?? null;
  const seen = (id: string): string | null => {
    let at: string | null = id;
    for (let k = 0; at && k <= items.size; k++, at = up(at)) if (out.places.has(at)) return at;
    return null;
  };
  const within = (id: string, box: string) => {
    let at = up(id);
    for (let k = 0; at && k <= items.size; k++, at = up(at)) if (at === box) return true;
    return false;
  };
  for (const i of loose) {
    const from = i.from ? seen(i.from) : null, to = i.to ? seen(i.to) : null;
    if ((i.from && !from) || (i.to && !to)) out.ends.delete(i.id);
    else out.arrows.push({ item: i, from, to, text: i.text ?? "", count: 1 });
  }
  type Joined = Seen<T>["arrows"][number] & { real: boolean };
  const joined: Joined[] = [], pairs = new Map<string, Joined>();
  for (const a of all.filter((i) => i.kind === "arrow" && i.from && i.to).sort((a, b) => (a.z ?? 0) - (b.z ?? 0) || (a.id < b.id ? -1 : 1))) {
    const from = seen(a.from!), to = seen(a.to!);
    if (!from || !to || from === to || within(from, to) || within(to, from)) continue;
    const key = `${from} ${to}`, real = from === a.from && to === a.to, first = pairs.get(key), text = a.text ?? "";
    if (first && !(real && first.real)) {
      // One that somebody drew between the two boxes says the same in general, and is not counted.
      if (!real) first.count++;
      if (real) Object.assign(first, { item: a, text, real });
      else if (!first.real && first.text !== text) first.text = "";
      continue;
    }
    const j: Joined = { item: a, from, to, text, count: real ? 0 : 1, real };
    joined.push(j);
    if (!first) pairs.set(key, j);
  }
  // It goes, if it has no words, when its box is open and one can see a finer one.
  const general = new Map(joined.filter((j) => j.real && !j.text && (open.has(j.from!) || open.has(j.to!))).map((j) => [`${j.from} ${j.to}`, false]));
  if (general.size) {
    const starts = new Set([...general.keys()].map((k) => k.split(" ")[0]!)), around = (id: string) => { const all = [id]; for (let at = up(id); at && all.length <= items.size; at = up(at)) all.push(at); return all; };
    for (const j of joined) for (const f of around(j.from!)) if (starts.has(f)) for (const t of around(j.to!)) if ((f !== j.from || t !== j.to) && general.has(`${f} ${t}`)) general.set(`${f} ${t}`, true);
  }
  for (const { real: _, ...a } of joined.map((j) => ({ ...j, count: Math.max(j.count, 1) })).filter((j) => !(j.real && !j.text && general.get(`${j.from} ${j.to}`)))) out.arrows.push(a.count > 1 ? { ...a, text: a.text ? `${a.text} (${a.count})` : String(a.count) } : a);
  return out;
}
