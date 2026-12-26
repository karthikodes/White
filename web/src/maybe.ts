// What an agent only suggests: pale on the board, with a tick and a cross on it. It is no part of the board until
// somebody keeps it, and one click is enough for either.
import type { Item } from "./look.ts";
import { all, commit, contents, hooks, items, send, version, within } from "./state.ts";

export const YES = "M5 10.5l3.4 3.4L15 6.6", NO = "M6 6l8 8M14 6l-8 8";

let seen = -1, list: Item[] = [];
/** The ones to decide about. What is in a suggested section or box, and arrows at one, go with it. */
export function ideas(): Item[] {
  if (seen === version) return list;
  seen = version;
  const some = [...items.values()].filter((i) => i.maybe), solid = some.filter((i) => i.kind !== "arrow");
  const along = new Set([...solid.filter((i) => i.kind === "section").flatMap(contents), ...within(solid.map((i) => i.id))].map((i) => i.id));
  const real = (id: string | null) => !id || !all.get(id)?.maybe;
  return (list = some.filter((i) => !along.has(i.id) && (i.kind !== "arrow" || real(i.from) && real(i.to))));
}
const whole = (some: Item[]): Set<string> => new Set([...some, ...some.filter((i) => i.kind === "section").flatMap(contents).filter((i) => i.maybe), ...within(some.map((i) => i.id))].map((i) => i.id));
export function decide(some: Item[], keep: boolean): void {
  if (!some.length) return;
  const ids = whole(some);
  if (keep) {
    // An arrow at one of them counts as soon as both its ends do.
    const real = (id: string | null) => !id || ids.has(id) || !all.get(id)?.maybe, its = (id: string | null) => !!id && ids.has(id);
    for (const a of all.values()) if (a.kind === "arrow" && a.maybe && (its(a.from) || its(a.to)) && real(a.from) && real(a.to)) ids.add(a.id);
    commit([...ids].filter((id) => all.get(id)?.maybe).map((id) => ({ set: id, to: { maybe: false } })));
  } else {
    commit([...ids].map((id) => ({ remove: id })));
    hooks.note(some.length === 1 ? "Dropped." : `${some.length} suggestions dropped.`, 6000, ["Undo", () => send({ t: "undo" })]);
  }
}
