// Words with a little Markdown in them: **bold**, ~~strike~~, ==highlight==, `code`, [links](https://example.com),
// bullets, numbers and checkboxes. Works out the rows and where each piece of text stands. Mirrors src/rich.rs.
import { shown } from "./facts.ts";
import { isLiteral } from "./free.ts";
import { LINE, LOOK, iconLetter, isIcon, plainFace, role, sizeAs, type Item, type Role } from "./look.ts";

export interface Mark {
  bold: boolean;
  strike: boolean;
  high: boolean;
  code: boolean;
  link: string | null;
}
export interface Run {
  text: string;
  mark: Mark;
  /** From the start of the row. */
  x: number;
  w: number;
}
/** What stands before a paragraph of a list: a dot, a checkbox, or a number. */
export type Lead = "dot" | boolean | string;
export interface Row {
  runs: Run[];
  w: number;
  indent: number;
  lead: Lead | null;
  /** Part of a list, which stands on the left also where other words are centred. */
  listed: boolean;
  size: number;
  role: Role;
  /** From the top of the words to the top of this row. */
  y: number;
  /** The paragraph it belongs to. */
  line: number;
}
type Letters = [string, Mark][];

/** "- ", "* ", "[ ] ", "- [x] " or "1. " at the start: what it means and how long it is. */
export function leadOf(t: string): [Lead, number] | null {
  const dash = /^[-*\u2022] /.test(t) ? 2 : 0, rest = t.slice(dash);
  if (rest.startsWith("[ ] ")) return [false, dash + 4];
  if (/^\[[xX]\] /.test(rest)) return [true, dash + 4];
  if (dash) return ["dot", dash];
  const number = t.match(/^(\d{1,2}\.) /);
  return number ? [number[1]!, number[0].length] : null;
}
/** Only addresses that open a page or a letter. */
export const safe = (a: string) => /^(https?:\/\/|mailto:)[^ "<>]*$/.test(a);

const PAIRS = [["**", "bold"], ["~~", "strike"], ["==", "high"], ["`", "code"]] as const;
/** Takes the signs out of a paragraph. One that is not closed, or has a space after it, is only a sign. */
export function inline(text: string): Letters {
  const out: Letters = [];
  let now: Mark = { bold: false, strike: false, high: false, code: false, link: null };
  let at = 0;
  letters: while (at < text.length) {
    const rest = text.slice(at);
    for (const [sign, k] of PAIRS) {
      if (!rest.startsWith(sign) || (now.code && k !== "code")) continue;
      const after = rest.slice(sign.length), end = after.indexOf(sign);
      if (now[k] || (after[0] !== " " && end > 0 && after[end - 1] !== " ")) {
        now = { ...now, [k]: !now[k] };
        at += sign.length;
        continue letters;
      }
    }
    if (!now.code) {
      // [words](address), or just an address.
      const named = rest.match(/^\[([^[\]]+)\]\(([^)]*)\)/), own = rest.match(/^https?:\/\/[^ "<>)]*/)?.[0].replace(/[.,;:!?]+$/, "");
      const [words, address, long] = named && safe(named[2]!) ? [named[1]!, named[2]!, named[0].length] : own ? [own, own, own.length] : ["", "", 0];
      if (long > 8) {
        const mark = { ...now, link: address };
        for (const c of words) out.push([c, mark]);
        at += long;
        continue;
      }
    }
    // :cloud: is an icon, if there is one by that name.
    const word = now.code ? null : rest.match(/^:([^:]{1,19}):/)?.[1], icon = word && iconLetter(word);
    if (icon) {
      out.push([icon, now]);
      at += word.length + 2;
      continue;
    }
    const c = String.fromCodePoint(rest.codePointAt(0)!);
    out.push([c, now]);
    at += c.length;
  }
  return out;
}

interface Paragraph {
  letters: Letters;
  lead: Lead | null;
  level: number;
  size: number;
  role: Role;
}
function paragraphs(i: Item, first: Role): Paragraph[] {
  const size = sizeAs(i, first), large = i.snug && i.kind === "text" && (i.size === "l" || i.size === "xl"), box = i.kind === "box" || large, caption = i.snug && i.shape === "frame";
  const none: Mark = { bold: false, strike: false, high: false, code: false, link: null };
  let named = box;
  return shown(i).split("\n").map((t, n) => {
    if (i.kind === "section" || i.kind === "arrow" || isLiteral(i)) return { letters: [...t].map((c) => [c, none]), lead: null, level: 0, size, role: first };
    const spaces = t.length - t.replace(/^ +/, "").length, lead = leadOf(t.slice(spaces));
    // A box is a name in bold with short lines under it, unless it starts with a list.
    named &&= n > 0 || !lead;
    const under = box && (n > 0 || !named);
    let words = lead ? t.slice(spaces + lead[1]) : t;
    // `Check: a person who looks` in a note: the word that is explained stands out.
    if (!n && i.snug && i.kind === "note" && !words.includes("**")) {
      const cut = words.indexOf(": "), w = words.slice(0, Math.max(0, cut));
      if (cut >= 0 && w.split(" ").length <= 4 && [...w].length <= 32 && !/[`[=~"]/.test(w)) words = `**${w}** ${words.slice(cut + 2)}`;
    }
    let letters = inline(words);
    // A finished task is crossed out. In a table a tick means yes.
    if (lead?.[0] === true && i.id !== "cell") letters = letters.map(([c, m]) => [c, m.strike ? m : { ...m, strike: true }]);
    return { letters, lead: lead && lead[0], level: lead ? Math.min(3, Math.floor(spaces / 2)) : 0, size: caption ? 14 : under && named ? (large ? 15.5 : LOOK.under[i.size] * (i.letters ? size / LOOK.sizes.box[i.size] : 1)) : size, role: caption ? "under" : !under ? first : named ? "under" : "words" };
  });
}

/** Code between other words is a little smaller, as its letters are wide. */
export const CODE = 0.94;
/** Room for the sign of a list, and for each level of it, in letter sizes. */
const LEAD = 1.4;
const same = (a: Mark, b: Mark) => a === b || (a.bold === b.bold && a.strike === b.strike && a.high === b.high && a.code === b.code && a.link === b.link);

/** `first` for words that have another part to play than usual, such as those in a table. */
export function rows(i: Item, room: number, first: Role = role(i)): Row[] {
  const out: Row[] = [], all = paragraphs(i, first);
  let y = 0;
  for (const [n, p] of all.entries()) {
    const l = p.letters, sum = new Array<number>(l.length + 1);
    sum[0] = 0;
    for (let k = 0; k < l.length; k++) {
      const [c, m] = l[k]!;
      sum[k + 1] = sum[k]! + plainFace(m.code ? "code" : i.font, p.role, m.bold).wide(c) * p.size * (m.code ? CODE : 1);
    }
    const indent = p.lead === null ? 0 : Math.round(LEAD * (p.level + 1) * p.size * 100) / 100;
    const max = isLiteral(i) ? Infinity : room - indent + 0.01, wide = (a: number, b: number) => sum[b]! - sum[a]!;
    const lines: [number, number][] = [];
    let line: [number, number] | null = null;
    for (let start = 0; start <= l.length;) {
      let end = start;
      while (end < l.length && l[end]![0] !== " ") end++;
      const joined: number = line ? line[0] : start;
      if (wide(joined, end) <= max) line = !line && start === end ? null : [joined, end];
      else {
        if (line) lines.push(line);
        // A word that is too long for a row is cut where it has to be.
        let from = start;
        for (let k = start; k < end; k++) {
          if (k > from && wide(from, k + 1) > max) {
            lines.push([from, k]);
            from = k;
          }
        }
        line = [from, end];
      }
      start = end + 1;
    }
    lines.push(line ?? [0, 0]);
    for (const [k, [a, b]] of lines.entries()) {
      const runs: Run[] = [];
      for (let q = a; q < b; q++) {
        const [c, mark] = l[q]!, r = runs[runs.length - 1];
        if (r && same(r.mark, mark) && isIcon(r.text[0]!) === isIcon(c)) {
          r.text += c;
          r.w = wide(a, q + 1) - r.x;
        } else runs.push({ text: c, mark, x: wide(a, q), w: wide(q, q + 1) });
      }
      out.push({ runs, w: wide(a, b), indent, lead: k === 0 ? p.lead : null, listed: p.lead !== null, size: p.size, role: p.role, y, line: n });
      y += p.size * LINE;
    }
  }
  return out;
}
/** How high rows are together. */
export const height = (r: Row[]) => (r.length ? r[r.length - 1]!.y + r[r.length - 1]!.size * LINE : 0);
/** The widest line when nothing is broken. */
export const natural = (i: Item, first?: Role) => Math.max(0, ...rows(i, 1e9, first).map((r) => r.indent + r.w));
