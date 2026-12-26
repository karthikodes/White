// Stands in for what the program knows about this computer, so that the welcome can be tried with any answer.
import type { Page } from "playwright-core";

const program = (id: string, name: string, more: object = {}) => ({ id, name, found: true, signed_in: true, connected: "no", does: [`${id} mcp add --scope user white -- /opt/white/bin/white mcp`], undo: `${id} mcp remove white`, ...more });
export const CLAUDE = program("claude", "Claude Code"), CODEX = program("codex", "Codex");

export interface Stand {
  setup: Record<string, any>;
  /** Every POST, in order. */
  said: { path: string; body: any }[];
  /** What connecting a program answers. */
  answers: Record<string, object>;
  /** How long it takes to connect one. */
  wait: number;
}
export async function stand(p: Page, setup: object = {}, more: Partial<Stand> = {}): Promise<Stand> {
  const s: Stand = {
    setup: { done: false, look: null, ideas: "suggest", with: null, mac: false, app: false, programs: [CLAUDE, CODEX].map((x) => ({ ...x })), other: { command: "/opt/white/bin/white", args: ["mcp"], line: "/opt/white/bin/white mcp" }, ...setup },
    said: [], answers: {}, wait: 0, ...more,
  };
  await p.route(/\/setup(\/\w+)?(\?|$)/, async (r) => {
    const path = new URL(r.request().url()).pathname;
    if (r.request().method() === "GET") return r.fulfill({ json: s.setup });
    const body = r.request().postDataJSON() ?? {};
    s.said.push({ path, body });
    if (path === "/setup") return Object.assign(s.setup, body), r.fulfill({ json: {} });
    if (path === "/setup/app") return (s.setup.app = true), r.fulfill({ json: { ok: true } });
    if (s.wait) await new Promise((done) => setTimeout(done, s.wait));
    const a = s.answers[body.id] ?? { ok: true };
    if ("ok" in a) s.setup.programs.find((x: any) => x.id === body.id).connected = "yes";
    return r.fulfill({ json: a });
  });
  return s;
}
