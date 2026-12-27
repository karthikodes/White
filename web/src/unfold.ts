// Levels of a board in the page, the same as src/unfold.rs and src/inside.rs, which explain them. A test holds the two
// against each other. It needs nothing from the page.
import { title, type Item, type Point } from "./look.ts";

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
  /** What it took for the widths of rows. Given back to `unfold`, it looks for no better one. */
  shape: Shape;
}

export const BAND = 52, SIDE = 36;
/** How wide rows may be on the level itself, and in the boxes that are open on it. */
export type Shape = [outer: number, inner: number];
const ONE_LINE: Shape = [Infinity, Infinity], LINES = 72, WINDOW = [1440, 820] as const, CLEAR = 0.8, MANY = 400;
const fits = (r: Rect) => Math.min(WINDOW[0] / (r.w + 80), WINDOW[1] / (r.h + 80));
const TITLE = 0.31, AIR = 0.05, LEAST = [900, 520] as const;

/** How the inside is drawn in its box while one zooms in: a point of it is at `x + px * scale`, `y + py * scale`. */
export function room(box: Rect, inside: Rect | null): { scale: number; x: number; y: number } {
  const b = inside ?? { x: 0, y: 0, w: 0, h: 0 };
  const rw = box.w * (1 - 2 * AIR), rh = box.h * (1 - TITLE - AIR);
  const scale = Math.min(rw / Math.max(b.w, LEAST[0]), rh / Math.max(b.h, LEAST[1]));
  return { scale, x: box.x + box.w / 2 - (b.x + b.w / 2) * scale, y: box.y + box.h * TITLE + rh / 2 - (b.y + b.h / 2) * scale };
}

interface Span { start: number; size: number; more: number; edge: boolean }

/** How far each thing moves so that what came before another one still does, with the same gap at least. */
function spread(spans: Span[]): { by: number[]; all: number } {
  const start = spans.map((s) => Math.round(s.start * 10)), end = spans.map((s) => Math.round((s.start + s.size) * 10)), n = spans.length;
  const order = spans.map((_, k) => k), byStart = [...order].sort((a, b) => start[a]! - start[b]! || end[a]! - end[b]!), byEnd = [...order].sort((a, b) => end[a]! - end[b]! || start[a]! - start[b]!);
  const begin = new Map<number, number>();
  for (const s of start) begin.set(s, (begin.get(s) ?? 0) + 1);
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
    high[a] = spans[a]!.edge && begin.get(start[a]!)! > 1 ? low[a]! : least - spans[a]!.more;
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
export function unfold<T extends Thing>(items: Map<string, T>, inside: string | null, level: number, chosen: Map<string, boolean>, given?: Shape): Seen<T> {
  const pieces: T[] = [], levels = new Map<string | null, T[]>(), all = [...items.values()].sort((a, b) => (a.id < b.id ? -1 : 1));
  for (const i of all) {
    if (i.kind === "arrow" && i.from && i.to) continue;
    const home = i.inside ?? null;
    // The pieces of a drawing are no level: they lie in it as they are, and are put there at the end.
    if (home && items.get(home)?.kind === "drawing") {
      pieces.push(i);
      continue;
    }
    levels.get(home)?.push(i) ?? levels.set(home, [i]);
  }
  // A place is known by the item, and for a loose end by which one it is.
  type Spot = { key: string; id: string; end: 0 | 1 | null; r: Rect };
  const own = new Map<string, Rect>(), bounds = new Map<string | null, Rect>(), open = new Set<string>();

  let shape = ONE_LINE, breaks: [number, number] = [0, 0];

  // Boxes in one row that would get too wide go on in lines below, about equally long.
  function lines(things: Spot[], more: [number, number][], depth: number): { at: Rect[]; w: number; h: number } | null {
    const wanted = shape[depth ? 1 : 0];
    const plain = (t: Spot) => t.end === null && ["box", "note", "image"].includes(items.get(t.id)!.kind);
    if (wanted === Infinity || things.length < 2 || (!depth && more.every((m) => m[0] <= 0)) || !things.every(plain)) return null;
    const row = things.map((_, k) => k).sort((a, b) => things[a]!.r.x - things[b]!.r.x || (things[a]!.id < things[b]!.id ? -1 : 1));
    const n = row.length, r = row.map((k) => things[k]!.r), right = (k: number) => r[k]!.x + r[k]!.w, middle = (k: number) => r[k]!.y + r[k]!.h / 2;
    for (let k = 1; k < n; k++) if (r[k]!.x < right(k - 1) || Math.abs(middle(k) - middle(k - 1)) * 2 > Math.min(r[k]!.h, r[k - 1]!.h)) return null;
    const wide = row.map((t, k) => r[k]!.w + more[t]![0]), gap = r.map((o, k) => (k ? o.x - right(k - 1) : 0));
    const was = right(n - 1) - r[0]!.x, widest = Math.max(0, ...wide), most = Math.max(wanted, widest, depth ? 0 : was);
    const begins = (most: number): number[] => {
      const out = [0];
      for (let k = 1, x = wide[0]!; k < n; k++) {
        x += gap[k]! + wide[k]!;
        if (x > most + 0.01) out.push(k), (x = wide[k]!);
      }
      return out;
    };
    let first = begins(most);
    if (first.length < 2) return null;
    if (n <= 40) {
      const widths: number[] = [];
      for (let a = 0; a < n; a++) for (let b = a, x = 0; b < n; b++) widths.push((x += (b > a ? gap[b]! : 0) + wide[b]!));
      const even = widths.filter((w) => w >= widest && w < most).sort((a, b) => a - b).map(begins).find((f) => f.length === first.length);
      first = even ?? first;
    }
    const top = Math.min(...r.map((o) => o.y)), high = Math.max(...r.map((o) => o.y + o.h)) - top, at: Rect[] = Array(n);
    let y = top, all = 0;
    first.forEach((a, l) => {
      const end = first[l + 1] ?? n;
      let tall = 0, x = r[0]!.x;
      for (let k = a; k < end; k++) tall = Math.max(tall, r[k]!.h + more[row[k]!]![1]);
      for (let k = a; k < end; k++) {
        x += k === a ? 0 : gap[k]!;
        const h = r[k]!.h + more[row[k]!]![1];
        at[row[k]!] = { x: x - r[k]!.x, y: y + (tall - h) / 2 - r[k]!.y, w: wide[k]!, h };
        x += wide[k]!;
      }
      all = Math.max(all, x - r[0]!.x);
      y += tall + LINES;
    });
    breaks[depth ? 1 : 0] += first.length - 1;
    return { at, w: Math.max(all - was, 0), h: Math.max(y - LINES - top - high, 0) };
  }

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
      const broken = lines(things, more, depth);
      if (broken) {
        things.forEach((t, k) => moved.set(t.key, broken.at[k]!));
        return [broken.w, broken.h];
      }
      // The parts of a page keep the edge they share.
      const edges = things.map((t) => t.end === null && ["section", "table", "text"].includes(items.get(t.id)!.kind));
      const x = spread(things.map((t, k) => ({ start: t.r.x, size: t.r.w, more: more[k]![0], edge: edges[k]! }))), y = spread(things.map((t, k) => ({ start: t.r.y, size: t.r.h, more: more[k]![1], edge: edges[k]! })));
      things.forEach((t, k) => moved.set(t.key, { x: x.by[k]!, y: y.by[k]!, w: t.r.w + more[k]![0], h: t.r.h + more[k]![1] }));
      return [x.all, y.all];
    };
    group(null);
    let total: Rect | null = null;
    const down = (section: string | null, dx: number, dy: number) => {
      for (const t of groups.get(section) ?? []) {
        const m = moved.get(t.key)!, r = { x: t.r.x + dx + m.x, y: t.r.y + dy + m.y, w: m.w, h: m.h };
        own.set(t.key, r);
        // The name of a section stands above it, and needs room as well: the name of the box around it is right there.
        const i = t.end === null ? items.get(t.id)! : null, over = i?.kind === "section" && i.text?.trim() ? i.y - title(i as unknown as Item).y : 0;
        total = union(total, { ...r, y: r.y - over, h: r.h + over });
        if (t.end === null && groups.has(t.id)) down(t.id, dx + m.x, dy + m.y);
      }
    };
    down(null, 0, 0);
    if (total) bounds.set(box, total);
    return total;
  }
  const size = (s: Shape): number => {
    [shape, breaks] = [s, [0, 0]];
    const r = one(inside, 0);
    return r ? fits(r) : 1;
  };
  // The widths of rows at which all of it can be shown the largest. As long as everything can be read, nothing breaks.
  let most = size(given ?? ONE_LINE);
  if (!given && most < CLEAR && open.size && own.size <= MANY) {
    let best = ONE_LINE;
    for (const outer of [Infinity, 2400, 2000, 1600, 1200]) for (const inner of [Infinity, 1100, 800, 500]) {
      let worth = Math.min(size([outer, inner]), CLEAR);
      for (let k = 0; k < breaks[0]; k++) worth *= 0.95;
      for (let k = 0; k < breaks[1]; k++) worth *= 0.98;
      if (worth > most * 1.02) [most, best] = [worth, [outer, inner]];
    }
    size(best);
  }

  const out: Seen<T> = { places: new Map(), ends: new Map(), open, arrows: [], shape };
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
  for (const i of pieces) {
    const d = items.get(i.inside!)!, r = out.places.get(d.id);
    if (!r) continue;
    const dx = r.x - (d.start?.[0] ?? 0), dy = r.y - (d.start?.[1] ?? 0), at = (p: Point | null | undefined): Point | null => (p ? [p[0] + dx, p[1] + dy] : null);
    if (i.kind === "arrow") out.ends.set(i.id, [at(i.start), at(i.end)]), loose.push(i);
    else out.places.set(i.id, { x: i.x + dx, y: i.y + dy, w: i.w, h: i.h });
  }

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
