// The compact way: where the words stand in a thing that is drawn like this. Mirrors src/snug.rs, and a test keeps the two equal.
import { thousands } from "./chart.ts";
import { LINE, LOOK, sizeAs, signsOf, textWidth, title, type Item, type Point, type Rect } from "./look.ts";

/** The round disc at the left with a number or a sign in it. */
export const DISC = 25;
/** Between the edge of a box and what is in it, at the sides and above. */
const SIDE = 16, ABOVE = 9.5;
/** Between the words and what stands at the right. */
const APART = 14;
/** Around what is in a section, and the room for its name. */
export const PAD = 13;
const BAND = 43;
/** A small picture of something that goes in or comes out. */
export const FRAME = 56;
/** Letters of a word at the right, and on an arrow. */
export const SMALL = 12.5;
/** Around a table that stands by itself. */
export const CARD: Point = [16, 13];

/** Words from the left and all that belongs to it. The round shapes and those for things that are stored keep their words in the middle. */
export const isRow = (i: Item) => i.snug && !i.exact && (i.kind === "note" || (i.kind === "box" && (i.shape === "rounded" || i.shape === "rectangle")));
export const isFrame = (i: Item) => i.snug && i.kind === "box" && i.shape === "frame";
export const isTitle = (i: Item) => i.snug && i.kind === "text" && i.size === "xl";
const list = (i: Item) => Object.entries(i.facts ?? {});
/** One number stands at the right, those of a title are large beside it. */
export const factsAside = (i: Item) => i.snug && ((isRow(i) && !i.tag && list(i).length === 1 && !cardLine(i)) || isTitle(i));
/** Which line of a card a note is, of how many, and whether it brings the card along, because no section is around it. */
export function cardLine(i: Item): [line: number, of: number, pane: boolean] | null {
  if (i.kind !== "note" || i.style !== "bare" || !i.snug) return null;
  const p = i.no.split("/");
  return [parseInt(p[0]!) || 1, parseInt(p[1] ?? "") || 1, p.length > 2];
}
export const hasDisc = (i: Item) => isRow(i) && !cardLine(i) && (!!i.no || signsOf(i).length > 0);
export const valueSize = (i: Item) => Math.min(sizeAs(i, "name"), 24) * (i.kind === "note" ? 1 : 1.05);
/** Short words about a thing: the first one stands large beside its name, unless it is long, and the others are quiet. */
export function tagsOf(i: Item): [first: string, rest: string] {
  if (!i.tag) return ["", ""];
  const all = i.tag.split(", ").map(amount), first = all[0]!, dots = (t: string[]) => t.join(" \u00b7 ");
  // That something is not known is no news. In a heading it stands where others beside it have their number.
  if (i.kind !== "section" && /(^|.* )not (told|given|known|said|named)$|unknown$/is.test(first)) return ["", dots(all)];
  // In a heading only if the name has room beside it, and a round thing has no place at its right.
  const crowded = i.kind === "section" && i.w > 60 && textWidth(saidIn(i)[0], headingSize(i), "name") + textWidth(first, headingSize(i) * TAG, "name") + 14 > i.w - 2 * PAD - 8;
  return crowded || (i.kind === "box" && !isRow(i)) || !!cardLine(i) || [...first].length > 24 ? ["", dots(all)] : [first, dots(all.slice(1))];
}
/** An amount as it is drawn: `63000 euro` with its sign. `10115 Berlin` is none. */
export const amount = (words: string): string => (/^\p{Lu}\p{Ll}/u.test(words.replace(/^\D*\d*\s*/, "")) ? words : thousands(words, ","));
/** What stands at the right: words, whether they are a pill, and how wide that is. */
export function aside(i: Item): [words: string, pill: boolean, w: number] | null {
  if (!isRow(i) || cardLine(i)) return null;
  const facts = list(i), words = i.tag ? tagsOf(i)[0] : facts.length === 1 ? amount(facts[0]![1]) : "";
  if (!words) return null;
  // A number stands there as it is, a word gets a ground of its own.
  const pill = !/^[\d+\-<>~$\u20ac\u00a3]/.test(words), w = pill ? textWidth(words, SMALL, "name") + 20   : textWidth(words, valueSize(i), "name") + (asideName(i) ? textWidth(asideName(i), 13.5, "words") + 6 : 0);
  return [words, pill, Math.ceil(w * 10) / 10];
}
/** What that number is, small before it: `memory 4.2 GB`. */
export const asideName = (i: Item): string => (isRow(i) && factsAside(i) ? list(i)[0]![0] : "");
/** Room for words: left, right, above, below. Nothing for what the usual way knows. */
export function snugSides(i: Item): [number, number, number, number] | null {
  if (isFrame(i)) return [2, 2, FRAME + 5, 1];
  if (!isRow(i)) return null;
  const line = cardLine(i);
  if (line) {
    const [k, n, pane] = line, edge = pane ? 15 : 3;
    return [edge + 21, edge, pane && k === 1 ? 12 : 3.5, pane && k === n ? 12 : 3.5];
  }
  const bare = i.style === "bare", disc = hasDisc(i);
  const left = disc ? (bare ? 0 : 11) + DISC + 12 : bare ? 2 : SIDE, a = aside(i), above = bare ? 5 : i.kind === "note" ? 11 : ABOVE;
  return [left, (bare ? 2 : SIDE) + (a ? a[2] + APART : 0), above, above];
}
/** The middle of the disc. */
export const discAt = (i: Item, r: Rect): Point => [r.x + DISC / 2 + (i.style === "bare" ? 0 : 11), r.y + r.h / 2];

// A section has its name in its frame

/** A name without what stands behind it in brackets, and that. */
export function nameOf(first: string): [name: string, quiet: string] {
  const t = first.trim(), cut = t.indexOf(", ");
  // `Scores in dB, higher is better` as well.
  if (cut >= 0 && first.trimEnd().toLowerCase().endsWith(" is better")) return [t.slice(0, cut), t.slice(cut + 2)];
  if (t.endsWith(")")) {
    const inner = t.slice(0, -1), at = inner.lastIndexOf(" (");
    if (at >= 0 && inner.slice(0, at).trim()) return [inner.slice(0, at).trim(), inner.slice(at + 2)];
  }
  return [t, ""];
}
/** The name, and what stands small beside it: `Against last year (in euros)`. */
export function heading(i: Item): [name: string, quiet: string] {
  const [name, quiet] = saidIn(i), rest = tagsOf(i)[1];
  return [name, [quiet, rest].filter(Boolean).join(" \u00b7 ")];
}
function saidIn(i: Item): [name: string, quiet: string] {
  const at = i.text.indexOf("\n"), first = at < 0 ? i.text : i.text.slice(0, at), end = at < 0 ? "" : i.text.slice(at).trim();
  if (end) return [first.trim(), end.split("\n")[0]!];
  const both = nameOf(first);
  if (both[1]) return both;
  const cut = both[0].indexOf(": ");
  return cut < 0 ? both : [both[0].slice(0, cut).trim(), both[0].slice(cut + 2).trim()];
}
export const headingSize = (i: Pick<Item, "size">) => LOOK.sizes.title[i.size] * 0.8;
/** How large that is, beside the name. */
export const TAG = 0.86;
/** The word or the number at the end of its name, and how wide it is. */
export const headingTag = (i: Item) => { const t = tagsOf(i)[0]; return t ? textWidth(t, headingSize(i) * TAG, "name") + 14 : 0; };
/** Whether that has no room beside the name and stands below it. */
export function headingBelow(i: Item): boolean {
  const [name, quiet] = heading(i);
  // Its own number stands at the right as well.
  const facts = list(i), own = facts.reduce((a, [n, v]) => a + textWidth(facts.length === 1 ? amount(v) : `${n} ${amount(v)} \u00b7 `, headingSize(i), "name") + 14, 0);
  return !!quiet && textWidth(name, headingSize(i), "name") + textWidth(quiet, 13.5, "words") + 8 > i.w - 2 * PAD - 8 - headingTag(i) - own;
}
/** From the top of the frame to what is in it. */
export const band = (i: Item) => (i.text.trim() ? (headingBelow(i) ? BAND + 16 : BAND) + (headingSize(i) - headingSize({ size: "m" })) * LINE : PAD);
/** The name as it stands in the frame. */
export function snugTitle(i: Item): Rect {
  if (!i.text.trim()) return { x: i.x, y: i.y, w: 0, h: 0 };
  const h = headingSize(i) * LINE;
  return { x: i.x + PAD + 4, y: i.y + (band(i) - (headingBelow(i) ? 16 : 0) + 3 - h) / 2, w: Math.min(textWidth(heading(i)[0], headingSize(i), "name"), i.w - 2 * PAD - 8), h };
}
/** The name and the quiet words beside it: what no arrow and no other words should lie on. */
export function nameRoom(i: Item): Rect {
  const n = title(i), quiet = heading(i)[1];
  return i.snug && n.w && quiet && !headingBelow(i) ? { ...n, w: n.w + textWidth(quiet, 13.5, "words") + 8 } : n;
}

// The numbers beside a title

export const FIGURE = 24.5;
const wideFigure = ([name, v]: [string, string]) => Math.max(textWidth(amount(v), FIGURE, "name"), textWidth(name, 13.5, "words")) + 24;
/** Each as large as `FIGURE`, with its name below it: number, name, and where it ends at the right. */
export function figures(i: Item, wide = i.w): [value: string, name: string, end: number][] {
  if (!isTitle(i)) return [];
  let end = wide;
  return list(i).reverse().map((f): [string, string, number] => { const at = end; end -= wideFigure(f); return [amount(f[1]), f[0], at]; }).reverse();
}
/** How much of a title the numbers take. */
export const figuresWide = (i: Item) => list(i).reduce((a, f) => a + wideFigure(f), 0);

/** The small pill with the words of an arrow. */
export const pillOf = (words: string): [w: number, h: number] => [Math.ceil(textWidth(words, SMALL, "name") + 22), 21];

/** Where the words of a thing begin, how much room a line has, and where it stands in it. `high`: of all lines together. */
export interface Place { x: number; y: number; room: number; align: "left" | "center" | "right" }
export function placeOf(i: Item, r: Rect, high: number, sides: [number, number, number, number]): Place {
  const [left, right, above, below] = sides, align = i.align ?? (i.kind === "box" && !isRow(i) ? "center" : "left");
  if (isTitle(i)) return { x: r.x, y: r.y + r.h - high, room: r.w - figuresWide(i), align };
  if (cardLine(i) || isFrame(i) || (i.snug && i.kind === "text")) return { x: r.x + left, y: r.y + above, room: r.w - left - right, align: cardLine(i) ? "left" : isFrame(i) ? "center" : align };
  return { x: r.x + left, y: r.y + above + Math.max(0, (r.h - above - below - high) / 2), room: r.w - left - right, align };
}

// Short ways: from one thing to the one right below it or beside it

export type Way = { points: Point[]; label: Point };
/** How far from the end of an edge an arrow stays, and so far apart things may stand that a bent arrow joins. */
const END = 15, NEAR = 96;
const touches = (a: Rect, b: Rect) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
const contains = (a: Rect, b: Rect) => b.x >= a.x && b.y >= a.y && b.x + b.w <= a.x + a.w && b.y + b.h <= a.y + a.h;
const clamp = (v: number, low: number, high: number) => Math.max(low, Math.min(high, v));
const cent = (v: number) => (v < 0 ? -Math.round(-v * 100) : Math.round(v * 100)) / 100;
const byAge = (a: Item, b: Item) => a.z - b.z || (a.id < b.id ? -1 : 1);

/**
 * The arrows of a compact board that need no search: straight on through the middle of the narrower one, or with one bend to each side in
 * the gap between two rows. Everything else is left to route.ts.
 */
export function shortWays(items: ReadonlyMap<string, Item>, open: ReadonlySet<string>, piece: (id: string) => boolean): Map<string, Way> {
  const out = new Map<string, Way>(), arrows: Item[] = [];
  for (const i of items.values()) if (i.kind === "arrow" && i.snug && !i.from_row && !i.to_row) arrows.push(i);
  if (!arrows.length) return out;
  arrows.sort(byAge);
  const walls = [...items.values()].filter((i) => i.kind !== "arrow" && i.kind !== "pen" && i.kind !== "legend" && !piece(i.id)), pairs = new Set(arrows.map((a) => `${a.from}>${a.to}`)), seen = new Set<string>();
  const holder = (i: Item) => i.kind === "section" || open.has(i.id);
  const bends: { at: number; from: number; to: number; f: string; t: string }[] = [], ways: { a: Item; down: boolean; way: Point[]; p: Rect; q: Rect; beside: number }[] = [];
  for (const a of arrows) {
    const f = a.from ? items.get(a.from) : undefined, t = a.to ? items.get(a.to) : undefined, pair = `${a.from}>${a.to}`;
    if (!f || !t || f.kind === "arrow" || t.kind === "arrow") continue;
    if (seen.has(pair)) continue;
    seen.add(pair);
    // Over there and back again: beside each other.
    const beside = pairs.has(`${a.to}>${a.from}`) ? (f.id < t.id ? 10 : -10) : 0;
    const x0 = Math.min(f.x, t.x) - 4, y0 = Math.min(f.y, t.y) - 4, both = { x: x0, y: y0, w: Math.max(f.x + f.w, t.x + t.w) + 4 - x0, h: Math.max(f.y + f.h, t.y + t.h) + 4 - y0 };
    // What is around one of the two, or in one of them, is not in the way.
    let near: Item[] | null = null;
    const clear = (w: Point[]) => {
      near ??= walls.filter((o) => o !== f && o !== t && touches(o, both) && !(holder(o) && (contains(o, f) || contains(o, t))) && !(holder(f) && contains(f, o)) && !(holder(t) && contains(t, o)));
      for (let k = 1; k < w.length; k++) {
        const a = w[k - 1]!, b = w[k]!, r = { x: Math.min(a[0], b[0]) - 3, y: Math.min(a[1], b[1]) - 3, w: Math.abs(a[0] - b[0]) + 6, h: Math.abs(a[1] - b[1]) + 6 };
        if (near.some((o) => touches(o, r))) return false;
      }
      return true;
    };
    const mid = (i: Item) => (i.kind === "box" && i.shape === "frame" ? i.y + FRAME / 2 : i.y + i.h / 2), size = (r: Rect, down: boolean): Point => (down ? [r.x, r.x + r.w] : [r.y, r.y + r.h]);
    const stepAside = (x: number, low: number, high: number): number => {
      // To the left, if its words have room at its right only there.
      const words = a.text.trim() && !beside ? pillOf(a.text)[0] : 0, end = Math.max(f.x + f.w, t.x + t.w);
      if (words && x + 9 + words > end) x = clamp(end - words - 11, low, high);
      // And not through the name of a part it goes into or comes out of.
      for (const s of walls) {
        if (s.kind !== "section" || s.id === f.id || s.id === t.id || contains(s, t) === contains(s, f)) continue;
        const n = nameRoom(s);
        if (!n.w) continue;
        const free = [n.x + n.w + 9, n.x - 9].filter((c) => c >= low && c <= high).sort((p, q) => Math.abs(p - x) - Math.abs(q - x))[0];
        if (x > n.x - 6 && x < n.x + n.w + 6) x = free ?? x;
      }
      return x;
    };
    for (const down of [true, false]) {
      // In the numbers of the one direction: how far it goes on, and where across.
      const first = size(f, !down), last = size(t, !down);
      const ends: Point | null = last[0] >= first[1] + 6 ? [first[1], last[0]] : first[0] >= last[1] + 6 ? [first[0], last[1]] : null;
      if (!ends) continue;
      const [from, to] = ends, cp = down ? f.x + f.w / 2 : mid(f), cq = down ? t.x + t.w / 2 : mid(t), sp = size(f, down), sq = size(t, down);
      const at = (along: number, across: number): Point => (down ? [across, along] : [along, across]), inset = (s: Point) => Math.min(END, (s[1] - s[0]) / 2), narrow = sp[1] - sp[0] <= sq[1] - sq[0];
      // One that goes straight leaves the outer end of a side to those that turn, if there is room.
      const s: Point = [Math.max(sp[0] + 34, sq[0] + END), Math.min(sp[1] - 34, sq[1] - END)], u: Point = [Math.max(sp[0] + END, sq[0] + 34), Math.min(sp[1] - END, sq[1] - 34)];
      const [low, high] = s[0] <= s[1] && !narrow ? s : u[0] <= u[1] && narrow ? u : [Math.max(sp[0] + inset(sp), sq[0] + inset(sq)), Math.min(sp[1] - inset(sp), sq[1] - inset(sq))];
      if (low <= high) {
        // Into a section through its middle, where what is in it goes on. Otherwise through that of the narrower one.
        const within = (c: number) => c >= low && c <= high, own = t.kind === "section" && within(cq) ? cq : f.kind === "section" && within(cp) ? cp : narrow ? cp : cq, x0 = clamp(own + beside, low, high), x = down ? stepAside(x0, low, high) : x0, way = [at(from, x), at(to, x)];
        if (clear(way)) {
          ways.push({ a, down, way, p: f, q: t, beside });
          break;
        }
      } else if (Math.abs(to - from) <= NEAR && down) {
        const [x1, x2] = narrow ? [cp, clamp(cp, sq[0] + inset(sq), Math.max(sq[1] - inset(sq), sq[0] + inset(sq)))] : [clamp(cq, sp[0] + inset(sp), Math.max(sp[1] - inset(sp), sp[0] + inset(sp))), cq];
        // Two that turn in the same gap and have nothing in common do not lie on one line.
        const a0 = Math.min(x1, x2), b0 = Math.max(x1, x2), middle = (from + to) / 2;
        const turn = ([0, -7, 7].find((o) => !bends.some((b) => Math.abs(b.at - middle - o) < 5 && b.from < b0 + 6 && b.to > a0 - 6 && b.f !== f.id && b.t !== t.id)) ?? 0) + middle;
        const way = [at(from, x1), at(turn, x1), at(turn, x2), at(to, x2)];
        if (clear(way)) {
          bends.push({ at: turn, from: a0, to: b0, f: f.id, t: t.id });
          ways.push({ a, down, way, p: f, q: t, beside });
          break;
        }
      }
    }
  }
  // The words, when it is known where all lines run.
  const said = ways.some((w) => w.a.text.trim()), taken: Rect[] = [];
  const lines = said ? ways.flatMap(({ way }, n) => way.slice(1).map((b, k) => ({ n, r: { x: Math.min(way[k]![0], b[0]) - 2, y: Math.min(way[k]![1], b[1]) - 2, w: Math.abs(way[k]![0] - b[0]) + 4, h: Math.abs(way[k]![1] - b[1]) + 4 } }))) : [];
  ways.forEach(({ a, down, way, p, q, beside }, n) => {
    const s = way[0]!, e = way[way.length - 1]!, middle: Point = [(s[0] + e[0]) / 2, (s[1] + e[1]) / 2], words = !!a.text.trim(), [w, h] = words ? pillOf(a.text) : [0, 0];
    const spot = (x: number, y: number): Rect => ({ x: x - w / 2, y: y - h / 2, w, h });
    let label: Point;
    if (way.length === 4 && Math.abs(way[1]![0] - way[2]![0]) >= w + 20) {
      // On the piece that runs across, away from words that are there.
      const at = (t: number): Point => [way[1]![0] + (way[2]![0] - way[1]![0]) * t, way[1]![1]], room = (w / 2 + 8) / Math.abs(way[1]![0] - way[2]![0]);
      label = [0.5, 0.32, 0.68, 0.2, 0.8].filter((t) => Math.min(t, 1 - t) >= room).map(at).find((p) => !taken.some((t) => touches(t, spot(...p)))) ?? at(0.5);
    } else if (down) {
      // Beside it, and on it where another one is too near.
      const x0 = Math.min(p.x, q.x), x1 = Math.max(p.x + p.w, q.x + q.w);
      const fits = (r: Rect) => r.x >= x0 - 1 && r.x + r.w <= x1 + 1 && !lines.some((l) => l.n !== n && touches(l.r, r)) && !taken.some((t) => touches(t, r)) && !walls.some((w) => w.id !== a.from && w.id !== a.to && w.kind !== "section" && touches(w, r));
      // On a long way also a little higher or lower.
      // There and back have their words at the outer side of each.
      const sides = beside < 0 ? [e[0] - 9 - w / 2, e[0] + 9 + w / 2] : [e[0] + 9 + w / 2, e[0] - 9 - w / 2];
      const long = e[1] - s[1], heights = Math.abs(long) > 44 ? [0.5, 0.3, 0.7] : [0.5];
      label = !words ? [e[0], middle[1]] : heights.flatMap((t) => sides.map((x): Point => [x, s[1] + long * t])).find((p) => fits(spot(...p))) ?? [e[0], middle[1] - 5 * Math.sign(long)];
    } else label = [middle[0] - 4 * Math.sign(e[0] - s[0]), middle[1] + (beside ? Math.sign(beside) * (h / 2 - 4) : 0)];
    label = [cent(label[0]), cent(label[1])];
    if (words) taken.push(spot(...label));
    out.set(a.id, { points: way, label });
  });
  return out;
}
