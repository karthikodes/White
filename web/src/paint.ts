// The looks: Glass by day and by night, and Notebook. shared/looks.json has every colour, line and shadow. What an item wears
// is worked out here, in the same way as in src/paint.rs. A test keeps the two equal.
import file from "../../shared/looks.json" with { type: "json" };
import { face, plainFace, type Face, type Font, type Item, type Role } from "./look.ts";

/** How far it lies below, how soft it is, how much larger than the shape, its colour. */
export type Shadow = [down: number, blur: number, spread: number, color: string];
/** A body with its edge. Colours may have two more digits for how much shows through. */
export interface Body {
  top: string;
  low: string;
  edge: string;
  width: number;
  dash: boolean;
  /** A line of light inside the upper edge. */
  light: string;
  shadow: Shadow[];
  /** The name, and what stands under it. */
  text: string;
  second: string;
}
export interface Badge {
  back: string;
  ink: string;
  ring: string;
  shadow: Shadow;
}
export type LookName = keyof typeof file;
export type Paint = (typeof file)[LookName] & { key: LookName };
export const LOOKS = Object.fromEntries(Object.entries(file).map(([key, l]) => [key, { ...l, key }])) as unknown as Record<LookName, Paint>;

/** What the board is painted with now. */
export let paint: Paint = LOOKS.day;
export function setPaint(p: Paint): void {
  paint = p;
  known.clear();
}

const channels = (hex: string) => [1, 3, 5].map((k) => parseInt(hex.slice(k, k + 2), 16));
/** Keeps how much shows through the first. */
export function mix(a: string, b: string, share: number): string {
  const [p, q] = [channels(a), channels(b)];
  return ("#" + p.map((v, k) => Math.max(0, Math.min(255, Math.round(v + (q[k]! - v) * share))).toString(16).padStart(2, "0")).join("") + a.slice(7)).toUpperCase();
}
function brightness(hex: string): number {
  const l = channels(hex).map((v) => ((v /= 255) <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * l[0]! + 0.7152 * l[1]! + 0.0722 * l[2]!;
}
function contrast(a: string, b: string): number {
  const [p, q] = [brightness(a), brightness(b)];
  return (Math.max(p, q) + 0.05) / (Math.min(p, q) + 0.05);
}
/** Moves a colour towards the colour of the words, only as far as it takes to stand out from all of these. */
function until(color: string, text: string, least: number, from: string[]): string {
  for (let k = 0; k < 40 && from.some((b) => contrast(color, b) < least); k++) color = mix(color, text, 0.08);
  return color;
}

/** Worked out once for each colour and look. */
const known = new Map<string, unknown>();
function once<T>(key: string, make: () => T): T {
  if (!known.has(key)) known.set(key, make());
  return known.get(key) as T;
}
const grounds = () => [...paint.fade, paint.board, ...paint.clouds.map((c) => c[5] as string)];
/** The quiet version of a colour of the palette, or of somebody's own `#hex`. */
export const tone = (color: string): string => once(`t${color}`, () => (paint.tones as Record<string, string>)[color] ?? mix(color.toUpperCase(), paint.text, 0.15));
/** Words in a colour, on the board. */
export const inWords = (color: string): string => (color === "ink" ? paint.text : once(`w${color}`, () => until(tone(color), paint.text, 4.5, grounds())));
/** An arrow or a pen stroke. */
export const inLine = (color: string): string => (color === "ink" ? paint.line : once(`l${color}`, () => until(tone(color), paint.text, 3, grounds())));
/** A full body in a colour. */
export const full = (color: string): string => once(`f${color}`, () => until(mix(tone(color), paint.full.to, paint.full.share), paint.full.to, 4.6, [paint.full.text]));
/** A light wash of a colour, for rows and columns. */
export const wash = (color: string): string => tone(color).slice(0, 7) + (paint.dark ? "38" : "2E");
/** A box that is ticked, and the tick in it. */
export const tickInks = (): [string, string] => [paint.accent.low.slice(0, 7), paint.accent.text];
/** A colour of a chart by its name in plot.ts: a series, a colour of the palette, or `on` one of them for words. */
export const chartInk = (ink: string): string => once(`c${ink}`, () => {
  if (ink.startsWith("on ")) {
    const c = chartInk(ink.slice(3));
    return contrast("#FFFFFF", c) >= contrast("#1D1A14", c) ? "#FFFFFF" : "#1D1A14";
  }
  const { chart } = paint;
  if (ink === "text" || !ink) return paint.text;
  if (ink === "soft") return paint.second;
  if (ink === "hurts") return paint.coral;
  if (ink === "one" || ink === "rest" || ink === "down" || ink === "up") return chart[ink];
  return /^s\d$/.test(ink) ? chart.series[Number(ink[1])]! : inLine(ink);
});
/** How a state or a colour looks in a legend: body, edge, shadow. */
export const chipInks = (what: string): string[] => (paint.chips as Record<string, string[]>)[what] ?? [tone(what).slice(0, 7), "", ""];

export const hurting = (i: Item) => i.meaning === "pain" && !i.done;
type Worn = Pick<Item, "kind" | "style" | "color" | "state" | "meaning" | "done"> & { maybe?: boolean };
/** What a box or a note wears. How far a thing is shows in its body, a colour is only a tint, and coral is for what hurts. */
export const bodyOf = (i: Worn): Body => once(`b${i.kind}|${i.style}|${i.color}|${i.state}|${i.maybe ? "?" : ""}|${i.meaning === "pain" && !i.done}`, () => {
  const p = paint, filled = i.style === "fill" && i.color !== "ink", plain = i.state !== "later" && i.state !== "suggested";
  const from: Partial<Body> = i.state === "later" ? p.later as unknown as Body : i.state === "suggested" || (i.kind === "box" && i.style === "fill" && !filled) ? p.accent as unknown as Body : p.box as unknown as Body;
  const b: Body = { top: "", low: "", edge: "", width: 1, light: "", shadow: [], text: p.text, second: p.second, ...from, dash: !!i.maybe || i.style === "dashed" || i.state === "later" || i.state === "partly" };
  if (b.dash && plain) [b.edge, b.width] = [p.later.edge, p.later.width];
  if (plain && filled) {
    const c = full(i.color);
    b.top = b.low = c;
    b.text = p.full.text;
    b.second = until(mix(p.full.text, c, 0.2), p.full.text, 4.5, [c]);
    b.edge = b.dash ? tone(i.color) : p.full.edge;
  } else if (plain && i.color !== "ink") {
    const t = tone(i.color);
    [b.top, b.low] = [mix(b.top, t, p.tint), mix(b.low, t, p.tint)];
    if (!p.drawn || b.dash) b.edge = mix(b.edge, t, 0.45);
  }
  if (i.meaning === "pain" && !i.done) {
    [b.edge, b.width] = [p.hurts.edge, p.hurts.width];
    if (plain) b.shadow = p.hurts.shadow as Shadow[];
  }
  return b;
});
/** The round badge at the corner of an item. */
export const badgeOf = (i: Worn): Badge => once(`g${i.color}|${i.state}|${i.meaning === "pain" && !i.done}`, () => {
  const p = paint, hurts = i.meaning === "pain" && !i.done;
  const b = { ...(hurts ? p.badge_hurts : i.state === "later" ? p.badge_later : p.badge), shadow: p.badge.shadow as Shadow };
  if (i.color !== "ink" && !hurts) b.ink = until(tone(i.color), p.dark ? "#000000" : p.text, 3, [b.back]);
  return b;
});
/** The letters for some words, how much larger they are than those lines are broken with, and how much lower they stand. */
export const faceOf = (font: Font, r: Role, bold: boolean) => faceIn(paint, font, r, bold);
/** The same in any look. */
export function faceIn(look: Paint, font: Font, r: Role, bold: boolean): [face: Face, size: number, lower: number] {
  if (font !== "plain") return [plainFace(font, r, bold), 1, 0];
  const [name, size, lower] = look.type[bold && r !== "name" && r !== "hurts" ? "bold" : r] as [string, number, number?];
  return [face(name), size, lower ?? 0];
}
