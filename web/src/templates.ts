// Ready forms for people: the same ones an agent asks for by name (src/frame.rs). One click lays its empty parts out, with the
// question of each part pale inside it, and one undo takes them away.
import { h, note, pop } from "./dom.ts";
import { api } from "./key.ts";
import { arrive, overview } from "./motion.ts";
import { all, app, bottom, boundsOfAll, isEmpty, me, on, select, tell } from "./state.ts";
import { overlay } from "./draw.ts";

interface Form {
  key: string;
  name: string;
  kind: string;
  use: string;
  words: string[];
}
let forms: Form[] = [];

async function begin(f: Form): Promise<void> {
  const fresh = isEmpty(), there = boundsOfAll();
  // Below what is there already, at the same left edge.
  const at = fresh || !there ? {} : { x: there.x, y: bottom(there) + 96 };
  const r = await api("/frameworks/start", { method: "POST", body: JSON.stringify({ key: f.key, me: me.key, name: me.name, ...at }), headers: { "content-type": "application/json" } }).catch(() => null);
  if (!r?.ok) return note(`"${f.name}" could not be laid out.`);
  const { made, board } = await r.json() as { made: string[]; board: Stand | null };
  // They come over the open line, which may be later than this answer.
  for (let k = 0; k < 40 && !made.every((id) => all.has(id)); k++) await new Promise((done) => setTimeout(done, 25));
  questions(board);
  arrive(made);
  select([]);
  overview();
}

interface Stand {
  parts: { sections: string[]; ask: string }[];
}
/** An empty part shows what belongs into it. */
function questions(board: Stand | null): void {
  overlay.asks.clear();
  for (const p of board?.parts ?? []) for (const id of p.sections) if (p.ask) overlay.asks.set(id, p.ask);
  tell("paint");
}
// A board that was begun with a form, here or by an agent, and is opened again.
let known = false;
on("link", () => {
  if (!app.linked || known) return;
  known = true;
  void api("/frameworks/board").then(async (r) => r.ok && questions(await r.json() as Stand | null)).catch(() => {});
});

/** The drawer of forms at a button. Writing looks for a name, a use or other words for it. */
export async function openTemplates(by: HTMLElement): Promise<void> {
  if (!forms.length) {
    const r = await api("/frameworks").catch(() => null);
    if (r?.ok) forms = (await r.json() as { frameworks: Form[] }).frameworks;
  }
  if (!forms.length) return note("There are no templates here.");
  const find = h("input", { type: "search", placeholder: "What do you want to make?", "aria-label": "Find a template", spellcheck: false }) as HTMLInputElement, list = h("div", { class: "forms" });
  const choose = (f: Form) => { document.querySelector<HTMLElement>("#pop")!.hidden = true; void begin(f); };
  const show = () => {
    const q = find.value.trim().toLowerCase().split(/\s+/).filter(Boolean);
    const fits = forms.filter((f) => { const t = [f.name, f.kind, f.use, ...f.words].join(" ").toLowerCase(); return q.every((w) => t.includes(w)); });
    const kinds = [...new Set(fits.map((f) => f.kind))];
    list.replaceChildren(...kinds.flatMap((k) => [h("h3", {}, k[0]!.toUpperCase() + k.slice(1)),
      ...fits.filter((f) => f.kind === k).map((f) => h("button", { class: "thing", title: f.use, on: () => choose(f) }, h("span", {}, h("b", {}, f.name), h("small", {}, f.use))))]),
      ...(fits.length ? [] : [h("p", {}, "Nothing by that name yet. Ask the AI for it.")]));
    list.scrollTop = 0;
  };
  find.addEventListener("input", show);
  find.addEventListener("keydown", (e) => {
    if (e.key !== "Enter") return;
    e.preventDefault();
    list.querySelector("button")?.click();
  });
  show();
  pop(by, [h("h2", {}, "Templates"), find, list], "above", true);
  if (matchMedia("(pointer: fine)").matches) find.focus({ preventScroll: true });
}
