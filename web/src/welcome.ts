// The welcome, the first time White is opened on a computer: who draws here, and what the first board is about. From the menu it
// asks for the look as well. An answer draws the arrow, and the board glides on. Nothing on the computer changes before a press on a button that says what it does, and
// whoever leaves keeps the usual settings. What was answered is kept by the program, see src/setup.rs.
import { asking, called } from "./ask.ts";
import { chat, isWriting, linger, say } from "./chat.ts";
import { close, copyRow, finger, h, html, note, type Child } from "./dom.ts";
import { canvas } from "./draw.ts";
import { api, post } from "./key.ts";
import { isTheirs, overview } from "./motion.ts";
import { NAME, SERVER } from "./name.ts";
import { fetchAll, goTo } from "./pages.ts";
import { LOOKS } from "./paint.ts";
import { begin, drawsFirst, folders, type Begin } from "./start.ts";
import { app, hooks, isEmpty, on } from "./state.ts";
import { dress, worn, type Wish } from "./ui.ts";

interface Program {
  id: string;
  name: string;
  found: boolean;
  signed_in: boolean | null;
  connected: "yes" | "no" | "plugin";
  needs?: string;
  does: string[];
  undo: string;
}
interface Setup {
  done: boolean;
  ideas: "suggest" | "draw";
  with: string | null;
  mac: boolean;
  app: boolean;
  programs: Program[];
  other: { command: string; args: string[]; line: string };
}
const load = async (): Promise<Setup | null> => {
  const r = await api("/setup").catch(() => null);
  return r?.ok ? r.json() : null;
};
const tell = (what: object) => post("/setup", what).catch(() => {});

/** A tiny board in the colours of a look. */
function tiny(look: "day" | "night" | "notebook"): string {
  const p = LOOKS[look], r = p.drawn ? 4 : 9, pen = p.drawn ? 2.2 : 2, edge = p.drawn ? p.box.edge : "none";
  return `<rect width="240" height="104" fill="${p.board}"/><g stroke="${p.line}" stroke-width="${pen}" fill="none" stroke-linecap="round" stroke-linejoin="round"><path d="M74 52h22M158 46h10q6 0 6-6v-2q0-6 6-6h6M158 58h10q6 0 6 6v2q0 6 6 6h6"/><path d="M92 48l5 4-5 4M183 28l5 4-5 4M183 68l5 4-5 4"/></g><g fill="${p.box.top}" stroke="${p.box.edge}" stroke-width="${p.drawn ? 2 : 1.2}"><rect x="22" y="36" width="50" height="32" rx="${r}"/><rect x="190" y="18" width="34" height="27" rx="${r}"/><rect x="190" y="59" width="34" height="27" rx="${r}"/></g><rect x="100" y="34" width="56" height="36" rx="${r}" fill="${p.accent.top}" stroke="${edge}" stroke-width="2"/>`;
}
const board = (inside: string) => html(`<svg viewBox="0 0 240 104" preserveAspectRatio="xMidYMid slice" aria-hidden="true">${inside}</svg>`);
const WAYS: [Wish, string, string][] = [
  ["auto", "Automatic", `${tiny("night")}<clipPath id="half"><path d="M0 0H132L108 104H0z"/></clipPath><g clip-path="url(#half)">${tiny("day")}</g>`],
  ["day", "Day", tiny("day")], ["night", "Night", tiny("night")], ["notebook", "Notebook", tiny("notebook")],
];
const TICK = `<i class="tick"><svg viewBox="0 0 16 16"><path d="M3 8.5l3.4 3.4L13 4.8"/></svg></i>`;
const BEGIN: [name: string, form: Begin | null][] = [["Plan a project", "Plan"], ["Map my code", null], ["Decide something", "Pros and cons"], ["Explain how it works", "Architecture"], ["Empty board", null]];
/** What is to happen on a board that this page is on its way to. */
const FIRST = "white-first";

let box: HTMLDialogElement | null = null;
/** What the keys do on the step in front: the things to choose from, how many stand in a row, and the button that goes on. */
let front: { all: HTMLElement[]; wide: number; go: HTMLElement } | null = null;

const press = (words: string, name: string, act: () => unknown) => h("button", { type: "button", class: name, on: () => void act() }, words);
/** Checked or not, and by the keyboard only the one that is. */
function choose(all: HTMLElement[], now: HTMLElement): void {
  for (const b of all) b.setAttribute("aria-checked", String(b === now)), (b.tabIndex = b === now ? 0 : -1);
}

export async function setUp(first = false): Promise<void> {
  if (box) return;
  const got = await load();
  if (!got) return note("Not connected to the board program.");
  let s = got, at = 0, working = false;
  close();
  chat.open(false);
  const words = h("textarea", { "aria-label": "What are you working on?", spellcheck: false, placeholder: "We're opening a second coffee shop in spring and need to plan it", maxLength: 3000 }) as HTMLTextAreaElement;
  const way = h("div", { class: "way" }), dialog = (box = h("dialog", { id: "welcome", "aria-label": `Set up ${NAME}`, tabIndex: -1 }) as HTMLDialogElement);
  /** The first time the look is not asked for: it is that of the computer, and the button with the palette changes it. */
  const many = first ? 2 : 3;
  const steps: { stop: HTMLElement; all: HTMLElement[]; wide: number; go: HTMLElement }[] = [];
  const step = (title: string, under: HTMLElement, all: HTMLElement[], wide: number, go: HTMLElement, foot: Child, ...inside: Child[]) => {
    const card = h("section", {}, h("div", { class: "in" }, h("h1", { tabIndex: -1 }, title), under, ...inside), h("footer", {}, foot, go));
    const stop = h("div", { class: "stop1" }, card, steps.length < many - 1 && h("i", { class: "join" }), steps.length < many - 1 && html(`<svg class="head" viewBox="0 0 16 18" aria-hidden="true"><path d="M5 2l9 7-9 7"/></svg>`));
    steps.push({ stop, all, wide, go });
    way.append(stop);
  };
  const to = (n: number) => {
    at = n;
    dialog.style.setProperty("--at", String(n));
    steps.forEach(({ stop }, i) => {
      stop.classList.toggle("now", i === n);
      stop.classList.toggle("gone", i < n);
      stop.inert = i !== n;
    });
    front = steps[n] ?? null;
    front && steps[n]!.stop.querySelector<HTMLElement>("h1")!.focus({ preventScroll: true });
  };
  const back = () => press("Back", "back", () => to(at - 1));

  // 1. The whole page answers.
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const looks = WAYS.map(([id, name, d]) => h("button", { type: "button", role: "radio", on: () => {
    choose(looks, looks[WAYS.findIndex((w) => w[0] === id)]!);
    if (worn() === id) return;
    const change = () => dress(id === "notebook" ? { look: "notebook" } : { look: "glass", light: id });
    if (calm || !document.startViewTransition) change();
    else document.startViewTransition(change).finished.catch(() => {});
  } }, board(d), h("span", {}, name)));
  choose(looks, looks[WAYS.findIndex((w) => w[0] === worn())]!);
  if (!first) step("How should it look?", h("p", {}, "Press one and see. You can change it any time."), looks, 2, press("Next", "on", () => to(1)), null,
    h("div", { class: "looks", role: "radiogroup", "aria-label": "Look" }, ...looks));

  // 2. Who may draw here. Connecting happens on the button and nowhere else.
  interface Row {
    p: Program | null;
    el: HTMLElement;
    small: HTMLElement;
    below: HTMLElement;
    ticked: boolean;
  }
  const link = press("", "on", () => connect()), under = h("p", {}), does = h("div"), ready = (p: Program) => p.connected !== "no";
  const rows: Row[] = [...s.programs, null].map((p) => {
    const small = h("small", {}), below = h("div", { class: "below", role: "status" });
    const el = h("button", { type: "button", role: "checkbox", on: () => tick(row) }, html(TICK), h("span", {}, h("b", {}, p?.name ?? "Another app"), small));
    const row: Row = { p, el, small, below, ticked: !!p && (p.found || ready(p)) };
    return row;
  });
  const tick = (r: Row) => {
    if (working || (r.p && !r.p.found)) return;
    r.ticked = !r.ticked;
    // Nothing is taken away from here. It only is not the one that answers.
    if (r.p) r.below.replaceChildren(...(!r.ticked && ready(r.p) && r.p.undo ? [h("p", {}, "It stays connected. This takes White out of it:"), copyRow(r.p.undo)] : []));
    if (!r.p) r.below.replaceChildren(...(r.ticked ? [h("p", {}, "Paste this where it keeps its MCP servers:"), copyRow(JSON.stringify({ mcpServers: { [SERVER]: { command: s.other.command, args: s.other.args } } })), h("p", {}, "Or this, if it asks for a command:"), copyRow(s.other.line)] : []));
    draw();
  };
  const facts = (p: Program) => (p.id === "local" && ready(p) ? "A model on this computer" : ready(p) ? `Connected${p.connected === "plugin" ? " as a plugin" : ""}${p.signed_in === false ? ", not signed in yet" : ""}` : !p.found ? p.needs || "Not on this computer" : `Found${p.signed_in ? ", signed in" : p.signed_in === false ? ", not signed in yet" : ""}`);
  const draw = () => {
    const asked = rows.filter((r) => r.ticked && r.p && !ready(r.p));
    for (const r of rows) {
      r.el.setAttribute("aria-checked", String(r.ticked));
      r.el.classList.toggle("away", !r.ticked);
      if (r.p && !r.p.found) r.el.setAttribute("aria-disabled", "true");
      r.small.textContent = !r.p ? "Cursor, LM Studio and others: I show you the line to paste" : working && asked.includes(r) ? "Connecting" : facts(r.p);
    }
    const some = rows.some((r) => r.p?.found || (r.p && ready(r.p)));
    // Without anybody who could have ideas nobody is asked about them, and the first time the usual is taken.
    own.hidden = first || (!some && !rows.some((r) => r.ticked));
    under.textContent = some ? `I looked on this computer. The ones you tick can use ${NAME} from now on.` : "I found no AI on this computer. You can draw alone, and connect one later.";
    link.textContent = working ? "One moment" : asked.length > 2 ? `Connect all ${asked.length}` : asked.length === 2 ? "Connect both" : asked.length ? `Connect ${asked[0]!.p!.name}` : rows.some((r) => r.ticked) ? "Next" : "Nobody for now";
    (link as HTMLButtonElement).disabled = working;
    const parts = rows.filter((r) => r.p && r.ticked).map(({ p }) => [h("p", {}, h("b", {}, p!.name), ready(p!) ? ": nothing, it is connected already." : ""), ...(ready(p!) ? [] : p!.does.map((d) => h("code", {}, d))), ...(p!.undo ? [h("p", {}, "To undo it:"), h("code", {}, p!.undo)] : [])]).flat();
    does.replaceChildren(...(parts.length ? parts : [h("p", {}, "Nothing. No program is ticked.")]));
  };
  /** Each for itself: one that fails says so in its row, and holds up nobody. Its tick is gone then, and a new one tries again. */
  const connect = async () => {
    const asked = rows.filter((r) => r.ticked && r.p && !ready(r.p));
    working = true;
    draw();
    const went = await Promise.all(asked.map(async (r) => {
      r.below.replaceChildren();
      const a = await post("/setup/connect", { id: r.p!.id }).catch((e) => ({ wrong: (e as Error).message, next: "again" })) as { ok?: boolean; wrong?: string; next?: string; run?: string };
      if (a.ok) r.p!.connected = "yes";
      else r.ticked = false;
      if (a.ok && !a.wrong) return true;
      if (a.next === "login") r.p!.signed_in = false;
      const why = a.next === "login" ? `${r.p!.name} knows ${NAME} now, but nobody is signed in there. Once, in a terminal:` : `${a.wrong ?? "That did not work."} ${a.run ? "In a terminal:" : a.next === "again" ? "Tick it to try again, or go on without it." : ""}`;
      r.below.replaceChildren(h("p", { class: "wrong" }, why), ...(a.run ? [copyRow(a.run)] : []));
      return false;
    }));
    working = false;
    draw();
    const mine = rows.filter((r) => r.p && r.ticked && ready(r.p)), who = mine.find((r) => r.p!.id === s.with) ?? mine.find((r) => r.p!.signed_in !== false) ?? mine[0];
    if ((who?.p!.id ?? null) !== s.with) s.with = who?.p!.id ?? null, await tell({ with: s.with });
    drawLast();
    if (!box || at !== many - 2) return;
    if (!went.every(Boolean)) return link.focus({ preventScroll: true });
    // Long enough to read that it worked.
    if (went.length) await new Promise((r) => setTimeout(r, 500));
    if (at === many - 2) to(many - 1);
  };
  const ideas = ([["suggest", "Suggest first"], ["draw", "Just draw"]] as const).map(([id, name], k) => h("button", { type: "button", role: "radio", on: () => (choose(ideas, ideas[k]!), (s.ideas = id), void tell({ ideas: id })) }, name));
  choose(ideas, ideas[s.ideas === "draw" ? 1 : 0]!);
  const own = h("div", { class: "ideas" }, h("span", { id: "own" }, "When they have ideas of their own"), h("div", { class: "two2", role: "radiogroup", "aria-labelledby": "own" }, ...ideas));
  const more = h("details", {}, h("summary", {}, "What this changes"), does);
  more.addEventListener("toggle", () => more.scrollIntoView({ block: "nearest", behavior: calm ? "auto" : "smooth" }));
  step("Who draws with you?", under, rows.map((r) => r.el), 1, link, first ? h("small", {}, "Two questions, and you draw") : back(),
    h("div", { class: "ais" }, ...rows.flatMap((r) => [r.el, r.below])),
    own,
    more);

  // 3. The first board. With an AI it is drawn, without one the forms lie ready.
  const last = h("p", {}), hint = h("p", { class: "hint", role: "status" }), helper = () => s.programs.find((p) => p.id === s.with && ready(p));
  /** "Claude", as in the chat. */
  const short = (p?: Program) => p?.name.replace(/ Code$/, "");
  const drawLast = () => {
    const a = short(helper());
    last.textContent = a ? `Say it in a sentence. ${a} draws your first board while you watch.` : "Say it in a few words, or press a beginning. The boxes lie ready, and you write in them.";
  };
  const bare = () => BEGIN.reduce((t, [name]) => (t.startsWith(`${name}:`) ? t.slice(name.length + 1).trim() : t), words.value.trim());
  const go = async (form?: Begin | null, name = "") => {
    const text = bare(), kind = form ?? BEGIN.find(([n]) => words.value.startsWith(`${n}:`))?.[1] ?? null, ai = short(helper());
    if (!name && !text && !kind) return (hint.textContent = "Write a few words first, or press Empty board."), words.focus({ preventScroll: true });
    const what: First = name === "Map my code" ? { map: true } : name ? {} : text && ai ? { say: words.value.trim(), by: ai } : { form: kind ?? "Mind map", text };
    if (also?.getAttribute("aria-checked") === "true") void post("/setup/app").then((r) => note(r.wrong ?? `${NAME} is in your Applications now.`, 7000)).catch((e) => note((e as Error).message));
    if (isEmpty()) return leave(what);
    // This board is in use, so the first one is a new one.
    sessionStorage.setItem(FIRST, JSON.stringify(what));
    const made = await post("/new").catch((e) => note((e as Error).message));
    if (made) void goTo(made.page);
  };
  const starts = BEGIN.map(([name, form]) => press(name, "", () => {
    if (!form || !helper()) return go(form, form ? "" : name);
    // The words that go to the AI are the ones that stand there.
    const text = bare();
    words.value = `${name}: ${text}`;
    words.focus({ preventScroll: true });
    words.setSelectionRange(words.value.length, words.value.length);
  }));
  const also = s.mac && !s.app ? h("button", { type: "button", role: "checkbox", class: "also", "aria-checked": "false", on: () => also!.setAttribute("aria-checked", String(also!.getAttribute("aria-checked") !== "true")) }, html(TICK), `Also put ${NAME} in my Applications`) : null;
  step("What are you working on?", last, starts, 9, press("Draw it", "on", () => go()), back(), words, hint, h("div", { class: "begin" }, ...starts.slice(0, 3), h("i"), ...starts.slice(3)), also);
  words.addEventListener("input", () => (hint.textContent = ""));

  const leave = (then: First = {}) => {
    if (!box) return;
    box = front = null;
    dialog.classList.add("over");
    if (at === many - 1) dialog.style.setProperty("--at", String(many));
    void tell({ done: true });
    const end = () => {
      dialog.close();
      dialog.remove();
      canvas.focus({ preventScroll: true });
      if (then.map) folders();
    };
    calm ? end() : setTimeout(end, 520);
    note(`You find all of this again in the menu, under "Set up ${NAME}".`, 5000);
    if (!then.map) start(then);
  };
  dialog.append(way, h("div", { class: "top" }, h("img", { src: "/icon.svg", alt: "", width: 38, height: 38 }), h("b", {}, NAME), press(first ? "Skip" : "Close", "", () => leave())));
  dialog.addEventListener("cancel", (e) => (e.preventDefault(), leave()));
  draw();
  drawLast();
  document.body.append(dialog);
  dialog.showModal();
  to(0);
  // Whether somebody is signed in takes a while to find out, and nobody waits for it.
  for (let n = 0; n < 20 && box === dialog && s.programs.some((p) => p.found && p.signed_in === null); n++) {
    await new Promise((r) => setTimeout(r, 500));
    const now = await load();
    for (const p of now?.programs ?? []) for (const mine of s.programs) if (mine.id === p.id) mine.signed_in = p.signed_in;
    if (box === dialog) draw(), drawLast();
  }
}

/** How the first board begins. */
interface First {
  map?: boolean;
  say?: string;
  /** Who draws it. */
  by?: string;
  form?: Begin;
  text?: string;
}
function start(what: First): void {
  if (what.map) return folders();
  if (what.form) return void begin(what.form, what.text);
  if (!what.say) return;
  chat.open(true, false);
  if (!say(what.say, [])) return;
  drawsFirst(what.by ?? "");
  first = "asked";
}
/** The first board gets the room when it is finished: the chat closes, and what the AI said stays a while as a bubble. Not if
 * somebody writes by then, looks elsewhere, or has to be told that it did not work. */
let first: "" | "asked" | "drawing" = "";
on("agents", () => {
  if (first && called.since) first = "drawing";
  if (first !== "drawing" || called.since) return;
  first = "";
  // Its last words may come a moment later.
  setTimeout(() => {
    if (called.since || asking() || isEmpty() || !chat.isOpen || isWriting() || isTheirs() || app.editing || box) return;
    chat.open(false);
    linger(60_000);
    requestAnimationFrame(() => overview());
  }, 700);
});

// With keys alone: 1 to 9 choose, arrows go from one to the next, Enter goes on, Esc leaves. Nothing of it reaches the board.
addEventListener("keydown", (e) => {
  if (!box) return;
  e.stopImmediatePropagation();
  if (e.metaKey || e.ctrlKey || e.altKey || e.isComposing) return;
  const here = document.activeElement as HTMLElement, { all, wide, go } = front!, k = all.indexOf(here), free = k >= 0 || !here.matches("button, textarea, summary, code"), radio = all[0]?.getAttribute("role") === "radio";
  const act = (f: () => void) => (e.preventDefault(), f());
  if (e.key === "Escape") return act(() => box!.querySelector<HTMLElement>(".top button")!.click());
  if (here instanceof HTMLTextAreaElement) return e.key === "Enter" && !e.shiftKey ? act(() => go.click()) : undefined;
  const move = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: wide > 2 ? 1 : wide, ArrowUp: wide > 2 ? -1 : -wide }[e.key];
  if (move && here.getAttribute("role") === "radio" && k < 0) return act(() => ((here.nextElementSibling ?? here.previousElementSibling) as HTMLElement).click());
  if (move && free) return act(() => {
    const from = k >= 0 ? k : radio ? all.findIndex((b) => b.getAttribute("aria-checked") === "true") : move > 0 ? -1 : all.length, next = all[from + move];
    next?.focus({ preventScroll: false });
    if (radio) next?.click();
  });
  const field = box.querySelector<HTMLTextAreaElement>(".now textarea");
  if (field) {
    // Whoever begins to write means the line, wherever the focus is.
    if (e.key.length === 1 && e.key !== " " && !finger.matches) field.focus({ preventScroll: true });
    return e.key === "Enter" && free && k < 0 ? act(() => go.click()) : undefined;
  }
  if (/^[1-9]$/.test(e.key)) return all[+e.key - 1] && act(() => (all[+e.key - 1]!.focus(), all[+e.key - 1]!.click()));
  if (e.key === "Enter" && free) act(() => go.click());
}, true);

hooks.setUp = () => void setUp();
/** `white setup` opens the page with this in its address. */
const asked = new URLSearchParams(location.search).has("setup");
/** Only for somebody who has never drawn here, and only once: closing the tab in the middle is an answer as well. */
export async function greet(): Promise<void> {
  const first = sessionStorage.getItem(FIRST);
  if (first) {
    sessionStorage.removeItem(FIRST);
    if (!app.linked) await new Promise<void>((done) => on("link", () => app.linked && done()));
    return start(JSON.parse(first));
  }
  if (asked) return history.replaceState(null, "", location.pathname), setUp();
  const s = await load();
  if (!s || s.done) return;
  const all = await fetchAll().catch(() => null);
  if (!all) return;
  const pages = all.projects.flatMap((p) => p.pages);
  // An AI that started White is about to draw. It must not draw behind a curtain.
  if (pages.some((p) => p.agents.length)) return;
  void tell({ done: true });
  // Whoever let their AI install White has answered already.
  if (s.programs.some((p) => p.id !== "local" && p.connected !== "no")) return;
  if (!all.trash && !pages.some((p) => p.items || p.trouble)) await setUp(true);
}
