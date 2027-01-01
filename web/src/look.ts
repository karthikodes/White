// Sizes and letter widths, from the same files the program reads. Mirrors src/look.rs. Colours are in paint.ts.
import { height, rows } from "./rich.ts";
import { isChart } from "./chart.ts";
import { leastHigh } from "./plot.ts";
import { grid } from "./table.ts";
import { isLayer, layerHeight, layerInsets } from "./layers.ts";
import { isLiteral, letters, high, roleOf } from "./free.ts";
import { SMALL, headingSize, figuresWide, isTitle, pillOf, snugSides, snugTitle } from "./snug.ts";
import icons from "../../shared/icons.json" with { type: "json" };
import data from "../../shared/look.json" with { type: "json" };
import widths from "../../shared/metrics.json" with { type: "json" };

export type Kind = "box" | "text" | "note" | "section" | "arrow" | "pen" | "image" | "table" | "legend" | "drawing";
export type Heads = "end" | "both" | "none";
export type Shape = "rounded" | "rectangle" | "ellipse" | "diamond" | "pill" | "cylinder" | "frame" | "layer" | "block" | "neurons";
export type Style = "fill" | "outline" | "dashed" | "bare"
  // How a table is shown as a chart.
  | "bars" | "columns" | "stacked" | "line" | "share" | "ring" | "dots" | "waterfall" | "number" | "compare" | "chart"
  // These are drawn by ECharts, in the program.
  | "funnel" | "sankey" | "heatmap" | "radar" | "treemap" | "sunburst" | "candles" | "boxplot" | "gauge" | "custom";
export type Size = "s" | "m" | "l" | "xl";
export type Font = "plain" | "hand" | "code";
export type Meaning = "idea" | "step" | "system" | "pain" | "decision" | "question" | "task";
export type State = "works" | "partly" | "suggested" | "later";
export type Point = [number, number];

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface Item extends Rect {
  id: string;
  kind: Kind;
  /** The box it lives in, or null for the page itself. */
  inside: string | null;
  /** The box whose inside this one has, too. The inside is there only once. */
  same: string | null;
  shape: Shape;
  text: string;
  color: string;
  style: Style;
  size: Size;
  font: Font;
  /** `null` is the usual one: centred in a box, on the left elsewhere. */
  align: "left" | "center" | "right" | null;
  meaning: Meaning | null;
  /** How far it is: works today, partly, suggested, later. */
  state: State | null;
  /** The name of a small icon at its corner. */
  icon: string;
  /** How often it is there, in a row. 0 where nobody says so. */
  times: number;
  /** Numbers about it, by name, as they are written: size, 4 GB. */
  facts: Record<string, string> | null;
  done: boolean | null;
  /** Only suggested by an agent, and no part of the board until somebody keeps it. */
  maybe: boolean;
  from: string | null;
  to: string | null;
  start: Point | null;
  end: Point | null;
  points: number[];
  /** How wide the columns of a table are, compared with each other. */
  cols: number[];
  /** A line across a chart: `20`, or `20: Break even`. */
  goal: string;
  /** For a chart that ECharts draws: what is laid over its description, as JSON. */
  with: string;
  /** For an arrow at a row of a table: the words of its first cell. */
  from_row: string;
  to_row: string;
  /** Its place and size are as somebody said. See FREE.md and src/model.rs for these. */
  exact: boolean;
  fill: string;
  line: string;
  letters: string;
  round: number | null;
  opacity: number;
  path: string;
  sent: string;
  /** Laid out and drawn the compact way. See COMPACT.md. */
  snug: boolean;
  /** A person has put it where it is. */
  by_hand: boolean;
  /** Its number among steps, `3`, or `3/5` in a list. The program works it out. */
  no: string;
  /** The colour it has as long as nobody has said one. The program works it out. */
  hue: string;
  /** A word or a number at the right. */
  tag: string;
  /** How a section lays out what is in it. */
  lay: string;
  heads: Heads;
  src: string;
  z: number;
  by: string;
  edited_by: string;
}
export type Fields = Partial<Item>;

export const LOOK = data;
export const SHAPES: Shape[] = ["rounded", "rectangle", "pill", "ellipse", "diamond", "cylinder", "layer", "block", "neurons"];
export const MEANINGS = Object.keys(data.meanings) as Meaning[];
export const COLORS = data.colors;
export const STATES = Object.keys(data.states) as State[];
export const ICONS = icons.paths as Record<string, string>;
export const ICON_WORDS = icons.words as Record<string, string>;
const iconNames = Object.keys(ICONS).sort();
/** Icons stand in the words as letters that no language uses. */
export const isIcon = (c: string) => c >= "\ue000" && c <= "\ue0ff";
export const iconLetter = (word: string): string | null => {
  const n = iconNames.indexOf(ICON_WORDS[word.toLowerCase()] ?? word.toLowerCase());
  return n < 0 ? null : String.fromCharCode(0xe000 + n);
};
export const iconOf = (c: string) => ICONS[iconNames[c.charCodeAt(0) - 0xe000]!] ?? "";
/** How wide an icon between words is. */
export const ICON = 1.3;
export const LINE = data.lineHeight;

/** Whether what somebody makes now is of the compact kind: on a compact board. What comes from elsewhere says it itself. */
export const born = { snug: false };
export function blank(id: string, kind: Kind): Item {
  return {
    id, kind, inside: null, same: null, shape: "rounded", x: 0, y: 0, w: 144, h: born.snug && kind === "box" ? 44 : 72, text: "",
    color: "ink", style: kind === "box" || kind === "note" ? "outline" : "fill", size: "m", font: "plain", align: null,
    meaning: null, state: null, icon: "", times: 0, facts: null, done: null, maybe: false, from: null, to: null, start: null, end: null, points: [], cols: [], goal: "", with: "", from_row: "", to_row: "", exact: false, fill: "", line: "", letters: "", round: null, opacity: 1, path: "", sent: "", snug: born.snug && !["legend", "drawing", "pen"].includes(kind), by_hand: false, no: "", hue: "", tag: "", lay: "", heads: kind === "pen" ? "none" : "end", src: "", z: 0, by: "", edited_by: "",
  };
}

/** The colour one sees: the one somebody gave it, or else that of its step or its part. */
export const hueOf = (i: { color: string; hue?: string }): string => (i.color === "ink" && i.hue ? i.hue : i.color);
/** From 0 to 1 between two values, softly at both ends. */
export const between = (from: number, to: number, v: number) => { const t = Math.max(0, Math.min(1, (v - from) / (to - from))); return t * t * (3 - 2 * t); };
/** What an item is called: the first line in a box and a table, all words elsewhere. */
export const nameOf = (i: Item) => (i.kind === "box" || i.kind === "table" ? i.text.split("\n", 1)[0]! : i.text);
export const isOpen = (i: Item) => !i.maybe && (i.done === null ? i.meaning !== null && data.open.includes(i.meaning) : !i.done);

export const fontSize = (kind: Kind, size: Size): number => data.sizes[kind === "box" ? "box" : kind === "section" ? "title" : kind === "arrow" ? "label" : "text"][size];
/** The names of sections, of tables and of boxes that stand open have one size, so that they are on one line beside each other. */
export function sizeAs(i: Item, first: Role): number {
  const own = letters(i)?.[0];
  if (own !== undefined) return own;
  if (i.snug) {
    if (i.id === "cell" || i.kind === "section") return headingSize(i);
    if (i.kind === "text" && (i.size === "xl" || i.size === "l")) return i.size === "xl" ? 36 : 21;
  }
  return fontSize(first === "heading" && i.id === "cell" ? "section" : i.kind, i.size);
}
/** The signs of an item: whether it is done, what it means, its own icon. */
export function signsOf(i: Item): string[] {
  const all: string[] = [];
  if (i.done) all.push(LOOK.done);
  // Coral says it already.
  else if (i.meaning && !(i.meaning === "pain" && i.icon)) all.push(LOOK.meanings[i.meaning]);
  if (i.icon) all.push(ICONS[i.icon] ?? "");
  return all;
}
/** What some words are for. The look decides which letters they get. */
export type Role = "name" | "under" | "words" | "heading" | "label" | "head" | "hurts";
export function role(i: Item): Role {
  const own = letters(i);
  if (own) return roleOf(own[1]);
  if (i.kind === "box") return "name";
  if (i.kind === "section") return "heading";
  if (i.kind === "arrow") return "label";
  return i.kind === "text" && (i.size === "l" || i.size === "xl") ? (i.snug ? "name" : "heading") : "words";
}

/** One font file: how wide its letters are, and how far they reach up and down, all for a letter size of 1. */
export interface Face {
  /** For the canvas, without a size: `700 #px "White Glass"`. */
  css(size: number): string;
  family: string;
  weight: string;
  up: number;
  down: number;
  wide(c: string): number;
}
const order = new Map([...widths.letters].map((c, k) => [c, k])), made = new Map<string, Face>();
/** A font by its name in shared/metrics.json, such as `glass-700`. */
export function face(name: string): Face {
  let f = made.get(name);
  if (!f) {
    const w = (widths.faces as Record<string, { up: number; down: number; wide?: number[]; every?: number }>)[name]!, [kind, weight] = name.split("-") as [string, string];
    const family = `"White ${kind[0]!.toUpperCase()}${kind.slice(1)}", sans-serif`;
    f = {
      up: w.up, down: w.down, family, weight, css: (size) => `${weight} ${size}px ${family}`,
      wide(c) {
        if (isIcon(c)) return ICON;
        const k = order.get(c), known = k === undefined ? 0 : (w.every ?? w.wide![k]!);
        if (known) return known / 1000;
        const n = c.codePointAt(0)!;
        if (n < 0x20 || (n >= 0x200b && n <= 0x200f) || (n >= 0xfe00 && n <= 0xfe0f)) return 0;
        return (n >= 0x1100 && n <= 0x11ff) || (n >= 0x2600 && n <= 0x27bf) || (n >= 0x2e80 && n <= 0xffff) || (n >= 0x1f000 && n <= 0x3ffff) ? 1 : 0.58;
      },
    };
    made.set(name, f);
  }
  return f;
}
/** The letters lines are broken with. They are those of the Glass look: a board keeps its lines whatever it is looked at in. */
export function plainFace(font: Font, r: Role, bold: boolean): Face {
  const strong = bold || r === "name" || r === "hurts";
  if (font !== "plain") return face(`${font}-${strong ? 700 : 500}`);
  return face(strong ? "glass-700" : r === "heading" ? "head-500" : r === "label" ? "glass-500" : "glass-400");
}
export function textWidth(text: string, size: number, r: Role): number {
  const f = plainFace("plain", r, false);
  let units = 0;
  for (const c of text) units += f.wide(c);
  return units * size;
}

export function wrap(text: string, max: number, size: number, r: Role): string[] {
  const lines: string[] = [];
  for (const paragraph of text.split("\n")) {
    let line = "";
    for (const word of paragraph.split(" ")) {
      const joined = line === "" ? word : `${line} ${word}`;
      if (textWidth(joined, size, r) <= max + 0.01) {
        line = joined;
        continue;
      }
      if (line !== "") {
        lines.push(line);
        line = "";
      }
      for (const c of word) {
        if (line !== "" && textWidth(line + c, size, r) > max + 0.01) {
          lines.push(line);
          line = "";
        }
        line += c;
      }
    }
    lines.push(line);
  }
  return lines;
}

export interface Label {
  lines: string[];
  size: number;
  w: number;
  h: number;
}
const labels = new WeakMap<Item, { key: string; label: Label | null }>();
/** The words on an arrow: lines, letter size, and the room they take. */
export function labelOf(arrow: Item): Label | null {
  const key = `${arrow.size}|${arrow.snug}|${arrow.text}`;
  const old = labels.get(arrow);
  if (old?.key === key) return old.label;
  let label: Label | null = null;
  if (arrow.text.trim() && arrow.snug) {
    const [w, h] = pillOf(arrow.text);
    label = { lines: [arrow.text.replaceAll("\n", " ")], size: SMALL, w, h };
  } else if (arrow.text.trim()) {
    const size = fontSize("arrow", arrow.size), lines = wrap(arrow.text, 190, size, "label");
    label = { lines, size, w: Math.max(...lines.map((t) => textWidth(t, size, "label"))) + 14, h: lines.length * size * LINE + 4 };
  }
  labels.set(arrow, { key, label });
  return label;
}

/** The next step of a grid. The dots of the board are 24 apart, and things begin and end on them or half way between. */
export const up = (v: number, step: number) => Math.ceil((v - 0.05) / step) * step;
/** The nearest place on it. */
export const onGrid = (v: number) => Math.round(v / 12) * 12;
const names = new WeakMap<Item, { key: string; r: Rect }>();
/** The words over a section, which stand outside, above the line. */
export function title(i: Item): Rect {
  const key = `${i.snug}|${i.x}|${i.y}|${i.w}|${i.size}|${i.text}`, old = names.get(i);
  if (old?.key === key) return old.r;
  if (i.snug) {
    const r = snugTitle(i);
    names.set(i, { key, r });
    return r;
  }
  const size = fontSize(i.kind, i.size), lines = i.text.trim() ? wrap(i.text, Math.max(60, i.w - 8), size, "heading") : [], high = lines.length ? up(lines.length * size * LINE + 5, 12) : 0;
  const r = { x: i.x + 4, y: i.y - high, w: Math.max(0, ...lines.map((t) => textWidth(t, size, "heading"))), h: Math.max(0, high - 6) };
  names.set(i, { key, r });
  return r;
}
/** The middle of the last line of the name of a section, and how far that line reaches from the left end of the frame. 0 without a name. */
export function lastLine(i: Item): [y: number, reach: number] {
  if (i.snug) {
    const t = snugTitle(i);
    return [t.y + t.h / 2, t.x + t.w - i.x];
  }
  const size = fontSize(i.kind, i.size), lines = i.text.trim() ? wrap(i.text, Math.max(60, i.w - 8), size, "heading") : [], over = lines.length ? up(lines.length * size * LINE + 5, 12) : 0;
  return [i.y - over + (lines.length - 0.5) * size * LINE, lines.length ? 4 + textWidth(lines[lines.length - 1]!, size, "heading") : 0];
}
/** The name of a box that stands open: inside its wall, at the top left. src/look.rs has the same. */
export const wallName = (i: Item): Rect => ({ x: i.x + 26, y: i.y + 12, w: Math.min(textWidth(i.text.split("\n", 1)[0]!, fontSize("section", "m"), "heading"), i.w - 52), h: 30 });
/** All the room an item takes, a section with its name. */
export const outer = (i: Item): Rect => {
  if (i.kind !== "section" || i.snug || !i.text.trim()) return i;
  const over = i.y - title(i).y;
  return { x: i.x, y: i.y - over, w: i.w, h: i.h + over };
};

export const lid = (r: Rect) => Math.min(Math.max(6, Math.min(15, r.w * 0.07)), r.h * 0.2);

/** Space between an item's edge and its words: left and right, top, bottom. */
export function insets(i: Item, r: Rect = i): [number, number, number] {
  if (i.kind === "note") return [16, 14, 14];
  if (i.kind !== "box") return [0, 0, 0];
  if (isLayer(i)) return layerInsets(i, r);
  switch (i.shape) {
    case "pill": return [Math.min(r.h / 2, 26), 12, 12];
    case "ellipse": return [r.w * 0.147 + 4, r.h * 0.147 + 2, r.h * 0.147 + 2];
    case "diamond": return [r.w * 0.25, r.h * 0.25, r.h * 0.25];
    case "cylinder": return [14, lid(r) * 2 + 9, lid(r) + 8];
    default: return [14, 13.75, 13.75];
  }
}

/** The same with a left and a right that may differ: left, right, top, bottom. */
export function sidesOf(i: Item, r: Rect = i): [number, number, number, number] {
  const own = snugSides(i);
  if (own) return own;
  const [side, top, bottom] = insets(i, r);
  return [side, side, top, bottom];
}

export function heightFor(i: Item): number {
  // A chart is as high as somebody made it.
  if (isChart(i)) return Math.max(i.h, leastHigh(i));
  if (i.kind === "table") return Math.ceil(grid(i).ys.at(-1)!);
  if (isLiteral(i)) return high(i.text, letters(i)![0]);
  if (isLayer(i)) return layerHeight(i);
  const [left, right, top, bottom] = sidesOf(i, { x: 0, y: 0, w: i.w, h: 1000 }), title = isTitle(i);
  let words = height(rows(i, i.w - left - right - (title ? figuresWide(i) : 0)));
  if (title && Object.keys(i.facts ?? {}).length) words = Math.max(words, 48);
  if (i.kind === "box" && i.shape === "ellipse") return Math.ceil((words + 4) / 0.706);
  if (i.kind === "box" && i.shape === "diamond") return Math.ceil(words * 2);
  return Math.ceil(i.kind === "box" || i.kind === "note" ? words + top + bottom : words);
}

export const penWidth = (s: Size) => ({ s: 2, m: 3.5, l: 7, xl: 13 })[s];
