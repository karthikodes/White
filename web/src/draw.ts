// Draws the board on the canvas. The SVG export in src/draw.rs draws the same shapes.
import { shown, waysToSay } from "./facts.ts";
import { headsOf, isLiteral, isPlain, letters, pathOf, penOf } from "./free.ts";
import { blank, hueOf, ICON, LINE, LOOK, between, iconOf, isIcon, fontSize, insets, isOpen, labelOf, lastLine, lid, nameOf, penWidth, textWidth, title, sidesOf, signsOf, type Face, type Item, type Kind, type Point, type Rect, type Role, type Shape, outer } from "./look.ts";
import { CODE, height, rows, type Row, type Run } from "./rich.ts";
import * as compact from "./draw-snug.ts";
import { PAD as SNUG_PAD, heading, headingBelow, headingSize, headingTag, isFrame, isRow, placeOf } from "./snug.ts";
import { BAR, padding, at as cell, grid, isBars, number, read, rowRect, tint } from "./table.ts";
import { badgeOf, bodyOf, chipInks, faceOf, full, inLine, inWords, inkOn, own, paint, tickInks, wash, type Badge, type Body, type Shadow } from "./paint.ts";
import { isChart, isGrid } from "./chart.ts";
import { drawLayer, isLayer } from "./layers.ts";
import { chart, wearsColor } from "./draw-chart.ts";
import { legends } from "./legend.ts";
import { ARRIVE, GLOW, TICK, arrivals, ease, glows, hasArrived, landing, shownRect, sliding, ticks } from "./motion.ts";
import { isPdf, sharp } from "./sharp.ts";
import { insideOf, levelItems, roomOf, trail, viewAround, wallOf, type Inside } from "./levels.ts";
import { routes, type Route } from "./route.ts";
import { NO, YES, ideas } from "./maybe.ts";
import { nameRows } from "./plot.ts";
import { all, allRoutes, allSums, app, around, contents, has, here, inner, inOrder, isCard, items, opened, ordered, pieceOf, right, routesWith, selection, sourceOf, tell, touches, view } from "./state.ts";

export const canvas = document.querySelector<HTMLCanvasElement>("#board")!;
/** Where everything is drawn: the board, or for a moment a small picture of it. */
export let c = canvas.getContext("2d")!;

/** Drawn on top while the person works: guides, the selection frame, an arrow on its way. */
export const overlay = {
  /** The questions of the form this board follows, by the part they belong to (templates.ts). */
  asks: new Map<string, string>(),
  guides: [] as [Point, Point][],
  marquee: null as Rect | null,
  draft: null as Item | null,
  target: null as string | null,
  /** The row of a table an arrow would end at. */
  row: "",
  /** The way the pointer went while the person shows the agent something. */
  trail: [] as Point[],
  /** What it was found to mean. */
  pointed: [] as string[],
  /** Walking through the board: what is meant now. */
  walk: null as ReadonlySet<string> | null,
  /** The tick or the cross the pointer is on. */
  offer: "",
  /** Which of the dots next to the chosen item the pointer is on, or -1. */
  dot: -1,
  /** The box or the section with numbers in it that the pointer is on. */
  over: "",
  /** No marks around what is selected, to see the board itself. */
  quiet: false,
  /** What is dragged is over a box and would go into it. */
  sinks: false,
};
export const personColor = () => paint.me;

export function resize(): void {
  const d = Math.min(devicePixelRatio || 1, 3);
  canvas.width = Math.round(innerWidth * d);
  canvas.height = Math.round(innerHeight * d);
}

function rounded(x: number, y: number, w: number, h: number, r: number): void {
  c.roundRect(x, y, w, h, Math.max(0, Math.min(r, w / 2, h / 2)));
}

/** How round the corners of an item are. */
const radius = (kind: Kind, shape: Shape, h: number) =>
  kind === "section" ? paint.section.radius : bent !== null && shape === "rounded" ? bent : kind === "box" && shape === "pill" ? h / 2 : kind === "box" && shape === "rectangle" ? 3 : h < 40 ? paint.radius * 0.7 : paint.radius;
/** The corner of a note that is folded over. */
const FOLD = 15;

export function outline(kind: Kind, shape: Shape, r: Rect, inset: number): void {
  const x = r.x + inset, y = r.y + inset, w = Math.max(1, r.w - 2 * inset), h = Math.max(1, r.h - 2 * inset);
  c.beginPath();
  if (kind === "note") {
    // A leaf of paper with one corner folded.
    const f = Math.max(0, Math.min(FOLD - inset * 0.6, w / 2, h / 2));
    c.moveTo(x, y);
    c.lineTo(x + w, y);
    c.lineTo(x + w, y + h - f);
    c.lineTo(x + w - f, y + h);
    c.lineTo(x, y + h);
    c.closePath();
  } else if (kind === "image") rounded(x, y, w, h, 2 - inset);
  else if (kind === "box" && shape === "ellipse") c.ellipse(x + w / 2, y + h / 2, w / 2, h / 2, 0, 0, 7);
  else if (kind === "box" && shape === "diamond") {
    const a = r.w / 2, b = r.h / 2, more = inset * Math.hypot(a, b);
    const a2 = Math.max(1, a - more / b), b2 = Math.max(1, b - more / a), cx = r.x + a, cy = r.y + b;
    c.moveTo(cx, cy - b2);
    c.lineTo(cx + a2, cy);
    c.lineTo(cx, cy + b2);
    c.lineTo(cx - a2, cy);
    c.closePath();
  } else if (kind === "box" && shape === "cylinder") {
    const l = lid(r);
    c.ellipse(x + w / 2, y + l, w / 2, l, 0, Math.PI, 0);
    c.ellipse(x + w / 2, y + h - l, w / 2, l, 0, 0, Math.PI);
    c.closePath();
  } else rounded(x, y, w, h, Math.max(1, radius(kind, shape, r.h) - inset));
}

// Lines by hand, for the notebook. src/draw.rs wobbles in the same way.

/** A number between -1 and 1 that is always the same for the same place. */
function chance(seed: number, k: number): number {
  const v = Math.sin(seed * 12.9898 + k * 78.233) * 43758.5453;
  return (v - Math.floor(v)) * 2 - 1;
}
const seedOf = (id: string) => [...new TextEncoder().encode(id)].reduce((a, b) => (a * 31 + b) % 9973, 7);
/** Walks along some points and strays a little to both sides. Ends stay where they are, unless it comes round again. */
function byHand(points: Point[], closed: boolean, seed: number, much: number): Path2D {
  const all: [number, number, number][] = [];
  let long = 0;
  for (let k = 1; k < points.length; k++) {
    const p = points[k - 1]!, q = points[k]!, l = Math.hypot(q[0] - p[0], q[1] - p[1]), steps = Math.max(1, Math.ceil(l / 8));
    for (let n = 0; n < steps; n++) all.push([p[0] + ((q[0] - p[0]) * n) / steps, p[1] + ((q[1] - p[1]) * n) / steps, long + (l * n) / steps]);
    long += l;
  }
  all.push([...points[points.length - 1]!, long]);
  const turns = Math.max(2, Math.round(long / 19));
  const stray = (at: number, which: number) => {
    const v = (at / Math.max(0.01, long)) * turns, k = Math.floor(v), t = (v - k) * (v - k) * (3 - 2 * (v - k));
    const of = (k: number) => (closed ? chance(seed + which, k % turns) : k <= 0 || k >= turns ? 0 : chance(seed + which, k));
    return (of(k) * (1 - t) + of(k + 1) * t) * much;
  };
  const path = new Path2D();
  all.forEach(([x, y, at], k) => (k ? path.lineTo(x + stray(at, 0), y + stray(at, 50)) : path.moveTo(x + stray(at, 0), y + stray(at, 50))));
  if (closed) path.closePath();
  return path;
}
/** The outline as points, to be drawn by hand. */
function corners_(kind: Kind, shape: Shape, w: number, h: number): Point[] {
  const p: Point[] = [], arc = (cx: number, cy: number, a: number, b: number, from: number, to: number, steps: number) => {
    for (let k = 0; k <= steps; k++) {
      const t = ((from + ((to - from) * k) / steps) * Math.PI) / 180;
      p.push([cx + a * Math.cos(t), cy + b * Math.sin(t)]);
    }
  };
  if (kind === "note") p.push([0, 0], [w, 0], [w, h - FOLD], [w - FOLD, h], [0, h]);
  else if (kind === "box" && shape === "ellipse") arc(w / 2, h / 2, w / 2, h / 2, -90, 264, 44);
  else if (kind === "box" && shape === "diamond") p.push([w / 2, 0], [w, h / 2], [w / 2, h], [0, h / 2]);
  else if (kind === "box" && shape === "cylinder") {
    const l = lid({ x: 0, y: 0, w, h });
    arc(w / 2, l, w / 2, l, 180, 360, 14);
    arc(w / 2, h - l, w / 2, l, 0, 180, 14);
  } else {
    const r = Math.min(radius(kind, shape, h), w / 2, h / 2), steps = r > 12 ? 7 : 3;
    arc(w - r, r, r, r, -90, 0, steps);
    arc(w - r, h - r, r, r, 0, 90, steps);
    arc(r, h - r, r, r, 90, 180, steps);
    arc(r, r, r, r, 180, 270, steps);
  }
  return [...p, p[0]!];
}
/** Short strokes to the lower right of a box, instead of a shadow. */
function hatch(kind: Kind, shape: Shape, w: number, h: number): Path2D {
  const path = new Path2D(), cut = kind === "note" ? FOLD : 0;
  if (kind === "box" && shape !== "rounded" && shape !== "rectangle") return path;
  for (let x = 9; x < w - 1 - cut; x += 8.97) path.moveTo(x - 2, h + 6.6), path.lineTo(x + 4.2, h + 1);
  for (let y = 10; y < h + 4 - cut; y += 8.07) path.moveTo(w + 1, y + 2), path.lineTo(w + 6.6, y - 3);
  return path;
}
/** Made once for every size, from the corner of the item. */
const penned = new Map<string, { edge: Path2D; under: Path2D }>();
function pen(kind: Kind, shape: Shape, w: number, h: number, id: string): { edge: Path2D; under: Path2D } {
  const key = `${kind}|${shape}|${w}|${h}|${id}|${bent}`;
  let p = penned.get(key);
  if (!p) {
    if (penned.size > 3000) penned.clear();
    p = { edge: byHand(corners_(kind, shape, w, h), true, seedOf(id), kind === "section" ? 1.2 : 1), under: hatch(kind, shape, w, h) };
    penned.set(key, p);
  }
  return p;
}

const plate = (i: Item, r: Rect, b: Body) => drawLayer(i, r, b, { c, zoom: view.zoom, byHand: paint.drawn ? (points, part) => byHand(points, true, seedOf(i.id) + part, 0.8) : null });

const broken = new WeakMap<Item, { key: string; rows: Row[]; high: number }>();
export function rowsOf(i: Item, room: number): { rows: Row[]; high: number } {
  const key = `${room}|${i.snug}|${i.shape}|${i.size}|${i.letters}|${i.kind}|${i.font}|${shown(i)}`;
  const old = broken.get(i);
  if (old?.key === key) return old;
  const made = rows(i, room), all = { key, rows: made, high: height(made) };
  broken.set(i, all);
  return all;
}

/** Fonts are only loaded when the look or the board uses them. */
const asked = new Set<Face>();
export function need(f: Face): Face {
  if (!asked.has(f)) {
    asked.add(f);
    void document.fonts.load(f.css(16)).then(() => tell("paint"));
  }
  return f;
}

/** Where the words of an item start, from the left and from the top. */
export function wordsAt(i: Item, r: Rect, high: number, top?: number): Point {
  const [side, above, below] = insets(i, r);
  return [r.x + side, top ?? r.y + above + Math.max(0, (r.h - above - below - high) / 2)];
}
const centred = (i: Item): boolean | "right" => (i.align ? (i.align === "right" ? "right" : i.align === "center") : i.kind === "box");
/** The colours for words: the name or running words, what stands under a name, and whether links can be blue there. */
/** Only the line around letters is drawn now. */
let halo = false;
export interface Inks {
  first: string;
  second: string;
  plate: boolean;
  /** Bold words among quiet ones. */
  strong?: string;
}
export const mainInks = (): Inks => ({ first: paint.text, second: paint.second, plate: true });
function words(i: Item, r: Rect, inks: Inks): void {
  if (!i.text || app.editing === i.id) return;
  const room = r.w - 2 * insets(i, r)[0], { rows, high } = rowsOf(i, room), [left, start] = wordsAt(i, r, high), centre = centred(i);
  for (const row of rows) writeRow(i, row, left, start + row.y, room, centre, inks);
}
/** Lines are broken with the letters of one look, so in another they are measured again, and made smaller if they would not fit. */
export function writeRow(i: Pick<Item, "font" | "color" | "snug"> & { hue?: string }, row: Row, left: number, y: number, room: number, centre: boolean | "right", inks: Inks): void {
  const l = row.size * LINE, color = row.role === "under" ? inks.second : row.role === "head" ? paint.head : row.role === "hurts" ? paint.coral : inks.first;
  if (row.size * view.zoom < 4) {
    // Too small to read: a bar for each line keeps the shape of the text.
    const alpha = c.globalAlpha;
    c.globalAlpha = alpha * 0.35;
    c.fillStyle = color;
    c.fillRect(row.listed || !centre ? left + row.indent : centre === "right" ? left + room - Math.min(room, row.w) : left + (room - Math.min(room, row.w)) / 2, y + row.size * 0.45, Math.min(row.w, Math.max(room, 1)), row.size * 0.42);
    c.globalAlpha = alpha;
    return;
  }
  const own = faceOf(i.font, row.role, false);
  y += own[2] * row.size;
  // In the look lines are broken with, everything stands where it was measured.
  const same = own[1] === 1 && i.font === "plain" ? null : 0;
  const runs = row.runs.map((run) => {
    const m = run.mark, [f, scale] = faceOf(m.code ? "code" : i.font, row.role, m.bold), size = row.size * scale * (m.code ? CODE : 1);
    let w = run.w;
    if (same !== null || row.role === "label") {
      w = 0;
      for (const l of run.text) w += f.wide(l);
      w *= size;
    }
    return { run, f, size, w };
  });
  const all = runs.reduce((a, r) => a + r.w, 0), squeeze = Math.min(1, Math.max(20, room - row.indent) / Math.max(1, all));
  if (squeeze < 0.995) for (const r of runs) [r.size, r.w] = [r.size * squeeze, r.w * squeeze];
  let x = row.listed || !centre ? left + row.indent : centre === "right" ? left + room - all * squeeze : left + (room - all * squeeze) / 2;
  const base = (f: Face, size: number) => y + (l - (f.up + f.down) * size) / 2 + f.up * size;
  c.fillStyle = color;
  c.textAlign = "left";
  if (row.lead === "dot") {
    c.beginPath();
    c.arc(x - row.size * 0.75, y + l * 0.52, row.size * 0.16, 0, 7);
    c.fill();
  } else if (typeof row.lead === "boolean") {
    const b = row.size * 0.86, bx = x - row.size * 1.25, by = y + (l - b) / 2, [back, tick] = tickInks();
    c.beginPath();
    c.roundRect(bx, by, b, b, b * 0.26);
    c.strokeStyle = row.lead ? back : color;
    c.lineWidth = 1.4;
    if (row.lead) {
      c.fillStyle = back;
      c.fill();
    }
    c.stroke();
    if (row.lead) {
      c.beginPath();
      c.moveTo(bx + b * 0.24, by + b * 0.52);
      c.lineTo(bx + b * 0.44, by + b * 0.74);
      c.lineTo(bx + b * 0.78, by + b * 0.3);
      c.strokeStyle = tick;
      c.lineWidth = 1.8;
      c.lineCap = c.lineJoin = "round";
      c.stroke();
    }
  } else if (row.lead) {
    const size = row.size * own[1];
    c.font = need(own[0]).css(size);
    c.textAlign = "right";
    c.fillText(row.lead, x - row.size * 0.32, base(own[0], size));
    c.textAlign = "left";
  }
  for (const { run, f, size, w } of runs) {
    const m = run.mark, foot = base(f, size);
    let ink = i.snug && m.bold && inks.strong && row.role !== "under" ? inks.strong : color;
    const block = (color: string, alpha: number) => {
      const before = c.globalAlpha;
      c.globalAlpha = before * alpha;
      c.fillStyle = color;
      c.beginPath();
      c.roundRect(x - 2, y + l * 0.06, w + 4, l * 0.9, 4);
      c.fill();
      c.globalAlpha = before;
    };
    if (m.high) {
      // On something yellow it has to be another colour.
      block(full(hueOf(i) === "yellow" ? "orange" : "yellow"), 1);
      ink = paint.full.text;
    } else if (m.code) block(color, 0.1);
    else if (m.link && inks.plate) ink = inWords("blue");
    if (isIcon(run.text[0]!)) {
      // Icons between the words are runs of their own.
      [...run.text].forEach((t, k) => icon(iconOf(t), x + size * ICON * (k + 0.5), y + l / 2, size * 1.08, ink));
    } else {
      c.fillStyle = ink;
      c.font = need(f).css(size);
      if (halo) c.strokeText(run.text, x, foot);
      else c.fillText(run.text, x, foot);
      const thick = Math.max(1, size * 0.075);
      if (m.link) c.fillRect(x, foot + size * 0.14 - thick / 2, w, thick);
      if (m.strike) c.fillRect(x, foot - size * 0.28 - thick / 2, w, thick);
    }
    x += w;
  }
}
/** One line of small words that are not an item. `y` is its middle. Says how wide they are. */
function small(text: string, x: number, y: number, size: number, role: Role, color: string, centre = false): number {
  const [f, scale] = faceOf("plain", role, false), s = size * scale;
  let w = 0;
  for (const l of text) w += f.wide(l);
  c.font = need(f).css(s);
  c.fillStyle = color;
  c.textAlign = "left";
  c.fillText(text, centre ? x - (w * s) / 2 : x, y - ((f.up + f.down) * s) / 2 + f.up * s);
  return w * s;
}

/** What lies under a spot in the words of an item: the row, and the piece of text. */
export function wordsUnder(i: Item, x: number, y: number): { row: Row; run: Run | null; lead: boolean } | null {
  if (i.kind === "table") return null;
  if (i.kind === "section" || i.kind === "arrow" || i.kind === "pen" || i.kind === "image" || !i.text) return null;
  const sides = sidesOf(i), { rows, high } = rowsOf(i, placeOf(i, i, 0, sides).room), at = placeOf(i, i, high, sides);
  const row = rows.find((r) => y >= at.y + r.y && y < at.y + r.y + r.size * LINE);
  if (!row) return null;
  const from = row.listed || at.align === "left" ? at.x + row.indent : at.align === "right" ? at.x + at.room - row.w : at.x + (at.room - row.w) / 2;
  return { row, run: row.runs.find((r) => x >= from + r.x - 1 && x <= from + r.x + r.w + 1) ?? null, lead: typeof row.lead === "boolean" && x > from - row.size * 1.6 && x < from - row.size * 0.1 };
}

/** One of the icons, `size` wide around a spot. */
export function icon(d: string, x: number, y: number, size: number, color: string): void {
  c.save();
  c.translate(x - size / 2, y - size / 2);
  c.scale(size / 24, size / 24);
  c.strokeStyle = color;
  c.lineWidth = 2;
  c.lineCap = c.lineJoin = "round";
  c.stroke(glyph(d));
  c.restore();
}
const glyphs = new Map<string, Path2D>();
const glyph = (d: string) => glyphs.get(d) ?? glyphs.set(d, new Path2D(d)).get(d)!;

/** The signs in the round badges of an item. In a row they stand in its disc. */
const signs = (i: Item): string[] => (isRow(i) || isFrame(i) ? [] : signsOf(i));
function badgeAt(i: Item, r: Rect): Point {
  if (i.kind === "box" && i.shape === "ellipse") return [r.x + r.w * 0.13, r.y + r.h * 0.13];
  if (i.kind === "box" && i.shape === "diamond") return [r.x + r.w * 0.22, r.y + r.h * 0.22];
  if (i.kind === "box" && i.shape === "cylinder") return [r.x + 4, r.y + lid(r)];
  if (i.kind === "text") return [r.x - 24, r.y + fontSize(i.kind, i.size) * 0.62];
  // The name stands at the left.
  if (i.kind === "section") return [r.x + r.w - 22, r.y];
  return [r.x + 3, r.y + 3];
}
/** A round badge, 32 across at its usual size. */
export function badge(i: Item, sign: string, x: number, y: number, size: number, b: Badge): void {
  if (view.zoom < 0.12) return;
  const k = size / 32;
  // A task that was just finished gets its tick, drawn by hand and with a small jump.
  const since = ticks.get(i.id), part = since === undefined || sign !== LOOK.done ? 1 : Math.min(1, Math.max(0, (performance.now() - since) / TICK));
  const jump = part < 1 ? 1 + 0.45 * Math.sin(part * Math.PI) : 1;
  if (b.shadow[3] && view.zoom > 0.4) under([b.shadow], x - 16 * k, y - 16 * k, 32 * k, 32 * k, "badge", "ellipse");
  c.beginPath();
  c.arc(x, y, 16 * k * jump, 0, 7);
  c.fillStyle = b.back;
  c.fill();
  if (b.ring) {
    c.strokeStyle = b.ring;
    c.lineWidth = paint.drawn ? 1.7 : 1.5;
    c.stroke();
  }
  if (view.zoom < 0.25) return;
  if (part < 1) c.setLineDash([26 * part, 60]);
  icon(sign, x, y, 17 * k * jump, b.ink);
  c.setLineDash([]);
}
function badges(i: Item, r: Rect): void {
  const list = signs(i);
  if (!list.length) return;
  const [x, y] = badgeAt(i, r), size = i.kind === "text" ? 26 : 32, b = badgeOf(i);
  // Several stand beside each other, those of a section to the left of the corner.
  list.forEach((sign, k) => badge(i, sign, x + k * size * (i.kind === "section" ? -0.86 : 0.86), y, size, b));
}

/** Shadows are drawn once for each size and kept as small pictures. One lies beside a body that lets light through, not under it. */
const shades = new Map<string, HTMLCanvasElement>();
function under(list: Shadow[], x: number, y: number, w: number, h: number, kind: Kind | "badge", shape: Shape): void {
  const m = 44, key = `${kind}|${shape}|${Math.round(w)}|${Math.round(h)}|${list.map((s) => s.join()).join()}`;
  let s = shades.get(key);
  if (!s) {
    if (shades.size > 400) shades.clear();
    s = document.createElement("canvas");
    s.width = Math.ceil(w + 2 * m);
    s.height = Math.ceil(h + 2 * m);
    const main = c, as: Kind = kind === "badge" ? "box" : kind;
    c = s.getContext("2d")!;
    for (const [down, blur, spread, color] of list) {
      // The shape itself is drawn far outside, so only its shadow is seen.
      c.shadowColor = color;
      c.shadowBlur = blur;
      c.shadowOffsetX = 9000;
      c.shadowOffsetY = down;
      outline(as, shape, { x: m - 9000, y: m, w, h }, -spread);
      c.fill();
    }
    c.shadowColor = "transparent";
    c.globalCompositeOperation = "destination-out";
    outline(as, shape, { x: m, y: m, w, h }, 0.4);
    c.fill();
    c = main;
    shades.set(key, s);
  }
  c.drawImage(s, x - m, y - m);
}

/** Something with a body: what lies under it, the body itself, the light on it, its edge. The same as in src/draw.rs. */
export function body(kind: Kind, shape: Shape, r: Rect, b: Body, id: string): void {
  // What cannot be seen from far away is not drawn there: it would cost time with a thousand items.
  const z = view.zoom, rich = z > 0.4;
  if (paint.drawn && rich) {
    const p = pen(kind, shape, r.w, r.h, id), alpha = c.globalAlpha;
    c.save();
    c.translate(r.x, r.y);
    if (b.top && !b.dash) {
      c.strokeStyle = paint.text;
      c.lineWidth = 1.1;
      c.globalAlpha = alpha * 0.5;
      c.stroke(p.under);
      c.globalAlpha = alpha;
    }
    if (b.top) {
      c.fillStyle = b.top;
      c.fill(p.edge);
    }
    c.strokeStyle = b.edge;
    c.lineWidth = b.width;
    c.lineJoin = "round";
    if (b.dash) c.setLineDash([6, 5]);
    c.stroke(p.edge);
    c.restore();
  } else {
    if (rich && b.shadow.length) under(b.shadow, r.x, r.y, r.w, r.h, kind, shape);
    if (b.top) {
      if (rich && b.top !== b.low) {
        const a = (paint.angle * Math.PI) / 180, sin = Math.sin(a), cos = Math.cos(a), half = (r.w * Math.abs(sin) + r.h * Math.abs(cos)) / 2, cx = r.x + r.w / 2, cy = r.y + r.h / 2;
        const g = c.createLinearGradient(cx - sin * half, cy + cos * half, cx + sin * half, cy - cos * half);
        g.addColorStop(0, b.top);
        g.addColorStop(1, b.low);
        c.fillStyle = g;
      } else c.fillStyle = b.top;
      outline(kind, shape, r, 0);
      c.fill();
    }
    if (rich && b.light && Math.min(r.w, r.h) > 6 && (kind !== "box" || shape === "rounded" || shape === "rectangle" || shape === "pill")) {
      const q = Math.min(radius(kind, shape, r.h), r.w / 2, r.h / 2);
      c.beginPath();
      c.moveTo(r.x + 1.5, r.y + q);
      c.arcTo(r.x + 1.5, r.y + 1.5, r.x + q, r.y + 1.5, q - 1.5);
      c.arcTo(r.x + r.w - 1.5, r.y + 1.5, r.x + r.w - 1.5, r.y + q, q - 1.5);
      c.strokeStyle = b.light;
      c.lineWidth = 1;
      c.stroke();
    }
    if (z > 0.15) {
      outline(kind, shape, r, b.width / 2);
      c.strokeStyle = b.edge;
      c.lineWidth = b.width;
      if (b.dash) c.setLineDash([4.5, 3.5]);
      c.stroke();
      c.setLineDash([]);
    }
  }
  if (z < 0.2 || (kind !== "note" && shape !== "cylinder")) return;
  const alpha = c.globalAlpha, i = b.width / 2;
  c.beginPath();
  if (kind === "note") {
    c.moveTo(r.x + r.w - i, r.y + r.h - FOLD);
    c.lineTo(r.x + r.w - FOLD, r.y + r.h - FOLD);
    c.lineTo(r.x + r.w - FOLD, r.y + r.h - i);
  } else c.ellipse(r.x + r.w / 2, r.y + lid(r), r.w / 2 - i, lid(r), 0, 0, Math.PI);
  c.strokeStyle = paint.drawn || paint.dark ? b.edge : paint.section.edge;
  c.lineWidth = b.width;
  c.globalAlpha = alpha * 0.8;
  c.stroke();
  c.globalAlpha = alpha;
}

function picture(i: Item, r: Rect): void {
  const img = sharp(i.src, r.w * view.zoom * devicePixelRatio), page = isPdf(i.src);
  if (page) c.fillStyle = "#fff", c.fillRect(r.x, r.y, r.w, r.h);
  if (img) c.drawImage(img, r.x, r.y, r.w, r.h);
  if (img && !page) return;
  // A page is white, so it needs an edge. A picture that is missing shows where it was.
  outline("image", "rectangle", r, 1);
  c.strokeStyle = img === false ? paint.line : paint.between;
  c.lineWidth = img === false ? 1.5 : 1 / view.zoom;
  if (img === false) c.setLineDash([6, 5]);
  c.stroke();
  c.setLineDash([]);
}

/** A table: its name as a heading, thin lines between the rows, the first cells bold. As bars, the second column is drawn as
 * boxes as long as their numbers. The same as in src/draw.rs. */
function table(i: Item, r: Rect): void {
  const writing = app.editing === i.id, plain: Inks = { first: paint.text, second: paint.second, plate: true };
  // From far away the name is written larger, and there is no room beside it then.
  const title = (name: Row[], first: string) => {
    if (!(writing && cell.row < 0) && name.length && grown(i, name.map((l) => l.runs.map((t) => t.text).join("")).join(" "), r.x, r.y + 21.3, r.w, r.h, first)) return;
    if (!(writing && cell.row < 0)) for (const row of name) writeRow(i, row, r.x, r.y + row.y, r.w, false, { ...plain, first });
    compact.beside(i, name, r);
  };
  if (isChart(i)) {
    // One series takes the colour of the item, otherwise its name does.
    title(nameRows(i, read(i.text).name), hueOf(i) === "ink" || wearsColor(i) ? paint.text : inWords(hueOf(i)));
    return chart(c, i, r, view.zoom);
  }
  const g = grid(i), near = view.zoom > 0.2, all = read(i.text).rows;
  title(g.name, hueOf(i) === "ink" ? paint.text : inWords(hueOf(i)));
  if (g.wise) return compact.table(i, r, g, g.wise);
  if (isBars(i)) {
    const high = fontSize(i.kind, i.size) * BAR[0], most = Math.max(1e-9, ...all.map((row) => number(row[1] ?? ""))), room = r.w - g.xs[1]!;
    all.forEach((row, n) => {
      const top = r.y + g.ys[n]!, tall = g.ys[n + 1]! - g.ys[n]!, [label, cells] = g.cells[n]!, mark = g.tints[n]![0], hides = (k: number) => writing && cell.row === n && cell.column === k;
      if (!hides(0)) for (const l of label!) writeRow(i, l, r.x + 2, top + (tall - height(label!)) / 2 + l.y, g.xs[1]! - 14, false, { ...plain, first: paint.label });
      if (!cells) return;
      const aim = tint(row[1]!)[1] === "aim" || mark === "aim", bar = { x: r.x + g.xs[1]!, y: top + (tall - high) / 2, w: Math.max(6, (room * number(row[1]!)) / most), h: high };
      const b = bodyOf({ kind: "box", style: "outline", state: aim ? "later" : null, color: mark && mark !== "aim" && mark !== "hurts" ? mark : "ink", meaning: mark === "hurts" ? "pain" : null, done: null });
      body("box", "rounded", bar, b, `${i.id}-${n}`);
      if (hides(1)) return;
      for (const l of cells) {
        const inside = l.w + 20 <= bar.w;
        writeRow(i, l, inside ? bar.x : bar.x + bar.w + 9, top + (tall - height(cells)) / 2 + l.y, inside ? bar.w : l.w * 1.2, inside, { ...plain, first: inside ? b.text : paint.text });
      }
    });
    return;
  }
  g.tints.forEach((row, n) => row.forEach((t, k) => {
    if (!t || t === "aim" || t === "hurts") return;
    c.fillStyle = wash(t);
    c.fillRect(r.x + g.xs[k]!, r.y + g.ys[n]!, g.xs[k + 1]! - g.xs[k]!, g.ys[n + 1]! - g.ys[n]!);
  }));
  if (near) {
    c.beginPath();
    for (const y of g.ys.slice(2)) c.moveTo(r.x, r.y + y), c.lineTo(r.x + r.w, r.y + y);
    c.strokeStyle = paint.between;
    c.lineWidth = 1;
    c.stroke();
    c.save();
    c.translate(r.x, r.y + g.ys[1]!);
    c.strokeStyle = paint.under_head;
    c.lineWidth = paint.drawn ? 2 : 1.5;
    c.stroke(paint.drawn ? line(i.id, r.w) : straight(r.w));
    c.restore();
  }
  const PAD = padding(i, false);
  g.cells.forEach((row, n) => row.forEach((words, k) => {
    if (writing && cell.row === n && cell.column === k) return;
    // The colour of one cell is that of its words.
    const own = n && k ? tint(all[n]![k]!)[1] : null, color = own && own !== "aim" && own !== "hurts" ? inWords(own) : paint.text;
    for (const l of words) {
      const room = g.xs[k + 1]! - g.xs[k]! - 2 * PAD[0], side = l.listed ? "left" : g.sides[n]![k]!;
      writeRow(i, l, r.x + g.xs[k]! + PAD[0] + (side === "right" ? room - l.w : 0), r.y + g.ys[n]! + PAD[1] + l.y, room, side === "center", { ...plain, first: color });
    }
  }));
}
const straight = (w: number) => new Path2D(`M0 0H${w}`);
const lines = new Map<string, Path2D>();
function line(id: string, w: number): Path2D {
  const key = `${id}|${w}`, old = lines.get(key) ?? byHand([[0, 0], [w, 0]], false, seedOf(id), 0.8);
  if (lines.size > 200) lines.clear();
  lines.set(key, old);
  return old;
}

/** No name of a section, a table or an open box is smaller than this on the screen, as long as there is room for it. */
const READ = 12;
/** A name as large as one can still read it, growing upwards from where it stands. False if it is large enough as it is. */
function grown(i: Item, words: string, x: number, base: number, room: number, high: number, color: string): boolean {
  const z = view.zoom, size = READ / z;
  if (fontSize("section", i.kind === "section" || i.kind === "table" ? i.size : "m") >= size || room * z < 40 || high * z < 14) return false;
  const [f, k] = faceOf(i.font, "heading", false);
  c.font = f.css(size * k);
  c.textAlign = "left";
  c.fillStyle = color;
  let t = words.replaceAll("\n", " ");
  while (t.length > 1 && c.measureText(t).width > room) t = `${t.slice(0, -2).trimEnd()}\u2026`;
  c.fillText(t, x, base);
  return true;
}
/** Where the name of a section is on the board now, for whoever wants to press it. */
export function nameBox(i: Item): Rect {
  const t = title(i), size = READ / view.zoom;
  if (i.snug) return t;
  if (fontSize("section", i.size) >= size || i.w * view.zoom < 40) return t;
  return { x: i.x + 4, y: i.y - 14 - size, w: Math.min(i.w - 8, textWidth(i.text, size, "heading")), h: size + 12 };
}
/** What an empty part of a form is for, pale, until something stands in it. It is not on the board and in no picture of it. */
function purpose(i: Item, r: Rect): void {
  const q = overlay.asks.get(i.id);
  if (!q || view.zoom < 0.3 || r.w < 120 || r.h < 60 || contents(i).length) return;
  const words = { ...blank("ask", "text"), text: q } as Item, room = r.w - 40;
  let y = r.y + 20;
  c.save();
  const { rows, high } = rowsOf(words, room);
  if (high <= r.h - 28) for (const row of rows) writeRow(words, row, r.x + 20, y + row.y, room, false, { first: paint.second, second: paint.second, plate: true });
  c.restore();
}
function section(i: Item, r: Rect): void {
  purpose(i, r);
  if (i.snug) return compact.section(i, r);
  const f = paint.section, line = penOf(i.line), color = line ? own(line.color, true) : i.line ? "#00000000" : hueOf(i) === "ink" ? f.edge : inLine(hueOf(i)).slice(0, 7) + (paint.drawn ? "" : "A6");
  if (i.style !== "bare") {
    const byPen = paint.drawn && view.zoom > 0.25;
    c.save();
    if (byPen) c.translate(r.x, r.y);
    else outline("section", i.shape, r, (line?.width ?? f.width) / 2);
    if (i.fill ? i.fill !== "none" : f.fill) {
      c.fillStyle = i.fill ? own(i.fill, false) : f.fill;
      c.fill();
    }
    if (i.style === "dashed" || i.state === "later" || line?.dash.length) c.setLineDash([6, 5]);
    c.strokeStyle = color;
    c.lineWidth = Math.max(line?.width ?? f.width, 0.7 / view.zoom);
    if (byPen) c.stroke(pen("section", i.shape, r.w, r.h, i.id).edge);
    else c.stroke();
    c.restore();
  }
  if (app.editing === i.id || !i.text.trim()) return;
  const name = hueOf(i) === "ink" ? paint.text : inWords(hueOf(i)), top = r.y - (i.y - title(i).y);
  // A sum may stand at the end of that line.
  const sum = totalAt(i, r), room = sum && sum.y < r.y - 12 && view.zoom >= 0.2 ? sum.x - r.x - 16 : r.w - 8;
  if (grown(i, i.text, r.x + 4, r.y - Math.max(14.7, (READ / view.zoom) * 0.32), room, r.h, name)) return;
  for (const row of rowsOf(i, Math.max(60, r.w - 8)).rows) writeRow(i, row, r.x + 4, top + row.y, Math.max(76, r.w), false, { first: name, second: name, plate: true });
}

/** Sets the pen as an item says it. False when there is no line. */
function penFor(line: string): boolean {
  const p = penOf(line);
  if (!p) return false;
  c.strokeStyle = own(p.color, true);
  c.lineWidth = p.width;
  c.setLineDash(p.dash);
  c.lineCap = p.round ? "round" : "butt";
  c.lineJoin = p.round ? "round" : "miter";
  return true;
}
/** Painted as it says itself: no shadow, no line by hand, nothing of the look but the colours that belong to it. As in src/draw.rs. */
function plainly(i: Item, r: Rect): void {
  const filled = i.fill && i.fill !== "none";
  c.save();
  if (filled) c.fillStyle = own(i.fill, false);
  if (i.kind === "pen") {
    const way = pathOf(i, r);
    if (filled) c.fill(way);
    if (penFor(i.line)) c.stroke(way);
    c.fillStyle = c.strokeStyle;
    for (const [a, b, d] of headsOf(i, r)) c.beginPath(), c.moveTo(...a!), c.lineTo(...b!), c.lineTo(...d!), c.fill();
    return c.restore();
  }
  if (i.kind === "box" && (i.shape === "rounded" || i.shape === "rectangle")) {
    c.beginPath();
    rounded(r.x, r.y, r.w, r.h, i.round ?? (i.shape === "rectangle" ? 0 : radius(i.kind, i.shape, r.h)));
  } else outline(i.kind, i.shape, r, 0);
  if (filled) c.fill();
  if (penFor(i.line)) c.stroke();
  c.restore();
}
/** Words on a colour of somebody's own are light or dark, whichever can be read. */
const wordsOn = (i: Item) => (hueOf(i) !== "ink" ? own(hueOf(i), true) : i.fill.startsWith("#") ? inkOn(i.fill.slice(0, 7)) : ["", "none", "ink"].includes(i.fill) ? paint.text : paint.full.text);
/** Corners as round as somebody wants them. */
let bent: number | null = null;
function thing(i: Item, r: Rect): void {
  if (i.kind === "drawing") return;
  const was = c.globalAlpha;
  bent = i.kind === "box" ? i.round : null;
  c.globalAlpha = was * i.opacity;
  upright(i, r);
  c.globalAlpha = was;
  bent = null;
}
function upright(i: Item, r: Rect): void {
  const alpha = c.globalAlpha;
  if (i.done) c.globalAlpha = alpha * 0.6;
  const n = inner.get(i.id);
  if (opened.has(i.id)) wall(i, r);
  else if (n) closed(i, r, n);
  else front(i, r);
  c.globalAlpha = alpha;
  often(i, r);
  if (opened.has(i.id) || i.kind === "section") total(i, r);
  badges(i, r);
}
/** More than fits is said in words. The edge only helps to see it. */
const isOver = (i: Item) => !!allSums().get(i.id)?.some((s) => s.over);
/** How wide words are in a sign. */
const wideInSign = (words: string) => { const [f, k] = faceOf("plain", "name", false); return [...words].reduce((n, l) => n + f.wide(l), 0) * 12.5 * k; };
interface Sign extends Rect { words: string }
/**
 * What the numbers in a section or an open box come to: on the line of its name, at the right end of the frame. If both do not fit there, on
 * the frame below the name. As in src/draw.rs. `whole`: all of it, for whoever points there.
 */
function totalAt(i: Item, r: Rect, whole = false): Sign | null {
  const sums = allSums().get(i.id);
  if (!sums) return null;
  if (i.snug && i.kind === "section" && !opened.has(i.id) && !whole) {
    // One number needs no name: it is that of the numbers below it. And of one alone there is no sum.
    const sum = sums.filter((s) => !s.once);
    if (!sum.length) return null;
    const ways = waysToSay(sum), t = title({ ...i, x: r.x, y: r.y, w: r.w }), size = headingSize(i), room = r.w - 2 * SNUG_PAD - 8 - headingTag(i), wide = (w: string) => textWidth(w, size, "name");
    // What stands small beside the name comes first, unless the numbers are those of the part itself.
    const at = { ...i, ...r }, quiet = heading(i)[1], beside = !quiet || headingBelow(at) ? 0 : textWidth(quiet, 13.5, "words") + 8;
    const words = ways.slice(sum.length === 1 && !Object.keys(i.facts ?? {}).length ? 3 : 0).find((w) => wide(w) + t.w + beside + 14 <= room) ?? (beside || i.tag ? "" : ways[ways.length - 1]!), w = Math.min(wide(words), room);
    return { words, x: r.x + r.w - SNUG_PAD - 4 - w - headingTag(i), y: t.y, w, h: t.h };
  }
  const sum = sums;
  const all = waysToSay(sum), ways = (whole ? all.slice(0, 1) : all.slice(sum.length > 2 ? 1 : 0)).map((words) => ({ words, w: wideInSign(words) + 20 }));
  const open = opened.has(i.id), sign = open ? 0 : signs(i).length, right = r.x + r.w, at = (x: number, y: number, s: { words: string; w: number }): Sign => ({ ...s, x, y, h: 22 });
  const taken = 14 + (i.times > 1 ? 15 + 7.8 * `\u00d7${i.times}`.length + 6 : 0) + (sign && 8 + 27.5 * sign);
  const [line, name, end] = open ? [r.y + 27, 26 + textWidth(i.text.split("\n", 1)[0]!, fontSize("section", "m"), "heading"), right - 26] : [...lastLine({ ...i, x: r.x, y: r.y, w: r.w }), right - (sign ? taken : 14)] as const;
  if (name > 0) {
    const w = ways.find((w) => end - w.w >= r.x + name + 14);
    if (w) return at(end - w.w, line - 11, w);
  }
  const w = ways.find((w) => w.w <= r.w - taken - 14) ?? ways[ways.length - 1]!;
  return open || !name ? at(Math.max(right - taken - w.w, r.x + 14), r.y - 11, w) : at(r.x + 14, r.y - 9, w);
}
export const totalOf = (i: Item) => (opened.has(i.id) || i.kind === "section" ? totalAt(i, i) : null);
/** Room for the name of an open box, if a sum stands at the end of its line. */
const sumRoom = (i: Item, r: Rect) => { const t = totalAt(i, r); return t && t.y > r.y && view.zoom >= 0.2 ? t.x - r.x - 38 : null; };
function total(i: Item, r: Rect, whole = false): void {
  const t = view.zoom < 0.2 ? null : totalAt(i, r, whole);
  if (!t) return;
  if (i.snug && i.kind === "section" && !opened.has(i.id) && !whole) return compact.total(i, t.words, t, isOver(i));
  const [f, k] = faceOf("plain", "name", false);
  c.beginPath();
  c.roundRect(t.x, t.y, t.w, 22, 11);
  c.fillStyle = paint.dark ? "#262B3D" : "#FFFFFF";
  c.fill();
  c.strokeStyle = isOver(i) ? paint.hurts.edge : paint.drawn ? paint.text : paint.line;
  c.lineWidth = paint.drawn ? 1.6 : 1.1;
  c.stroke();
  c.font = f.css(12.5 * k);
  c.textAlign = "left";
  c.fillStyle = paint.text;
  c.fillText(t.words, t.x + 10, t.y + 15.4);
}
/** All that the signs of a thing leave out for want of room, over everything else: where one points, and for what one has chosen. */
function tellAll(id: string): void {
  const i = items.get(id), sum = i && allSums().get(id);
  if (!i || !sum && !i.same) return;
  const n = inner.get(id);
  if (n && !opened.has(id)) {
    if (doorSays(i, i, n.all, true)[0] !== doorSays(i, i, n.all)[0]) door(i, i, n, true);
  } else if (sum && totalAt(i, i)!.words !== waysToSay(sum)[0]) total(i, i, true);
}
/** Where it says how often something is there: on the corner at the right, across from the badges. */
function timesAt(i: Item, r: Rect, w: number): Point {
  const right = r.x + r.w;
  if (opened.has(i.id)) return [right - 14 - w / 2, r.y];
  if (i.kind === "box" && i.shape === "ellipse") return [right - r.w * 0.13, r.y + r.h * 0.13];
  if (i.kind === "box" && i.shape === "diamond") return [right - r.w * 0.22, r.y + r.h * 0.22];
  if (i.kind === "box" && i.shape === "cylinder") return [right - 6, r.y + lid(r)];
  // Its badges stand there.
  if (i.kind === "section") return [right - 14 - w / 2 - (signs(i).length && 8 + 27.5 * signs(i).length), r.y];
  if (i.kind === "text") return [right + 6 + w / 2, r.y + fontSize(i.kind, i.size) * 0.62];
  return [right - 6 - w * 0.3, r.y];
}
function often(i: Item, r: Rect): void {
  if (i.times < 2 || view.zoom < 0.2) return;
  const words = `\u00d7${i.times}`, w = 15 + 7.8 * words.length, [x, y] = timesAt(i, r, w), [f, k] = faceOf("plain", "name", false);
  c.beginPath();
  c.roundRect(x - w / 2, y - 11, w, 22, 11);
  c.fillStyle = paint.dark ? "#262B3D" : "#FFFFFF";
  c.fill();
  c.strokeStyle = paint.drawn ? paint.text : paint.line;
  c.lineWidth = paint.drawn ? 1.6 : 1.1;
  c.stroke();
  c.font = f.css(13 * k);
  c.textAlign = "center";
  c.fillStyle = paint.text;
  c.fillText(words, x, y + 4.6);
  c.textAlign = "left";
}
/** `only` the words, because the body is there. */
function front(i: Item, r: Rect, only = false): void {
  if (i.kind === "section") section(i, r);
  else if (isPlain(i) && !isLayer(i) && ["box", "note", "pen"].includes(i.kind)) {
    if (!only) plainly(i, r);
    const ink = i.kind === "pen" ? "" : wordsOn(i);
    if (ink) words(i, r, { first: ink, second: ink, plate: false });
  } else if (isLiteral(i)) {
    const ink = own(hueOf(i), true);
    // A line around the letters lies under them.
    if (i.line && app.editing !== i.id && letters(i)![0] * view.zoom >= 4) c.save(), penFor(i.line) && ((c.lineJoin = "round"), (halo = true), words(i, r, { first: ink, second: ink, plate: false }), (halo = false)), c.restore();
    words(i, r, { first: ink, second: ink, plate: false });
  } else if (isFrame(i)) compact.frame(i, r);
  else if (i.kind === "box" || i.kind === "note") {
    const b = bodyOf(i), row = isRow(i);
    if (isLayer(i)) {
      // Its words stand below it, on the ground.
      if (i.style !== "bare" && !only) plate(i, r, b);
      return words(i, r, mainInks());
    }
    if (i.style !== "bare" && !only) body(row ? "box" : i.kind, i.shape, r, b, i.id);
    if (row) return compact.row(i, r, b);
    words(i, r, { first: b.text, second: b.second, plate: i.style !== "fill" });
  } else if (i.kind === "table") {
    if (isCard(i)) compact.card(i, r, isChart(i));
    table(i, r);
  } else if (i.kind === "text" && i.snug && !i.exact) compact.text(i, r);
  else if (i.kind === "text") words(i, r, { first: inWords(hueOf(i)), second: paint.second, plate: true });
  else if (i.kind === "pen") stroke(i, r, hueOf(i) === "ink" ? paint.text : inLine(hueOf(i)));
  else if (i.kind === "image") picture(i, r);
}

// Boxes with something in them

/** A name on one line, as large as it is on the board or as one can still read it, if there is room for that. */
function nameIn(i: Item, x: number, y: number, room: number, size: number, color: string, share: number): void {
  const [f, k] = faceOf(i.font, "name", false), words = plainName(i);
  c.font = f.css(size * k);
  const w = c.measureText(words).width, high = Math.min(Math.max(size, 11.5 / view.zoom), size * Math.max(1, room / Math.max(1, w)), size * 3.2);
  if (high * view.zoom < 4) return;
  c.font = f.css(high * k);
  c.textAlign = "left";
  c.textBaseline = "middle";
  c.fillStyle = color;
  let t = words;
  while (t.length > 1 && c.measureText(t).width > room) t = `${t.slice(0, -2)}\u2026`;
  c.globalAlpha *= whole({ x, y: y - high / 2, w: Math.min(w * (high / size), room), h: high }, share);
  c.fillText(t, x, y);
  c.textBaseline = "alphabetic";
}
/** A box one looks into where it stands: a thin wall with its name at the top left. */
function wall(i: Item, r: Rect): void {
  const b = bodyOf(i), hurts = i.meaning === "pain", color = hurts ? b.edge : hueOf(i) === "ink" ? paint.section.edge : inLine(hueOf(i));
  outline("section", "rounded", r, 0);
  if (paint.section.fill) c.fillStyle = paint.section.fill, c.fill();
  c.strokeStyle = color;
  c.lineWidth = Math.max(paint.section.width, 0.8 / view.zoom);
  if (i.state === "later" || i.style === "dashed") c.setLineDash([6, 5]);
  if (paint.drawn && view.zoom > 0.25) {
    c.save();
    c.translate(r.x, r.y);
    c.stroke(pen("section", "rounded", r.w, r.h, i.id).edge);
    c.restore();
  } else c.stroke();
  c.setLineDash([]);
  if (app.editing === i.id) return;
  const ink = hueOf(i) === "ink" ? paint.text : inWords(hueOf(i)), name = { ...i, kind: "section", size: "m", text: nameOf(i) } as Item;
  if (!grown(i, name.text, r.x + 26, r.y + 34.7, sumRoom(i, r) ?? r.w - 36, r.h, ink)) for (const row of rowsOf(name, 1e6).rows.slice(0, 1)) writeRow(name, row, r.x + 26, r.y + 13, r.w - 52, false, { first: ink, second: ink, plate: true });
}
/** How much of the window something covers. */
const covers = (r: Rect) => Math.max((r.w * view.zoom) / innerWidth, (r.h * view.zoom) / innerHeight);
/** What lies around a box steps back the more of the window that box takes. The same before and after one is in. */
const back = (share: number) => 1 - 0.6 * between(0.62, 1.1, share);

/** Half a word or the end of an arrow at the edge looks like a mistake. The more of the window the box takes, the more only
 * what fits whole is left of what lies around it. It comes and goes softly. The same before and after one is in. */
function whole(r: Rect, share: number): number {
  const z = view.zoom, room = Math.min(r.x - view.x, r.y - view.y, view.x + innerWidth / z - r.x - r.w, view.y + innerHeight / z - r.y - r.h) * z;
  return 1 - between(0.66, 0.8, share) * (1 - between(0, 36, room));
}
const allOf = (i: Item, w?: Route): Rect => (w ? around(w.points.map(([x, y]) => ({ x: x - 7, y: y - 7, w: 14, h: 14 })))! : outer(i));

/** How large a tick or a cross is on the screen, whatever the zoom. */
const ROUND = 11;
/** Where the tick and the cross of one stand on the board, or null if they would hide more than they help. */
export function choices(i: Item): { keep: Point; drop: Point } | null {
  if (view.zoom < 0.45) return null;
  const z = view.zoom, way = i.kind === "arrow" ? drawnWays.get(i.id) : null;
  if (i.kind === "arrow" && !way) return null;
  const [x, y] = way ? [way.label[0] + (ROUND * 2 + 2) / z, way.label[1] - (i.text ? 24 : 0) / z] : [right(i) - 8 / z, i.y - 5 / z];
  return { keep: [x - (ROUND * 2 + 4) / z, y], drop: [x, y] };
}
/** Which of all the ticks and crosses is here. */
export function choiceAt(x: number, y: number, more: number): { id: string; keep: boolean } | null {
  const reach = (ROUND + more) / view.zoom;
  for (const i of ideas().toReversed()) {
    const c = choices(i);
    if (!c) continue;
    // Between the two the nearer one counts.
    const [k, d] = [Math.hypot(c.keep[0] - x, c.keep[1] - y), Math.hypot(c.drop[0] - x, c.drop[1] - y)];
    if (Math.min(k, d) < reach) return { id: i.id, keep: k <= d };
  }
  return null;
}
/** A tick and a cross on what an agent only suggests. */
function offer(i: Item): void {
  const at = choices(i);
  if (!at) return;
  const z = view.zoom, r = ROUND / z;
  for (const [[x, y], d, yes] of [[at.keep, YES, true], [at.drop, NO, false]] as [Point, string, boolean][]) {
    const on = overlay.offer === `${i.id} ${yes}`;
    c.beginPath();
    c.arc(x, y, r, 0, Math.PI * 2);
    c.fillStyle = yes ? paint.accent.top.slice(0, 7) : paint.dark ? "#262B3D" : "#FFFFFF";
    c.fill();
    c.strokeStyle = yes ? c.fillStyle : on ? paint.text : paint.line;
    c.lineWidth = (yes && on ? 3 : 1.2) / z;
    c.stroke();
    c.save();
    c.translate(x, y);
    c.scale(0.8 / z, 0.8 / z);
    c.translate(-10, -10);
    c.strokeStyle = yes ? paint.accent.text || "#FFFFFF" : paint.text;
    c.lineWidth = 2;
    c.lineCap = c.lineJoin = "round";
    c.stroke(new Path2D(d));
    c.restore();
  }
}
/** A name without the marks of Markdown. */
const plainName = (i: Item) => nameOf(i).replace(/\*\*|==|~~|`|:[\w-]+:/g, "").replace(/\[([^\]]+)\]\([^)]*\)/g, "$1");
/** What the sign of a closed box says: how many parts are inside or whose inside it has, and what the numbers in there come to. As in src/draw.rs. */
function doorSays(i: Item, r: Rect, all_: number, whole = false): [words: string, w: number] {
  const real = sourceOf(i.id), ways = waysToSay(allSums().get(i.id) ?? []), shares = real !== i.id;
  if (!shares && !ways.length) return [String(all_), 27 + 7.5 * String(all_).length];
  const wide = (t: string) => wideInSign(t) + 29, row = i.snug && isRow(i), room = whole ? Infinity : row ? Math.max(r.w / 2 - 24, 104) : Math.max(r.w + 16, 120);
  let head = shares ? `same as ${plainName(all.get(real)!) || "another box"}` : String(all_);
  const said = ways.map((w) => `${head} \u00b7 ${w}`).find((w) => wide(w) <= room);
  if (said) return [said, wide(said)];
  // That it is too much is said in words, also where there is little room.
  if (shares && (row || isOver(i))) {
    const short = ways.map((w) => `as ${plainName(all.get(real)!)} \u00b7 ${w}`).find((w) => wide(w) <= room);
    if (short) return [short, wide(short)];
  }
  if (shares && row && wide(head) > room) head = `as ${plainName(all.get(real)!)}`;
  while (shares && wide(head) > room && [...head].length > 12) head = `${[...head].slice(0, -2).join("").trimEnd()}\u2026`;
  return [head, wide(head)];
}
/** The small sign on the lower edge of a closed box. Pressed, it goes in. */
export function doorOf(i: Item, r: Rect = i, whole = false): Rect | null {
  const n = inner.get(i.id);
  if (!n || opened.has(i.id) || view.zoom < 0.3) return null;
  // Coming near, the box grows and its sign does not.
  const k = Math.min(1, 1.5 / view.zoom), w = doorSays(i, r, n.all, whole)[1] * k, row = i.snug && isRow(i), middle = !row && (i.shape === "ellipse" || i.shape === "diamond" || r.w < w + 40);
  // On a compact board it keeps to the right half, because arrows go on below the middle.
  return { x: middle ? r.x + (r.w - w) / 2 : r.x + r.w - w - 14, y: r.y + r.h - (row ? 10 : 8) * k, w, h: 22 * k };
}
/** The signs of all closed boxes that one sees, with their words. For the tests. */
export const doors = () => [...items.values()].flatMap((i) => { const d = inner.has(i.id) && doorOf(i), t = i.kind === "section" || opened.has(i.id) ? totalAt(i, i) : null; return [...(d ? [{ words: doorSays(i, i, inner.get(i.id)!.all)[0], ...d }] : []), ...(t ? [t] : [])]; });
function door(i: Item, r: Rect, n: { all: number; open: number }, whole = false): void {
  const d = doorOf(i, r, whole);
  if (!d) return;
  const b = badgeOf({ ...i, meaning: null, state: null, done: null }), [f, k] = faceOf("plain", "name", false), size = d.h / 22, w = d.w / size;
  c.save();
  c.translate(d.x, d.y);
  c.scale(size, size);
  c.beginPath();
  c.roundRect(0, 0, w, 22, 11);
  c.fillStyle = paint.dark ? "#262B3D" : "#FFFFFF";
  c.fill();
  c.strokeStyle = isOver(i) ? paint.hurts.edge : b.ring || paint.line;
  c.lineWidth = paint.drawn ? 1.6 : 1.1;
  c.stroke();
  c.font = f.css(12.5 * k);
  c.textAlign = "left";
  c.fillStyle = paint.text;
  c.fillText(doorSays(i, r, n.all, whole)[0], 9, 15.4);
  icon("M9.5 6l6 6-6 6", w - 11.5, 11, 12, paint.text);
  if (n.open) {
    // Something in there still waits for an answer.
    c.beginPath();
    c.arc(w - 2, 2, 3.6, 0, 7);
    c.fillStyle = paint.accent.top.slice(0, 7);
    c.fill();
  }
  c.restore();
}
/** How far into boxes one is while drawing. */
let depth = 0;
/**
 * A closed box is a name. Two thin edges below and the number of its parts say that there is more behind it. From near its
 * body gives way to the ground, the name goes to the top left, and the inside appears. `within` is for the box one is in.
 */
function closed(i: Item, r: Rect, n: { all: number; open: number }, within = false): void {
  const z = view.zoom, share = covers(r), near = within ? 1 : Math.max(between(0.45, 0.6, share), here.preview && !depth && r.h * z > 38 ? 1 : 0), cut = within ? 1 : between(0.5, 0.74, share), alpha = c.globalAlpha, bare = i.style === "bare" || i.kind === "text" || isPlain(i);
  if (!bare && z > 0.12 && cut < 1) {
    c.strokeStyle = paint.drawn ? paint.text : paint.line;
    c.lineWidth = Math.min(Math.max(1.2, 0.8 / z), 2.4 / z);
    const down = Math.min(4.5, 9 / z);
    for (const [k, much] of [[1, 0.8], [2, 0.45]] as const) {
      const less = i.shape === "ellipse" || i.shape === "diamond" ? r.w * 0.3 : 12 + k * 7;
      c.globalAlpha = alpha * much * (1 - cut);
      c.beginPath();
      c.moveTo(r.x + less, r.y + r.h + k * down);
      c.lineTo(r.x + r.w - less, r.y + r.h + k * down);
      c.stroke();
    }
    c.globalAlpha = alpha;
  }
  bent = i.kind === "box" ? i.round : null;
  const solid = (!bare || isPlain(i)) && i.kind !== "image";
  if (solid && cut < 1) {
    c.globalAlpha = alpha * (1 - cut);
    if (isLayer(i)) plate(i, r, bodyOf(i));
    else if (isPlain(i)) plainly(i, r);
    else body(isRow(i) ? "box" : i.kind, i.shape, r, bodyOf(i), i.id);
  }
  // One name goes before the other one comes.
  if (near < 0.5) {
    c.globalAlpha = alpha * (1 - 2 * near);
    front(i, r, solid);
  }
  if (cut > 0) {
    const b = bodyOf(i);
    c.save();
    outline(i.kind === "text" ? "section" : i.kind, i.shape, r, 0);
    c.clip();
    c.globalAlpha = cut;
    c.globalCompositeOperation = "destination-out";
    c.fillRect(r.x, r.y, r.w, r.h);
    c.globalCompositeOperation = "source-over";
    if (!within) as(i, r, () => (c.globalAlpha = alpha * cut, dots([])));
    c.restore();
    // What was a body is a thin wall now, and none at all once one is in.
    outline(i.kind === "text" ? "section" : i.kind, i.shape, r, 0);
    c.globalAlpha = alpha * cut * wallOf(i, share);
    c.strokeStyle = hueOf(i) === "ink" ? paint.line : inLine(hueOf(i));
    c.lineWidth = Math.min(b.width, 1.6 / z);
    c.stroke();
  }
  if (near > 0) {
    c.globalAlpha = alpha * Math.max(0, 2 * near - 1);
    const text = cut > 0.5 || i.kind === "text" || i.kind === "image" ? paint.text : isPlain(i) ? wordsOn(i) : bodyOf(i).text;
    nameIn(i, r.x + r.w * 0.05, r.y + Math.max(r.h * 0.15, Math.min(14, r.h * 0.24)), r.w * 0.9, Math.min(r.h * 0.15, 16, 30 / z), text, share);
    if (!within && r.h * z > 9 && depth < 6) {
      c.save();
      outline(i.kind === "text" ? "section" : i.kind, i.shape, r, 1);
      c.clip();
      as(i, r, () => level(insideOf(i.id), alpha * near));
      c.restore();
    }
  }
  c.globalAlpha = alpha;
  if (near < 0.5 || here.preview && share < 0.5) door(i, r, n);
}
/** Draws with the numbers of the inside of a box. */
function as(i: Item, r: Rect, draw: () => void): void {
  const t = roomOf({ ...i, x: r.x, y: r.y, w: r.w, h: r.h }), old = { ...view };
  c.save();
  Object.assign(view, { zoom: old.zoom * t.scale, x: (old.x - t.x) / t.scale, y: (old.y - t.y) / t.scale });
  place();
  depth++;
  draw();
  depth--;
  Object.assign(view, old);
  c.restore();
}
const place = () => {
  const k = (c.canvas.width / innerWidth) * view.zoom;
  c.setTransform(k, 0, 0, k, -view.x * k, -view.y * k);
};
/** Another level than the one somebody is on, with the view set for it. */
function level(l: Inside, alpha: number, but = "", share = 0): void {
  l.order ??= ordered(l.items.values());
  const ways = (l.ways ??= routes(l.items));
  const z = view.zoom, seen = { x: view.x - 40, y: view.y - 40, w: innerWidth / z + 80, h: innerHeight / z + 80 };
  withWordsOnTop(() => { for (const i of l.order!) {
    if (i.id === but) continue;
    const much = share ? alpha * whole(allOf(i, ways.get(i.id)), share) : alpha;
    if (much < 0.01) continue;
    c.globalAlpha = much;
    if (i.kind === "arrow") {
      const w = ways.get(i.id);
      if (w && z > 0.04 && touches(around(w.points.map(([x, y]) => ({ x: x - 100, y: y - 40, w: 200, h: 80 })))!, seen)) arrow(i, w);
    } else if (!touches(i, seen)) continue;
    // From far away: a small lit window. Coral hurts, the accent is open, the rest is quiet.
    else if (z < 0.13 && i.kind !== "section" && i.kind !== "text") {
      c.fillStyle = i.meaning === "pain" && !i.done ? paint.coral : isOpen(i) ? paint.accent.top.slice(0, 7) : paint.text;
      c.globalAlpha = much * (i.done ? 0.15 : i.meaning ? 0.9 : 0.3);
      c.fillRect(i.x, i.y, i.w, i.h);
    } else thing(i, i);
  } });
  c.globalAlpha = alpha;
}
/** What lies around the box one is in, two levels of it, each stepping back. Leaves the room of the box free for what is in it. */
function outside(): void {
  const boxes = trail().slice(-2), own = { ...view }, views: (typeof view)[] = [];
  [...boxes].reverse().reduce((v, b) => { const o = viewAround(b, v); views.unshift(o); return o; }, own);
  boxes.forEach((b, k) => {
    Object.assign(view, views[k]);
    place();
    const l = levelItems(b.inside), dim = back(covers(b)) * (k < boxes.length - 1 ? 0.5 : 1);
    // The dots outside go with the wall. Inside, those of the inside are everywhere.
    c.globalAlpha = dim * wallOf(b, covers(b));
    dots(l.order ?? []);
    if (k === boxes.length - 1) as(b, b, () => (c.globalAlpha = 1 - wallOf(b, covers(b)), dots([])));
    level(l, dim, b.id, covers(b));
    c.globalAlpha = 1;
    closed(b, b, { all: 0, open: 0 }, true);
  });
  const b = boxes[boxes.length - 1]!;
  outline(b.kind === "text" ? "section" : b.kind, b.shape, b, b.kind === "text" ? 0 : bodyOf(b).width);
  c.clip();
  Object.assign(view, own);
  place();
}

function stroke(i: Item, r: Rect, color: string): void {
  const p = i.points, n = p.length / 2;
  if (!n) return;
  let [mx, my] = [1, 1];
  for (let k = 0; k < n; k++) {
    mx = Math.max(mx, p[2 * k]!);
    my = Math.max(my, p[2 * k + 1]!);
  }
  const at = (k: number): Point => [r.x + (p[2 * k]! * r.w) / mx, r.y + (p[2 * k + 1]! * r.h) / my];
  c.beginPath();
  c.moveTo(...at(0));
  for (let k = 1; k < n - 1; k++) {
    const a = at(k), b = at(k + 1);
    c.quadraticCurveTo(a[0], a[1], (a[0] + b[0]) / 2, (a[1] + b[1]) / 2);
  }
  c.lineTo(...at(n - 1));
  c.strokeStyle = color;
  c.lineWidth = penWidth(i.size);
  c.lineCap = c.lineJoin = "round";
  c.stroke();
}

/** The point `by` before `b` on the way from `a`. A line stops inside its head, so its square end does not show. */
function shortOf(a: Point, b: Point, by: number): Point {
  const l = Math.max(0.01, Math.hypot(a[0] - b[0], a[1] - b[1])), back = Math.min(by, l / 2);
  return [b[0] + ((a[0] - b[0]) * back) / l, b[1] + ((a[1] - b[1]) * back) / l];
}
/** How round the corner at a point of a way is. A head has a straight line before it that is as long as the head itself. */
function corner(p: Point[], k: number, heads: Item["heads"], most: number): number {
  const long = (a: Point, b: Point) => Math.hypot(a[0] - b[0], a[1] - b[1]), la = long(p[k - 1]!, p[k]!), lc = long(p[k]!, p[k + 1]!);
  return Math.max(0, Math.min(most, la / 2, lc / 2, heads !== "none" && k === p.length - 2 ? lc - HEAD : most, heads === "both" && k === 1 ? la - HEAD : most));
}
const HEAD = 12;
function track(p: Point[], start: Point, end: Point, heads: Item["heads"]): void {
  c.beginPath();
  c.moveTo(...start);
  for (let k = 1; k < p.length - 1; k++) {
    const b = p[k]!, d = p[k + 1]!;
    c.arcTo(b[0], b[1], d[0], d[1], corner(p, k, heads, 14));
  }
  c.lineTo(...end);
}
function head(a: Point, b: Point): void {
  c.save();
  c.translate(b[0], b[1]);
  c.rotate(Math.atan2(b[1] - a[1], b[0] - a[0]));
  c.beginPath();
  if (paint.drawn) {
    c.moveTo(-11.5, -7);
    c.lineTo(0, 0);
    c.lineTo(-11, 7);
    c.lineCap = "round";
  } else {
    c.moveTo(0, 0);
    c.lineTo(-11.5, -6.2);
    c.lineTo(-11.5, 6.2);
    c.closePath();
    c.fill();
    c.lineWidth = 0.8;
  }
  c.stroke();
  c.restore();
}
/** A way with its corners cut, for a line by hand. */
const ways_ = new WeakMap<Route, { key: string; path: Path2D }>();
function penWay(r: Route, i: Item, pieces: [Point[], Point, Point][]): Path2D {
  const key = `${pieces.join("|")} ${i.heads}`, old = ways_.get(r);
  if (old?.key === key) return old.path;
  const path = new Path2D();
  for (const [p, start, end] of pieces) {
    const out: Point[] = [start];
    for (let k = 1; k < p.length - 1; k++) {
      const a = p[k - 1]!, b = p[k]!, d = p[k + 1]!, la = Math.hypot(a[0] - b[0], a[1] - b[1]) || 0.01, ld = Math.hypot(d[0] - b[0], d[1] - b[1]) || 0.01, q = corner(p, k, i.heads, 12);
      const s: Point = [b[0] + ((a[0] - b[0]) * q) / la, b[1] + ((a[1] - b[1]) * q) / la], e: Point = [b[0] + ((d[0] - b[0]) * q) / ld, b[1] + ((d[1] - b[1]) * q) / ld];
      out.push(s, [(s[0] + e[0] + 2 * b[0]) / 4, (s[1] + e[1] + 2 * b[1]) / 4], e);
    }
    out.push(end);
    path.addPath(byHand(out, false, seedOf(i.id), 1.1));
  }
  ways_.set(r, { key, path });
  return path;
}

export function labelBox(i: Item, r: Route): { rect: Rect; lines: string[]; size: number } | null {
  const l = labelOf(i);
  return l && { rect: { x: r.label[0] - l.w / 2, y: r.label[1] - l.h / 2, w: l.w, h: l.h }, lines: l.lines, size: l.size };
}

/** A line that joins nothing divides the board. */
const isRule = (i: Item) => !i.from && !i.to && i.heads === "none" && hueOf(i) === "ink" && i.style === "fill";
/** The words of arrows on a compact board come on top of all lines, so they wait until these are drawn. */
let late: (() => void)[] | null = null;
function withWordsOnTop(draw: () => void): void {
  const before = late, mine: (() => void)[] = (late = []);
  draw();
  late = before;
  mine.forEach((f) => f());
}
function arrow(i: Item, r: Route, part = 1): void {
  const color = inLine(hueOf(i)), p = r.points, rule = isRule(i), alpha = c.globalAlpha;
  if (i.done) c.globalAlpha = alpha * 0.6;
  c.strokeStyle = rule ? paint.rule : color;
  c.fillStyle = color;
  c.lineWidth = rule ? Math.max(paint.drawn ? 2 : 1, 0.6 / view.zoom) : paint.arrow;
  c.lineCap = "butt";
  c.lineJoin = "round";
  const last = p.length - 1, both = i.heads === "both", inside = paint.drawn ? 0.5 : 7;
  const from = both ? shortOf(p[1]!, p[0]!, inside) : p[0]!, to = i.heads === "none" ? p[last]! : shortOf(p[last - 1]!, p[last]!, inside);
  if (part < 1) {
    // The line runs out from its start.
    let long = 0;
    for (let k = 1; k < p.length; k++) long += Math.hypot(p[k]![0] - p[k - 1]![0], p[k]![1] - p[k - 1]![1]);
    c.setLineDash([long * part, long * 2]);
  } else if (i.style !== "fill") c.setLineDash([7, 6]);
  // In the pieces one sees, between the names of sections it goes on behind. While it runs out, all of it.
  let first = 0, start = from, begin: Point[] = [];
  const pieces = (part < 1 ? [] : r.pauses).map(([k, a, b]): [Point[], Point, Point] => {
    const end: Point = [p[k]![0], a], piece: [Point[], Point, Point] = [[...begin, ...p.slice(first, k + 1), end], start, end];
    [first, start] = [k + 1, [p[k]![0], b]];
    begin = [start];
    return piece;
  });
  pieces.push([pieces.length ? [...begin, ...p.slice(first)] : p, start, to]);
  if (paint.drawn && view.zoom > 0.25) c.stroke(penWay(r, i, pieces));
  else for (const [p, from, to] of pieces) {
    track(p, from, to, i.heads);
    c.stroke();
  }
  c.setLineDash([]);
  if (part >= 1) {
    if (i.heads !== "none") head(p[last - 1]!, p[last]!);
    if (both) head(p[1]!, p[0]!);
    const l = app.editing === i.id ? null : labelBox(i, r);
    // Words too small to read would only leave a gap in the line.
    if (l && l.size * view.zoom >= 4) {
      const { rect: q, lines, size } = l;
      const words = c.globalAlpha;
      if (i.snug && late) late.push(() => { const old = c.globalAlpha; c.globalAlpha = words; compact.label(i, r.label); c.globalAlpha = old; });
      else if (i.snug) compact.label(i, r.label);
      else {
      c.beginPath();
      rounded(q.x, q.y, q.w, q.h, 8);
      c.fillStyle = paint.patch;
      c.fill();
      lines.forEach((t, k) => small(t, q.x + q.w / 2, q.y + 2 + size * LINE * (k + 0.5), size, "label", hueOf(i) === "ink" ? paint.label : inWords(hueOf(i)), true));
      for (const sign of signs(i)) badge(i, sign, q.x - 9, q.y + q.h / 2, 24, badgeOf(i));
      }
    }
  }
  c.globalAlpha = alpha;
}

/** A small square that shows how a state or a colour looks. */
function chip(what: string, x: number, y: number): void {
  const [fill, edge, shadow] = chipInks(what) as [string, string, string], q = edge ? 0.75 : 0;
  if (shadow) under([[3, 8, -2, shadow]], x, y - 8.5, 17, 17, "box", "rectangle");
  c.beginPath();
  c.roundRect(x + q, y - 8.5 + q, 17 - 2 * q, 17 - 2 * q, 5 - q);
  c.fillStyle = fill;
  if (fill) c.fill();
  if (!edge) return;
  c.strokeStyle = edge;
  c.lineWidth = 1.5;
  if (what === "later" || what === "partly") c.setLineDash([4, 3]);
  c.stroke();
  c.setLineDash([]);
}
function legend(): void {
  if (view.zoom < 0.27) return;
  for (const { at, list } of legends()) {
    let x = at[0];
    for (const [what, words] of list) {
      chip(what, x, at[1]);
      x += 25 + small(words, x + 25, at[1], 14.5, "words", paint.text) + 24;
    }
  }
}

/** The colours of the ground lie behind the canvas, see `dress` in ui.ts. Here are only the dots, which move with the board:
 * 24 apart, every fourth a little stronger. On the screen they stay between 18 and 36 apart, because a finer set fades in. */
function dots(behind: Item[]): void {
  const z = view.zoom, w = innerWidth / z, h = innerHeight / z, much = c.globalAlpha, d = c.canvas.width / innerWidth, x = -view.x * z, y = -view.y * z, W = w * z, H = h * z;
  const deep = Math.log2((z * 24) / 18), step = 24 * z * 2 ** -Math.floor(deep), part = deep - Math.floor(deep);
  c.save();
  c.setTransform(d, 0, 0, d, 0, 0);
  c.fillStyle = paint.dots;
  for (const [apart, alpha, size] of [[step * 4, 0.85, 1.8], [step, 1, 1.5], [step / 2, part * part, 1.5]] as const) {
    if (alpha < 0.06) continue;
    c.globalAlpha = alpha * much;
    c.beginPath();
    // On whole pixels of the screen, so all are equally sharp.
    for (let u = ((x % apart) + apart) % apart; u < W; u += apart) for (let v = ((y % apart) + apart) % apart; v < H; v += apart) c.rect(Math.round((u - size / 2) * d) / d, Math.round((v - size / 2) * d) / d, size, size);
    c.fill();
  }
  // None behind words that stand on the ground itself.
  if (z > 0.27) for (const i of behind) {
    const r = i.kind === "text" || i.kind === "table" ? i : i.kind === "section" && i.text ? nameBox(i) : null;
    if (r) c.clearRect((r.x - 3 - view.x) * z, (r.y - 3 - view.y) * z, (r.w + 6) * z, (r.h + 6) * z);
  }
  c.restore();
}

export const HANDLES: Point[] = [[0, 0], [1, 0], [1, 1], [0, 1]];
/** The four places next to a chosen item from which a new arrow can be pulled. */
export const DOTS: { at: Point; dir: Point }[] = [
  { at: [1, 0.5], dir: [1, 0] }, { at: [0.5, 1], dir: [0, 1] }, { at: [0, 0.5], dir: [-1, 0] }, { at: [0.5, 0], dir: [0, -1] },
];
export const DOT_AWAY = 24;

/** The one item whose arrow dots are shown, if any. On something tiny they would hide the item itself. */
export function dotted(): Item | null {
  if (selection.size !== 1) return null;
  const i = items.get([...selection][0]!);
  return i && i.kind !== "arrow" && i.kind !== "pen" && i.kind !== "drawing" && !pieceOf(i.id) && Math.min(i.w, i.h * 1.6) * view.zoom > 44 ? i : null;
}
/** Where a plus stands. It steps aside when an arrow starts or ends right there, so it hides neither the line nor its words. */
export function plusAt(i: Item, r: Rect, k: number): Point {
  const d = DOTS[k]!, z = view.zoom, across = d.dir[0] ? r.h : r.w;
  let [x, y] = [r.x + r.w * d.at[0] + (d.dir[0] * DOT_AWAY) / z, r.y + r.h * d.at[1] + (d.dir[1] * DOT_AWAY) / z];
  // Where arrows leave or reach this side, measured along it.
  const busy: number[] = [];
  for (const [id, way] of drawnWays) {
    const a = items.get(id), p = way.points, n = p.length;
    for (const [e, next] of [...(a?.from === i.id ? [[p[0]!, p[1]!]] : []), ...(a?.to === i.id ? [[p[n - 1]!, p[n - 2]!]] : [])] as [Point, Point][]) {
      const out = d.dir[0] ? next[0] - e[0] : next[1] - e[1], still = d.dir[0] ? next[1] - e[1] : next[0] - e[0];
      if (Math.abs(still) < 1 && Math.sign(out) === d.dir[0] + d.dir[1]) busy.push(d.dir[0] ? e[1] : e[0]);
    }
  }
  const taken = (at: number) => busy.some((b) => Math.abs(b - at) < 20 / z);
  const mid = d.dir[0] ? y : x;
  for (const off of [0, 26, -26, 40, -40]) {
    const at = mid + off / z;
    if ((off && Math.abs(off / z) > across / 2 + 14 / z) || taken(at)) continue;
    return d.dir[0] ? [x, at] : [at, y];
  }
  return [x, y];
}
/** The places around an item where a plus has room: not on a close neighbour, which it would hide. */
export function dotsOf(i: Item, r: Rect): number[] {
  const near = inOrder().filter((o) => o.id !== i.id && o.kind !== "arrow" && o.kind !== "section" && o.kind !== "pen"), z = view.zoom;
  // A table grows to the right and down.
  return [...DOTS.keys()].filter((k) => {
    if (isGrid(i) && k > 1) return false;
    const [x, y] = plusAt(i, r, k);
    return !near.some((o) => touches(o, { x: x - 6 / z, y: y - 6 / z, w: 12 / z, h: 12 / z }));
  });
}
/** Which corners can be pulled: all four, or just one when there is little room. A badge stays free. */
export function corners(r: Rect): number[] {
  // A drawing is as large as its pieces.
  if ([...selection].some((id) => items.get(id)?.kind === "drawing")) return [];
  const small = Math.min(r.w, r.h) * view.zoom, one = selection.size === 1 ? items.get([...selection][0]!) : undefined;
  const badged = one && (one.kind === "box" || one.kind === "note" || one.kind === "image") && signs(one).length > 0;
  // Where the cross of a suggestion is there is no room for a handle.
  return small > 34 ? [0, 1, 2, 3].filter((k) => !(k === 0 && badged) && !(k === 1 && one?.maybe)) : small > 9 ? [2] : [];
}

function chosen(now: number, ways: Map<string, Route>): void {
  const z = view.zoom, color = personColor();
  c.strokeStyle = color;
  c.lineJoin = "round";
  const solids: Rect[] = [];
  // The drawing that somebody works in.
  const whole = items.get([...selection].map(pieceOf).find((d) => d) ?? "");
  if (whole) {
    c.save();
    c.globalAlpha = 0.5;
    c.lineWidth = 1.2 / z;
    c.setLineDash([5 / z, 4 / z]);
    c.beginPath();
    rounded(whole.x - 5 / z, whole.y - 5 / z, whole.w + 10 / z, whole.h + 10 / z, 6 / z);
    c.stroke();
    c.restore();
  }
  for (const id of selection) {
    const i = items.get(id);
    if (!i || !hasArrived(id, now)) continue;
    if (i.kind === "arrow") {
      const r = ways.get(id);
      if (!r) continue;
      c.globalAlpha = 0.35;
      c.lineWidth = 9 / z;
      c.lineCap = "round";
      c.beginPath();
      r.points.forEach((p, k) => (k ? c.lineTo(...p) : c.moveTo(...p)));
      c.stroke();
      c.globalAlpha = 1;
      if (selection.size === 1) for (const p of [r.points[0]!, r.points[r.points.length - 1]!]) knob(p, 6);
      continue;
    }
    const r = shownRect(i, now);
    solids.push(r);
    c.lineWidth = 2 / z;
    if (i.kind === "text" || i.kind === "pen" || i.kind === "drawing" || i.exact) {
      c.beginPath();
      rounded(r.x - 7 / z, r.y - 5 / z, r.w + 14 / z, r.h + 10 / z, 6 / z);
    } else outline(i.kind, i.shape, r, -4 / z);
    c.stroke();
  }
  const all = around(solids);
  if (!all) return;
  const off = solids.length > 1 ? 12 / z : 4 / z;
  if (solids.length > 1) {
    c.lineWidth = 1 / z;
    c.setLineDash([5 / z, 4 / z]);
    c.strokeRect(all.x - 12 / z, all.y - 12 / z, all.w + 24 / z, all.h + 24 / z);
    c.setLineDash([]);
  }
  for (const k of app.editing ? [] : corners(all)) {
    const [u, v] = HANDLES[k]!;
    knob([all.x + all.w * u + (u ? off : -off), all.y + all.h * v + (v ? off : -off)], 5);
  }
  const one = dotted();
  if (one && !overlay.draft) {
    const r = shownRect(one, now);
    if (isGrid(one) && cell.id === one.id) {
      // The cell that buttons and keys are about.
      const g = grid(one), n = cell.row;
      c.lineWidth = 2.5 / z;
      if (n < 0) c.strokeRect(r.x, r.y, r.w, g.ys[0]!);
      else if (g.ys[n + 1] && g.xs[cell.column + 1]) c.strokeRect(r.x + g.xs[cell.column]!, r.y + g.ys[n]!, g.xs[cell.column + 1]! - g.xs[cell.column]!, g.ys[n + 1]! - g.ys[n]!);
    }
    for (const k of dotsOf(one, r)) {
      // A small station with a plus: a click makes the next item there, a drag pulls an arrow.
      const [x, y] = plusAt(one, r, k);
      const on = overlay.dot === k, arm = 3.8 / z;
      c.beginPath();
      c.arc(x, y, (on ? 11 : 8.5) / z, 0, 7);
      c.fillStyle = on ? color : paint.badge.back;
      c.fill();
      c.lineWidth = 1.8 / z;
      c.stroke();
      c.beginPath();
      c.moveTo(x - arm, y);
      c.lineTo(x + arm, y);
      c.moveTo(x, y - arm);
      c.lineTo(x, y + arm);
      c.strokeStyle = on ? paint.badge.back : color;
      c.lineCap = "round";
      c.stroke();
      c.strokeStyle = color;
    }
  }
}

function knob(p: Point, r: number): void {
  c.beginPath();
  c.arc(p[0], p[1], r / view.zoom, 0, 7);
  c.fillStyle = paint.badge.back;
  c.fill();
  c.strokeStyle = personColor();
  c.lineWidth = 2.5 / view.zoom;
  c.stroke();
}

/** The routes last drawn, for finding what is under the pointer. */
export let drawnWays = new Map<string, Route>();

export function render(now: number): void {
  const d = canvas.width / innerWidth, z = view.zoom;
  const w = innerWidth / z, h = innerHeight / z;
  c.setTransform(d, 0, 0, d, 0, 0);
  c.globalAlpha = 1;
  c.clearRect(0, 0, innerWidth, innerHeight);
  c.save();
  place();
  if (here.inside) outside();
  // Coming near to a box with something in it, everything else steps back, and the dots of its inside take over.
  const ahead = opened.size ? undefined : [...items.values()].find((i) => inner.has(i.id) && covers(i) > 0.62 && has(i, view.x + w / 2, view.y + h / 2)), dim = ahead ? back(covers(ahead)) : 1, walled = ahead ? wallOf(ahead, covers(ahead)) : 1;
  c.globalAlpha = walled;
  dots(inOrder());
  if (ahead) as(ahead, ahead, () => (c.globalAlpha = 1 - walled, dots([])));
  c.restore();
  place();

  let ways = allRoutes();
  if (sliding() || overlay.draft) {
    const shown = new Map(items);
    for (const i of items.values()) {
      const r = shownRect(i, now);
      if (r !== i) shown.set(i.id, { ...i, ...r });
    }
    if (overlay.draft) shown.set(overlay.draft.id, overlay.draft);
    ways = routesWith(shown);
  }
  drawnWays = ways;
  const seen = { x: view.x - 40, y: view.y - 40, w: w + 80, h: h + 80 };
  const draw = (i: Item) => {
    const start = arrivals.get(i.id);
    if (start !== undefined && start > now) return;
    const part = start === undefined ? 1 : ease(Math.min(1, (now - start) / ARRIVE));
    c.globalAlpha = (app.onlyOpen && !isOpen(i) && !inner.get(i.id)?.open ? 0.16 : 1) * (i === ahead ? 1 : ahead ? dim * whole(allOf(i, ways.get(i.id)), covers(ahead)) : 1) * (overlay.sinks && selection.has(i.id) ? 0.3 : 1) * (i.maybe ? 0.62 : 1) * (overlay.walk && !overlay.walk.has(i.id) ? 0.13 : 1);
    if (i.kind === "arrow") {
      const r = ways.get(i.id);
      const box = r && around(r.points.map(([x, y]) => ({ x: x - 100, y: y - 40, w: 200, h: 80 })));
      if (r && touches(box!, seen)) arrow(i, r, part);
      return;
    }
    const r = shownRect(i, now);
    if (!touches({ x: r.x - 40, y: r.y - 40, w: r.w + 60, h: r.h + 70 }, seen)) return;
    if (part < 1) {
      c.save();
      c.globalAlpha *= part;
      const s = 0.8 + 0.2 * landing((now - start!) / ARRIVE), cx = r.x + r.w / 2, cy = r.y + r.h / 2;
      c.translate(cx, cy);
      c.scale(s, s);
      c.translate(-cx, -cy);
      thing(i, r);
      c.restore();
    } else if (r !== i && Math.abs(r.w / i.w - r.h / i.h) < 0.02 && r.w < i.w * 0.98) {
      // It grows out of its box: as a whole, so that its words do not run anew in every frame.
      c.save();
      c.translate(r.x, r.y);
      c.scale(r.w / i.w, r.h / i.h);
      c.translate(-i.x, -i.y);
      thing(i, i);
      c.restore();
    } else thing(i, r);
    const glow = glows.get(i.id);
    if (glow !== undefined && now > glow) {
      c.save();
      c.globalAlpha = Math.max(0, 1 - (now - glow) / GLOW);
      c.strokeStyle = paint.accent.top.slice(0, 7);
      c.lineWidth = 3.5;
      outline(i.kind === "text" || i.kind === "pen" ? "box" : i.kind, i.kind === "box" ? i.shape : "rounded", r, -4);
      c.stroke();
      c.restore();
    }
  };
  withWordsOnTop(() => { for (const i of inOrder()) draw(i); });
  c.globalAlpha = 1;
  if (!app.onlyOpen && !overlay.walk) legend();
  if (overlay.draft) {
    c.globalAlpha = 1;
    if (overlay.draft.kind === "arrow") {
      const r = ways.get(overlay.draft.id);
      if (r) arrow(overlay.draft, r);
    } else thing(overlay.draft, overlay.draft);
  }
  c.globalAlpha = 1;
  if (!overlay.quiet && !overlay.sinks) chosen(now, ways);
  if (!sliding()) for (const id of new Set([...(overlay.over ? [overlay.over] : []), ...(selection.size === 1 ? selection : [])])) tellAll(id);
  // Above everything, at full strength.
  if (!app.editing) for (const i of ideas()) if (hasArrived(i.id, now)) offer(i);
  const target = overlay.target && items.get(overlay.target);
  if (target) {
    c.strokeStyle = personColor();
    c.lineWidth = 3 / z;
    const row = overlay.row ? rowRect(target, overlay.row) : null;
    outline(target.kind === "text" || row ? "box" : target.kind, row ? "rectangle" : target.shape, row ?? target, row ? 0 : -5 / z);
    c.stroke();
  }
  if (overlay.guides.length && !overlay.sinks) {
    c.strokeStyle = paint.coral;
    c.lineWidth = 1.2 / z;
    c.beginPath();
    for (const [p, q] of overlay.guides) {
      c.moveTo(...p);
      c.lineTo(...q);
    }
    c.stroke();
  }
  if (overlay.trail.length > 1) {
    c.strokeStyle = personColor();
    c.lineWidth = 4 / z;
    c.lineCap = c.lineJoin = "round";
    c.beginPath();
    overlay.trail.forEach((p, k) => (k ? c.lineTo(...p) : c.moveTo(...p)));
    c.stroke();
  }
  for (const id of overlay.pointed) {
    const i = items.get(id);
    if (!i || i.kind === "arrow") continue;
    c.strokeStyle = personColor();
    c.lineWidth = 3 / z;
    c.setLineDash([2 / z, 6 / z]);
    c.lineCap = "round";
    outline(i.kind === "text" || i.kind === "pen" ? "box" : i.kind, i.kind === "box" ? i.shape : "rounded", shownRect(i, now), -7 / z);
    c.stroke();
    c.setLineDash([]);
  }
  const m = overlay.marquee;
  if (m) {
    c.fillStyle = c.strokeStyle = personColor();
    c.globalAlpha = 0.09;
    c.fillRect(m.x, m.y, m.w, m.h);
    c.globalAlpha = 1;
    c.lineWidth = 1.2 / z;
    c.strokeRect(m.x, m.y, m.w, m.h);
  }
}

