// Saved styles: how a box or a note looks, under a name (src/styles.rs). They stand in Insert and under Shape, the search finds
// them, and an agent writes the name in brackets.
import type { Item } from "./look.ts";
import { close, h, icon, note, pop, type Side } from "./dom.ts";
import { api, post } from "./key.ts";
import { paint } from "./paint.ts";
import { app, on } from "./state.ts";

export interface Saved {
  name: string;
  fields: Partial<Item>;
  w: number;
  h: number;
  /** It came with the project. */
  shared: boolean;
  /** Drawn by the program, with its name on it, in the look this page has. */
  picture: string | null;
}
export let saved: Saved[] = [];
let seen = "";
/** Asks for them again. `saved` is another list afterwards if something is different. */
export async function load(): Promise<void> {
  const r = await api("/styles", {}, { look: paint.key }).catch(() => null);
  if (!r?.ok) return;
  const text = await r.text();
  if (text === seen) return;
  seen = text;
  const got = JSON.parse(text) as { styles: Saved[]; broken: string[] };
  saved = got.styles;
  got.broken.forEach((b) => console.warn("A style that cannot be read:", b));
}
// The pictures are drawn in the look of this page. Before it is linked there is no key to ask with.
on(["paint", "link"], () => app.linked && void load());

const PLACE = "M5.5 5.5l9 9M14.5 5.5l-9 9";
/** One tile for each, which shows the thing itself. `null` when there are none. `again` after one is gone. */
export function tiles(list: Saved[], act: (s: Saved) => void, again?: () => void): HTMLElement | null {
  if (!list.length) return null;
  return h("div", { class: "styles", role: "group", "aria-label": "Your styles" }, ...list.map((s) => h("div", {},
    h("button", { class: "style", title: s.shared ? `${s.name}, from this project` : s.name, "aria-label": s.name, on: () => act(s) }, s.picture ? h("img", { src: s.picture, alt: "", width: 188, height: 94, draggable: "false" }) : s.name),
    again && !s.shared && h("button", { class: "drop", title: "Remove this style", "aria-label": `Remove the style ${s.name}`, on: () => void forget(s, again) }, icon(PLACE)))));
}
async function forget(s: Saved, again: () => void): Promise<void> {
  try {
    const { was } = await post("/styles/remove", { name: s.name });
    await load();
    again();
    note(`"${s.name}" is no style any more. What was drawn with it stays as it is.`, 8000, ["Undo", () => void post("/styles", { was }).then(load, (e: Error) => note(e.message))]);
  } catch (e) {
    note((e as Error).message, 7000);
  }
}

/** Asks for a name and keeps how this item looks under it. */
export function saveStyle(by: HTMLElement, i: Item, side: Side): void {
  const name = h("input", { type: "text", class: "name", placeholder: "A short name", maxLength: 30, "aria-label": "Name of this style", spellcheck: false }) as HTMLInputElement;
  const say = h("p", { class: "small", role: "status" }, "It keeps colour, shape, font and signs, not the words."), go = h("button", { class: "yes" }, "Save");
  let replace = false;
  const keep = async () => {
    const r = await api("/styles", { method: "POST", body: JSON.stringify({ name: name.value, id: i.id, replace }), headers: { "content-type": "application/json" } }).catch(() => null);
    if (!r) return void (say.textContent = "Not connected to the board program.");
    if (!r.ok) {
      // There is one by that name: a second press puts this one in its place.
      replace = r.status === 409;
      go.textContent = replace ? "Replace it" : "Save";
      say.textContent = await r.text();
      return name.focus();
    }
    const { name: called } = await r.json() as { name: string };
    close();
    void load();
    note(`Saved. "${called}" is in Insert now, and an agent can write [${called}].`, 7000);
  };
  name.addEventListener("input", () => {
    replace = false;
    go.textContent = "Save";
  });
  name.addEventListener("keydown", (e) => {
    // Not a shortcut of the board, and no new line in what is written next.
    e.stopPropagation();
    if (e.key === "Enter") e.preventDefault(), void keep();
    if (e.key === "Escape") close();
  });
  go.addEventListener("click", () => void keep());
  pop(by, h("div", { class: "savestyle" }, name, say, go), side, true);
  name.focus({ preventScroll: true });
}
