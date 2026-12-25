// Calling an AI from the board when nobody listens: which one, what it is doing, a way to stop it, and what to do next
// when it could not answer.
import { $, copyRow, h, note } from "./dom.ts";
import { api, post } from "./key.ts";
import { app, hooks, on, tell } from "./state.ts";

interface Program {
  id: string;
  name: string;
  note: string;
  url?: string;
}
/** What the program says about it: `working`, `done`, `trouble`, or `choose` when somebody wrote and nobody is chosen. */
interface Told {
  state: "working" | "done" | "trouble" | "choose";
  name?: string | null;
  with?: string | null;
  seconds?: number;
  text?: string;
  next?: "login" | "later" | "start" | "other" | "again";
}

/** Who answers when nobody listens, and since when it has been at work. */
export const called = { name: null as string | null, id: null as string | null, since: 0 };

const card = h("div", { id: "call", role: "group", hidden: true });
$("#talk form").before(card);
const show = (label: string, ...parts: HTMLElement[]) => {
  card.setAttribute("aria-label", label);
  card.replaceChildren(h("h2", {}, label), ...parts);
  card.hidden = false;
  tell("agents");
};
const hide = () => {
  card.hidden = true;
  tell("agents");
};
export const asking = () => !card.hidden;
const button = (words: string, act: () => unknown, main = false) => h("button", { type: "button", class: main ? "main" : "", on: () => void act() }, words);

/** Asks which AI. With none on this computer it stays away, and the way to connect one is offered as before. */
export async function chooseWho(): Promise<void> {
  const { programs, with: now } = (await (await api("/ask")).json()) as { programs: Program[]; with: string | null };
  if (!programs.length) return hide();
  const pick = async (p: Program, by: HTMLElement) => {
    card.querySelectorAll("button").forEach((b) => (b.disabled = true));
    by.querySelector("small")!.textContent = "One moment, I look at what it can do";
    try {
      await post("/ask/with", { with: p.id, url: p.url });
      hide();
      if (!called.since) note(`${p.name} answers now when you write here.`);
    } catch (e) {
      show("That did not work", h("p", { role: "alert" }, (e as Error).message), h("div", { class: "choices" }, button("Another AI", chooseWho, true), button("Close", hide)));
    }
  };
  const rows = programs.map((p) => {
    const b = h("button", { type: "button", class: "who", "aria-pressed": String(p.id === now) }, h("b", {}, p.name), h("small", {}, p.note));
    b.addEventListener("click", () => void pick(p, b));
    return b;
  });
  show("Which AI should answer?", h("div", { class: "whos" }, ...rows),
    h("p", {}, "It is started for each line you write. It sees this board and nothing else: no files, no terminal, no web."),
    h("div", { class: "choices" }, button("Not now", hide)));
}

const DO: Record<string, (m: Told) => (HTMLElement | null)[]> = {
  login: (m) => [h("p", {}, "Sign in once in a terminal, then try again:"), copyRow(m.with === "codex" ? "codex login" : "claude auth login")],
  later: () => [h("p", {}, "Your plan has no room left for now. Wait a while, or take another AI.")],
  start: () => [h("p", {}, "Start the model on this computer, then try again.")],
  other: () => [h("p", {}, "Another AI can answer instead.")],
  again: () => [],
};
function trouble(m: Told): void {
  const next = m.next ?? "again", again = () => (hide(), post("/ask/again").catch((e) => note((e as Error).message)));
  show(`${m.name} could not answer`, h("p", { role: "alert" }, m.text ?? ""), ...DO[next]!(m).filter((e) => e !== null), h("p", {}, h("small", {}, "Your line is kept.")),
    h("div", { class: "choices" }, next !== "other" && button("Try again", again, true), button("Another AI", chooseWho, next === "other"), button("Close", hide)));
}

/** A message from the program. */
hooks.ask = (m: Told): void => {
  if (m.with !== undefined) [called.name, called.id] = [m.name ?? null, m.with];
  called.since = m.state === "working" ? performance.now() - (m.seconds ?? 0) * 1000 : 0;
  if (m.state === "choose") return void chooseWho();
  if (m.state === "trouble") return trouble(m);
  if (m.state === "working") card.hidden = true;
  tell("agents", "chat");
};

/** "12 s", once it takes long enough to wonder. */
export function soLong(): string {
  const s = Math.floor((performance.now() - called.since) / 1000);
  return called.since && s >= 4 ? `, ${s} s` : "";
}
export const stopButton = () => h("button", { type: "button", class: "turn", id: "stop", on: () => void post("/ask/stop").catch((e) => note((e as Error).message)) }, "Stop");
setInterval(() => called.since && tell("agents"), 1000);

/** Nobody is here and nobody is chosen: the first press of Ask AI asks. */
let offered = false;
on("chat", () => {
  const open = $("#talk").classList.contains("open");
  if (!open) return asking() && !called.since ? void (card.hidden = true) : undefined;
  if (offered || called.id || called.since || app.agents.some((a) => a.mood !== "idle") || app.elsewhere.length || !app.linked) return;
  offered = true;
  void chooseWho().catch(() => {});
});
