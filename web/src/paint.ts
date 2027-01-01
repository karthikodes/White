// The looks: Glass by day and by night, and Notebook. shared/looks.json has every colour, line and shadow. What an item wears
// is worked out here, in the same way as in src/paint.rs. A test keeps the two equal.
import { penOf } from "./free.ts";
import file from "../../shared/looks.json" with { type: "json" };
import { hueOf, face, plainFace, type Face, type Font, type Item, type Role } from "./look.ts";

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
/** What only a palette has: bodies and panes with a little depth. */
export interface Deep { base: string; mix: number; pan: string; edge: string; light: string; shadow: Shadow[]; pill: string; pill_ink: string }
export type Paint = (typeof file)[LookName] & { key: LookName; deep?: Deep };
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
export function brightness(hex: string): number {
  const l = channels(hex).map((v) => ((v /= 255) <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * l[0]! + 0.7152 * l[1]! + 0.0722 * l[2]!;
}
export function contrast(a: string, b: string): number {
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
export function once<T>(key: string, make: () => T): T {
  if (!known.has(key)) known.set(key, make());
  return known.get(key) as T;
}
const grounds = () => [...paint.fade, paint.board, ...paint.clouds.map((c) => c[5] as string)];
/** The quiet version of a colour of the palette, or of somebody's own `#hex`. */
export const tone = (color: string): string => once(`t${color}`, () => (paint.tones as Record<string, string>)[color] ?? mix(color.toUpperCase(), paint.text, 0.15));
/** Words in a colour, on the board. */
export const inWords = (color: string): string => (color === "ink" ? paint.text : once(`w${color}`, () => until(tone(color), paint.text, paint.deep ? 5.2 : 4.5, grounds())));
/** The strong colour of a thing, and what can be read on it. */
export const strongOf = (color: string): readonly [string, string] => once(`s${color}`, () => {
  const dark = paint.deep?.base ?? "";
  if (color === "ink" && dark) return [mix(dark, paint.text, 0.24), paint.text] as const;
  let v = color === "ink" ? mix(paint.line, paint.text, 0.25).slice(0, 7) : tone(color).slice(0, 7);
  // By day white words stand on it, so it is as dark as they need.
  while (!paint.dark && !paint.drawn && contrast("#FFFFFF", v) < 4.6) v = mix(v, "#000000", 0.06);
  return [v, dark && contrast(dark, v) >= 4.5 ? dark : inkOn(v)] as const;
});
/** An arrow or a pen stroke. */
export const inLine = (color: string): string => (color === "ink" ? paint.line : once(`l${color}`, () => until(tone(color), paint.text, 3, grounds())));
/** A full body in a colour. */
export const full = (color: string): string => once(`f${color}`, () => until(mix(tone(color), paint.full.to, paint.full.share), paint.full.to, 4.6, [paint.full.text]));
/** The quieter ink beside another one, as quiet as it can be on this colour. */
const quietOn = (ink: string, color: string): string => [0.28, 0.2, 0.12, 0.06].map((much) => mix(ink, color, much)).find((q) => contrast(q, color) >= 4.5) ?? ink;
/** Words that can be read on a colour, whatever it is: 4.5 to 1 at least. */
export const inkOn = (color: string): string => {
  const [white, dark] = ["#FFFFFF", "#1D1A14"].map((ink) => contrast(ink, color)) as [number, number];
  return white >= dark && white >= 4.5 ? "#FFFFFF" : dark >= 4.5 ? "#1D1A14" : white >= 4.5 ? "#FFFFFF" : "#000000";
};
/** A colour an item says itself: White's own ones follow the look, all others are as given. */
export const own = (color: string, line: boolean): string => (color === "ink" ? paint.text : color.startsWith("#") ? color : line ? inLine(color) : full(color));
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
  // Words in the colour of a bar.
  if (ink === "up words" || ink === "down words") return until(ink === "up words" ? chart.up : chart.down, paint.text, 4.8, grounds());
  if (ink === "one" || ink === "rest" || ink === "down" || ink === "up") return chart[ink];
  return /^s\d$/.test(ink) ? chart.series[Number(ink[1])]! : inLine(ink);
});
/** How a state or a colour looks in a legend: body, edge, shadow. */
export const chipInks = (what: string): string[] => (paint.chips as Record<string, string[]>)[what] ?? [tone(what).slice(0, 7), "", ""];

export const hurting = (i: Item) => i.meaning === "pain" && !i.done;
type Worn = Pick<Item, "kind" | "style" | "color" | "state" | "meaning" | "done"> & { hue?: string; maybe?: boolean; fill?: string; line?: string; exact?: boolean };
/** What a box or a note wears. How far a thing is shows in its body, a colour is only a tint, and coral is for what hurts. */
export const bodyOf = (i: Worn): Body => once(`b${i.exact ? "!" : ""}${i.fill ?? ""}|${i.line ?? ""}|${i.kind}|${i.style}|${hueOf(i)}|${i.state}|${i.maybe ? "?" : ""}|${i.meaning === "pain" && !i.done}`, () => {
  const p = paint, filled = i.style === "fill" && hueOf(i) !== "ink", plain = i.state !== "later" && i.state !== "suggested";
  const from: Partial<Body> = i.state === "later" ? p.later as unknown as Body : i.state === "suggested" || (i.kind === "box" && i.style === "fill" && !filled) ? p.accent as unknown as Body : p.box as unknown as Body;
  const b: Body = { top: "", low: "", edge: "", width: 1, light: "", shadow: [], text: p.text, second: p.second, ...from, dash: !!i.maybe || i.style === "dashed" || i.state === "later" || i.state === "partly" };
  if (b.dash && plain) [b.edge, b.width] = [p.later.edge, p.later.width];
  const deep = p.deep;
  if (deep && plain && hueOf(i) !== "ink") {
    const t = tone(hueOf(i));
    [b.top, b.low] = [mix(deep.base, t, deep.mix + 0.12), mix(deep.base, t, deep.mix)];
    b.edge = b.dash ? t : `${t.slice(0, 7)}9E`;
    b.second = until(mix(b.text, b.top, 0.2), b.text, 4.5, [b.top, b.low]);
    if (filled) {
      const [c, ink] = strongOf(hueOf(i));
      [b.top, b.low, b.text] = [c, mix(c, p.text, 0.06), ink];
      b.second = quietOn(ink, b.top);
    }
    [b.light, b.shadow] = [deep.light, deep.shadow];
  } else if (plain && filled) {
    const c = full(hueOf(i));
    b.top = b.low = c;
    b.text = p.full.text;
    b.second = until(mix(p.full.text, c, 0.2), p.full.text, 4.5, [c]);
    b.edge = b.dash ? tone(hueOf(i)) : p.full.edge;
  } else if (plain && hueOf(i) !== "ink") {
    const t = tone(hueOf(i));
    [b.top, b.low] = [mix(b.top, t, p.tint), mix(b.low, t, p.tint)];
    if (!p.drawn || b.dash) b.edge = mix(b.edge, t, 0.45);
  }
  if (i.meaning === "pain" && !i.done) {
    [b.edge, b.width] = [p.hurts.edge, p.hurts.width];
    if (plain) b.shadow = p.hurts.shadow as Shadow[];
  }
  // What somebody said of this one alone. The depth of the look stays, and the words can always be read. As in src/paint.rs.
  if (i.fill === "none" || (i.exact && i.line && !i.fill)) Object.assign(b, { top: "", low: "", light: "", shadow: [], text: p.text, second: p.second });
  else if (i.fill) {
    b.top = b.low = own(i.fill, false);
    const c = b.top.slice(0, 7);
    b.text = inkOn(c);
    b.second = quietOn(b.text, c);
    if (!hurting(i as Item) && !p.drawn) b.edge = mix(c, b.text, 0.18);
  }
  const line = penOf(i.line ?? "");
  if (line) [b.edge, b.width, b.dash] = [own(line.color, true), line.width, line.dash.length > 0];
  else if (i.line || (i.exact && i.fill)) b.edge = "#00000000";
  return b;
});
/** A pane with things on it, such as a section: above, below, and its edge. */
export const paneOf = (color: string): [top: string, low: string, edge: string] => once(`p${color}`, () => {
  const { deep, section, drawn } = paint, t = color === "ink" ? "" : tone(color).slice(0, 7);
  if (!deep) return [section.fill, section.fill, t ? t + (drawn ? "" : "A6") : section.edge];
  return t ? [`${t}26`, `${t}0F`, `${t}73`] : [deep.pan, deep.pan, deep.edge];
});
/** The round badge at the corner of an item. */
export const badgeOf = (i: Worn): Badge => once(`g${hueOf(i)}|${i.state}|${i.meaning === "pain" && !i.done}`, () => {
  const p = paint, hurts = i.meaning === "pain" && !i.done;
  const b = { ...(hurts ? p.badge_hurts : i.state === "later" ? p.badge_later : p.badge), shadow: p.badge.shadow as Shadow };
  if (hueOf(i) !== "ink" && !hurts) b.ink = until(tone(hueOf(i)), p.dark ? "#000000" : p.text, 3, [b.back]);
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
