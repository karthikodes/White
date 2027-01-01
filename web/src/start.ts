// An empty board starts with buttons. Each draws a small beginning that is ready to be written over.
import { $, h, html, keep, kept, note, pop } from "./dom.ts";
import { called } from "./ask.ts";
import { blank, fontSize, heightFor, up } from "./look.ts";
import { natural } from "./rich.ts";
import { startEditing } from "./edit.ts";
import { overview } from "./motion.ts";
import { openTemplates } from "./templates.ts";
import { app, ask, here, isEmpty, items, on, toWorld } from "./state.ts";

/** Small boards of glass: `b` is a box, `a` the one thing to look at, `o` something for later, `s` a section, `l` a line. */
const STARTS: [name: string, drawing: string, lines: string][] = [
  ["Flow", `<path class="l" d="M31 19h7M67 19h6M92 34v5M78 45H57q-5 0-5-5v-9M111 19h6"/><rect class="b" x="4" y="10" width="26" height="18" rx="9"/><rect class="b" x="39" y="10" width="27" height="18" rx="5"/><path class="b" d="M92 4l17 15-17 15-17-15z"/><rect class="a" x="118" y="10" width="25" height="18" rx="9"/><rect class="o" x="79" y="39" width="26" height="12" rx="4"/>`,
    `Start [pill, at 0,36]
First step [at 216,36]
Good? [diamond, at 456,0]
Done [pill, fill, at 744,36]
Fix it [at 480,204]
Start -> First step -> Good?
Good? -> Done: yes
Good? -> Fix it: no
Fix it -> First step`],
  ["Mind map", `<path class="l" d="M54 26C42 26 46 11 33 11M54 26C42 26 46 41 33 41M92 26c14 0 10-15 21-15M92 26c14 0 10 15 21 15"/><ellipse class="a" cx="73" cy="26" rx="20" ry="12"/><rect class="b" x="8" y="4" width="25" height="13" rx="6.5"/><rect class="b" x="8" y="35" width="25" height="13" rx="6.5"/><rect class="b" x="113" y="4" width="25" height="13" rx="6.5"/><rect class="b" x="113" y="35" width="25" height="13" rx="6.5"/>`,
    `Main idea [ellipse, large, fill, at 0,0]
Why [pill, at -300,-108]
Who [pill, at -300,120]
What [pill, at 336,-108]
How [pill, at 336,120]
Main idea -- Why
Main idea -- Who
Main idea -- What
Main idea -- How`],
  ["Architecture", `<rect class="s" x="45" y="3" width="62" height="46" rx="8"/><path class="l" d="M30 26h20M77 26h5M108 14h5"/><rect class="b" x="4" y="16" width="25" height="20" rx="5"/><rect class="a" x="52" y="16" width="24" height="20" rx="5"/><path class="b" d="M83 12c0-2 4-3.5 9-3.5s9 1.5 9 3.5v8c0 2-4 3.5-9 3.5S83 22 83 20z"/><rect class="b" x="83" y="29" width="18" height="14" rx="4"/><rect class="o" x="114" y="5" width="29" height="18" rx="5"/>`,
    `App [icon smartphone] -> API: HTTPS
Our servers:
  API [icon plug] -> Worker [icon settings]: jobs
  API -> Database [icon database]
  Worker -> Database
API -> Other service [icon globe]`],
  ["Pros and cons", `<rect class="s" x="7" y="4" width="63" height="44" rx="8"/><rect class="s" x="77" y="4" width="63" height="44" rx="8"/><path class="b" d="M14 11h22v13H14zM41 11h22v13H41zM14 29h22v13H14zM84 11h22v13H84zM111 11h22v13h-22z"/>`,
    `What do we decide? [heading]
For:
  - It saves time
  - People ask for it
Against:
  - It costs money
  - Nobody has tried it`],
  ["Plan", `<rect class="s" x="4" y="3" width="42" height="46" rx="7"/><rect class="s" x="52" y="3" width="42" height="46" rx="7"/><rect class="s" x="100" y="3" width="42" height="46" rx="7"/><path class="b" d="M10 10h30v13H10zM10 28h30v13H10zM58 10h30v13H58zM58 28h30v13H58z"/><path class="o" d="M106 10h30v13h-30z"/>`,
    `Now:
  [ ] First task
  [ ] Second task
Next:
  [ ] Third task
  [ ] Fourth task
Later:
  * An idea for later
Now -> Next -> Later`],
  ["Map my code", `<path class="l" d="M43 24h12M43 24q6 0 6-8t6-8M43 24q6 0 6 8t6 8M85 12h12M85 44h12"/><path class="a" d="M8 12a3 3 0 0 1 3-3h9l4 5h15a3 3 0 0 1 3 3v17a3 3 0 0 1-3 3H11a3 3 0 0 1-3-3z"/><rect class="b" x="57" y="5" width="28" height="12" rx="4"/><rect class="b" x="57" y="20" width="28" height="12" rx="4"/><rect class="b" x="57" y="35" width="28" height="12" rx="4"/><rect class="b" x="99" y="5" width="28" height="12" rx="4"/><rect class="o" x="99" y="35" width="28" height="12" rx="4"/>`, ""],
];

const box = $("#empty");
box.append(
  h("h1", {}, "Where do we start?"),
  h("div", { id: "starts" }, ...STARTS.map(([name, d, lines]) => {
    const b = h("button", { class: "start" }, html(`<svg viewBox="0 0 146 52" aria-hidden="true">${d}</svg>`), h("b", {}, name));
    b.addEventListener("click", () => void (lines ? begin(name as Begin) : askFolder(b)));
    return b;
  })),
  h("button", { id: "forms", class: "sign", on: (e: Event) => void openTemplates(e.currentTarget as HTMLElement) }, "All templates"),
  h("p", {}, h("span", { class: "mouse" }, "Or double click anywhere and write"), h("span", { class: "finger" }, "Or tap twice anywhere and write")),
);
export type Begin = "Flow" | "Mind map" | "Architecture" | "Pros and cons" | "Plan";
/** Lays one of the beginnings out, ready to be written over. `about` is what the person said it is for. */
export async function begin(name: Begin, about = ""): Promise<void> {
  if (!app.linked) return note("Not connected to the board program.");
  const words = JSON.stringify(about.replace(/\s+/g, " ").trim()), own = STARTS.find((s) => s[0] === name)![2];
  // It takes the place of the words in the middle, or it stands above.
  const lines = !about.trim() ? own : name === "Mind map" ? around(own, about.replace(/\s+/g, " ").trim()).replaceAll("Main idea", words) : name === "Pros and cons" ? own.replace("What do we decide?", words) : `${words} [heading]\n${own}`;
  const [x, y] = toWorld(innerWidth / 2, innerHeight / 2);
  const { made } = await ask({ t: "paste", text: lines, x, y }) as { made: string[] };
  overview(false);
  // Everything with words, in the order it is read, waits to be written over.
  const over = made.filter((id) => !["arrow", "section"].includes(items.get(id)?.kind ?? "arrow"));
  if (over.length) startEditing(over[0]!, { over: over.slice(1) });
}

/** The middle of a mind map stays in the middle however much is written in it, and all others make room. */
function around(own: string, about: string): string {
  // As wide as src/look.rs makes it.
  const size = (text: string) => {
    const i = { ...blank("x", "box"), shape: "ellipse" as const, size: "l" as const, text };
    i.w = up((Math.min(natural(i), (170 * fontSize("box", "l")) / 16.5) + 9) / 0.706, 24);
    return { w: i.w, h: up(heightFor(i), 24) };
  };
  const was = size("Main idea"), is = size(about);
  const [x, y] = [is.w - was.w, is.h - was.h].map((d) => Math.round(d / 2)) as [number, number];
  return own.replace(/at (-?\d+),(-?\d+)/g, (_, a, b) => `at ${+a === 0 ? -x : +a + Math.sign(+a) * Math.max(0, x)},${+b === 0 ? -y : +b + Math.sign(+b) * Math.max(0, y)}`);
}

/** Asks which folder. The program knows some that hold code, and any other one can be typed. */
export const folders = () => void askFolder($("#starts").lastElementChild as HTMLElement);
async function askFolder(by: HTMLElement): Promise<void> {
  if (!app.linked) return note("Not connected to the board program.");
  const { list } = await ask({ t: "folders" }) as { list: [name: string, path: string][] };
  const map = async (folder: string) => {
    if (!folder.trim()) return;
    go.textContent = "Reading";
    const a = await ask({ t: "map", folder });
    if (a.wrong) {
      go.textContent = "Map it";
      return void (said.textContent = a.wrong);
    }
    keep("folder", folder);
    $("#pop").hidden = true;
    overview();
  };
  const last = kept("folder");
  const field = h("input", { type: "text", value: last ?? "", placeholder: "/full/path/to/a/folder", "aria-label": "Folder", spellcheck: false }) as HTMLInputElement;
  const go = h("button", { class: "yes" }, "Map it"), said = h("p", { class: "small", role: "status" }, "Nothing is sent anywhere. White reads which file uses which.");
  const f = h("form", { class: "path" }, field, go);
  f.addEventListener("submit", (e) => {
    e.preventDefault();
    void map(field.value);
  });
  pop(by, [h("h2", {}, "Which project?"), ...list.map(([name, path]) => h("button", { class: "row", title: path, on: () => void map(path) }, name, h("kbd", {}, path.replace(/^\/(Users|home)\/[^/]+/, "~").split("/").slice(0, -1).join("/")))), f, said], "above");
}
// Whoever writes to an AI has started already.
const line = $<HTMLInputElement>("#say");
/** Who draws the first board, until the first thing stands there. Then nothing is as good as the board itself. */
let first = "", since = 0;
export function drawsFirst(name: string): void {
  [first, since] = [name, performance.now()];
  show();
}
const show = () => {
  // It takes a moment until the call is known here.
  if (first && (!isEmpty() || (!called.since && performance.now() - since > 3000))) first = "";
  box.classList.toggle("waits", !!first);
  box.firstElementChild!.textContent = first ? `${first} is drawing` : "Where do we start?";
  if (first) return void (box.hidden = false);
  box.hidden = !app.ready || !isEmpty() || !!line.value.trim() || app.lines.some((l) => !l.agent && !l.step);
  // In a box there is only one way to begin: write.
  box.classList.toggle("inside", !!here.inside);
};
on(["items", "link", "chat", "level", "agents"], show);
line.addEventListener("input", show);
