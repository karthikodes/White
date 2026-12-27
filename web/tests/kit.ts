// Starts the real program, a real MCP client and a real browser for the tests.
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StdioClientTransport } from "@modelcontextprotocol/sdk/client/stdio.js";
import { StreamableHTTPClientTransport } from "@modelcontextprotocol/sdk/client/streamableHttp.js";
import { type ChildProcess, spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, symlinkSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { homedir, tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { type Browser, type Page, chromium } from "playwright-core";
import { fileURLToPath } from "node:url";

/** Everything a test started, so that it is stopped even when the test fails half way. */
const started: (() => unknown)[] = [];
/** Every White of these tests, by its process. */
const whites: number[] = [];
const alive = (pid: number) => {
  try {
    return process.kill(pid, 0);
  } catch {
    return false;
  }
};
/** What went wrong inside a page. One frame that is not drawn is easily missed, so any of these fails the file. */
const wrong: string[] = [];
export async function stopAll(): Promise<void> {
  for (const stop of started.splice(0).reverse()) await Promise.race([Promise.resolve().then(stop).catch(() => {}), pause(3000)]);
  // One that does not stop is stuck. It must not stay behind, and nobody should have to find it.
  // `white stop` answers when everything is saved. The program itself ends a moment later.
  for (const pid of whites.splice(0)) {
    for (let k = 0; k < 60 && alive(pid); k++) await pause(50);
    if (!alive(pid)) continue;
    process.kill(pid, "SIGKILL");
    wrong.push(`A White (process ${pid}) did not stop.`);
  }
  if (wrong.length) throw new Error(`${wrong.length} things went wrong beside the tests, the first: ${wrong[0]}`);
}

const root = fileURLToPath(new URL("../../", import.meta.url));
const called = readFileSync(`${root}Cargo.toml`, "utf8").match(/^name = "(.+)"/m)![1];
/** WHITE_PROGRAM (or PROGRAM) names another build, such as the debug one, which reads the page from disk. */
export const program = process.env.WHITE_PROGRAM ?? process.env.PROGRAM ?? [`${root}target/release/${called}`, `${root}target/debug/${called}`].find(existsSync)!;
/** The machines of GitHub are shared and slow at times, so a short wait for something to happen is three times as long there. A long
 *  one waits for a time that White or a test has set, and stays. */
export const pause = (ms: number) => new Promise((r) => setTimeout(r, process.env.CI && ms < 500 ? 3 * ms : ms));

export interface Running {
  file: string;
  /** The page of that file. */
  address: string;
  base: string;
  key: string;
  env: NodeJS.ProcessEnv;
  child: ChildProcess;
  stop(): Promise<void>;
  /** A request with the key, about this page. */
  ask(path: string, how?: { method?: string; body?: unknown; page?: string | null }): Promise<Response>;
}
const all: Running[] = [];

/** Folders of their own for a White, so that no test ever touches the boards of whoever runs it, or calls an AI they have. */
export function ownFolders(seen = true): NodeJS.ProcessEnv {
  const place = mkdtempSync(join(tmpdir(), "white-test-"));
  const env = { ...process.env, WHITE_DATA: join(place, "data"), WHITE_HOME: join(place, "boards"), BROWSER: "/usr/bin/true", WHITE_ONLY_PATH: "",
    // Nobody's real settings or Applications, whatever a test does.
    HOME: join(place, "home"), CLAUDE_CONFIG_DIR: join(place, "claude"), CODEX_HOME: join(place, "codex") };
  mkdirSync(env.HOME);
  // The welcome opens once on every computer. Here it has been `seen`, except in the tests about it.
  if (seen) {
    mkdirSync(env.WHITE_DATA, { recursive: true });
    writeFileSync(join(env.WHITE_DATA, "setup.json"), JSON.stringify({ done: true }));
  }
  // Whatever a test started there, also when it failed half way.
  started.push(() => {
    // One that an agent or the command line started is known by its note only.
    const at = join(env.WHITE_DATA!, "running.json");
    if (existsSync(at)) whites.push(note(env).pid);
    spawnSync(program, ["stop"], { env, timeout: 10_000 });
  });
  return env;
}
/** Folders of their own, with only these programs to be found. */
export function surroundings(programs: Record<string, string>, real: string[] = []): { env: NodeJS.ProcessEnv; log: () => any[] } {
  const bin = join(realpathSync(mkdtempSync(join(tmpdir(), "white-bin-"))), "bin");
  mkdirSync(bin);
  writeFileSync(join(bin, "package.json"), '{"type":"module"}');
  for (const [name, text] of Object.entries(programs)) {
    writeFileSync(join(bin, name), text.replaceAll("LOG", join(bin, `${name}.log`)));
    chmodSync(join(bin, name), 0o755);
  }
  for (const r of real) symlinkSync(r, join(bin, r.split("/").at(-1)!));
  const env: NodeJS.ProcessEnv = { ...ownFolders(), WHITE_ONLY_PATH: `${bin}:${dirname(process.execPath)}:/usr/bin:/bin`, ANTHROPIC_API_KEY: "sk-not-to-be-passed-on", CODEX_HOME: join(bin, "codex-home") };
  mkdirSync(env.CODEX_HOME!);
  return { env, log: () => existsSync(join(bin, "claude.log")) ? readFileSync(join(bin, "claude.log"), "utf8").trim().split("\n").map((l) => JSON.parse(l)) : [] };
}
export const newFile = (name = "web-shop.json") => join(realpathSync(mkdtempSync(join(tmpdir(), "whiteboard-"))), name);
/** Boards that begin now are laid out the compact way. Most tests are about things that are the same in both, and were written with the
 * older one, so the boards they begin with are of that kind. This is one of the new kind. */
const compact = new Set<string>();
export const compactFile = (name = "plan.board.json") => { const f = newFile(name); compact.add(f); return f; };
export const note = (env: NodeJS.ProcessEnv) => JSON.parse(readFileSync(join(env.WHITE_DATA!, "running.json"), "utf8")) as { port: number; key: string; pid: number };

/** Far away from each other, because tests run side by side and some start again at the same port. */
const anyPort = () => 20_000 + Math.floor(Math.random() * 28_000);
/** A port that nobody listens on now. */
async function freePort(): Promise<number> {
  for (;;) {
    const port = anyPort();
    const free = await new Promise<boolean>((done) => {
      const s = createServer().once("error", () => done(false)).listen(port, "127.0.0.1", () => s.close(() => done(true)));
    });
    if (free) return port;
  }
}
export async function start(file = newFile(), port?: number, more: string[] = [], env = ownFolders(), fresh = false): Promise<Running> {
  // Tests run side by side, so somebody may take a port between looking for a free one and using it. Then another one will do.
  if (!fresh && !existsSync(file) && !compact.has(file)) writeFileSync(file, `{\n  "format": "board 1",\n  "title": "",\n  "items": [],\n  "chat": []\n}\n`);
  const begin = async (port: number): Promise<{ child: ChildProcess; base: string }> => {
    const child = spawn(program, ["serve", "--port", String(port), ...more], { stdio: ["ignore", "pipe", "pipe"], env });
    whites.push(child.pid!);
    let out = "", wrong = "";
    child.stderr!.on("data", (d) => ((wrong += d), process.stderr.write(d)));
    const base = await new Promise<string>((done, fail) => {
      child.stdout!.on("data", (d) => {
        out += d;
        const m = out.match(/is at (http:\S+)/);
        if (m) done(m[1]!);
      });
      child.on("close", () => fail(new Error(`the program stopped: ${out}${wrong}`)));
    });
    return { child, base };
  };
  let began: { child: ChildProcess; base: string } | undefined;
  for (let k = 0; !began; k++) {
    began = await begin(port ?? await freePort()).catch((e: Error) => {
      if (port === undefined && k < 5 && /Cannot use port/.test(e.message)) return undefined;
      throw e;
    });
  }
  const { child, base } = began;
  const stop = () => new Promise<void>((done) => {
    if (child.exitCode !== null || child.signalCode !== null) return done();
    child.on("exit", () => done());
    // A test that failed half way may have left it paused.
    child.kill("SIGCONT");
    child.kill("SIGTERM");
  });
  started.push(stop);
  const key = note(env).key;
  const r: Running = {
    file, address: "", base, key, env, child, stop,
    ask: (path, how = {}) => {
      const page = how.page === null ? "" : `${path.includes("?") ? "&" : "?"}page=${how.page ?? r.address.split("/p/")[1] ?? ""}`;
      const body = how.body === undefined ? {} : { body: how.body instanceof Uint8Array ? how.body as Uint8Array<ArrayBuffer> : JSON.stringify(how.body) };
      return fetch(base + path + page, { method: how.method ?? (how.body === undefined ? "GET" : "POST"), headers: { "x-key": key, "content-type": "application/json" }, ...body });
    },
  };
  const opened = await (await r.ask("/open", { body: { path: file }, page: null })).json() as { page: string };
  r.address = `${base}/p/${opened.page}`;
  all.push(r);
  return r;
}
/** The White that a test means by an address or a file. */
const whose = (what: string) => all.findLast((r) => what.startsWith(r.base) || what === r.file);
const lone = ownFolders();

export interface AgentHands {
  client: Client;
  call(name: string, args?: Record<string, unknown>, ms?: number): Promise<{ text: string; image?: Buffer; wrong: boolean }>;
  close(): Promise<void>;
}
async function hands(client: Client, close: () => Promise<void>): Promise<AgentHands> {
  started.push(close);
  return {
    client,
    async call(name, args = {}, ms = 60_000) {
      const r = await client.callTool({ name, arguments: args }, undefined, { timeout: ms });
      const parts = r.content as { type: string; text?: string; data?: string }[];
      const image = parts.find((p) => p.type === "image");
      return {
        text: parts.filter((p) => p.type === "text").map((p) => p.text).join("\n"),
        ...(image ? { image: Buffer.from(image.data!, "base64") } : {}),
        wrong: r.isError === true,
      };
    },
    close,
  };
}
export async function overHttp(address: string, name = "claude-code"): Promise<AgentHands> {
  const client = new Client({ name, version: "1" });
  const r = whose(address)!;
  const t = new StreamableHTTPClientTransport(new URL(`${r.base}/mcp`), { requestInit: { headers: { authorization: `Bearer ${r.key}` } } });
  await client.connect(t);
  return hands(client, async () => {
    await t.terminateSession();
    await client.close();
  });
}
export async function overStdio(file: string | null, name = "codex-mcp-client", env = whose(file ?? "")?.env ?? lone, more: string[] = [], cwd?: string): Promise<AgentHands> {
  const client = new Client({ name, version: "1" });
  await client.connect(new StdioClientTransport({ command: program, args: ["mcp", ...(file ? [file] : []), ...more], stderr: "ignore", env: env as Record<string, string>, ...(cwd ? { cwd } : {}) }));
  return hands(client, () => client.close());
}

/** Runs the program on the command line. `lines` go in one by one, so they arrive as if somebody were still writing. */
export async function run(words: string[], lines: string[] = [], wait = 0, env = words.map(whose).find((r) => r)?.env ?? lone, cwd?: string): Promise<{ out: string; code: number }> {
  const child = spawn(program, words, { stdio: ["pipe", "pipe", "pipe"], env, ...(cwd ? { cwd } : {}) });
  let out = "";
  child.stdout.on("data", (d) => (out += d));
  child.stderr.on("data", (d) => (out += d));
  const end = once(child, "close");
  // Some commands end without reading what comes in.
  child.stdin.on("error", () => {});
  for (const l of lines) {
    child.stdin.write(`${l}\n`);
    if (wait) await pause(wait);
  }
  child.stdin.end();
  const [code] = await end;
  return { out, code };
}

/** The newest headless browser that Playwright keeps on this computer. Nothing is downloaded, and no personal profile is used. */
function headless(): string | undefined {
  const usual = { darwin: "Library/Caches", win32: "AppData/Local" }[process.platform as string] ?? ".cache";
  let at = process.env.PLAYWRIGHT_BROWSERS_PATH || join(homedir(), usual, "ms-playwright");
  for (const start of ["chromium_headless_shell-", "chrome-headless-shell-"]) {
    const found = existsSync(at) ? readdirSync(at).filter((f) => f.startsWith(start)).sort((a, b) => a.localeCompare(b, "en", { numeric: true })).pop() : undefined;
    if (!found) return;
    at = join(at, found);
  }
  return join(at, process.platform === "win32" ? "chrome-headless-shell.exe" : "chrome-headless-shell");
}
export async function browser(args: string[] = []): Promise<Browser> {
  const path = process.env.CHROME ?? headless();
  if (!path || !existsSync(path)) throw new Error("No headless browser found. `npx playwright-core install --only-shell chromium` gets one, or set CHROME to one.");
  // Letters as wide as they are. Else a browser on Linux rounds each to whole pixels, and words end somewhere else than in White's pictures.
  const b = await chromium.launch({ executablePath: path, args: ["--font-render-hinting=none", ...args] });
  started.push(() => b.close());
  return b;
}
export async function open(b: Browser, address: string, how: { w?: number; h?: number; dark?: boolean; touch?: boolean; scale?: number; calm?: boolean; before?: (p: Page) => Promise<unknown>; hints?: boolean } = {}): Promise<Page> {
  const c = await b.newContext({
    viewport: { width: how.w ?? 1440, height: how.h ?? 900 },
    deviceScaleFactor: how.scale ?? 1,
    colorScheme: how.dark ? "dark" : "light",
    hasTouch: how.touch ?? false,
    isMobile: how.touch ?? false,
    reducedMotion: how.calm ? "reduce" : "no-preference",
  });
  const p = await c.newPage();
  p.setDefaultTimeout(5000);
  p.on("pageerror", (e) => (wrong.push(e.stack ?? e.message), console.error("PAGE ERROR", e.stack ?? e.message)));
  p.on("console", (m) => m.type() === "error" && console.error("PAGE SAYS", m.text()));
  // The hints for the first minutes would come in between. Only the tests about them want them.
  if (!how.hints) await p.addInitScript(() => {
    // Not in the closed frame of a part, which has nothing to keep it in.
    if (window === window.top) localStorage.setItem("whiteboard-hints", '{"join":3,"inside":3,"ask":3}');
  });
  await how.before?.(p);
  await enter(p, address);
  await p.waitForFunction(() => (window as any).whiteboard?.app.ready);
  return p;
}
/** Opens a page as White does: with a ticket for the key in the address. */
export async function enter(p: Page, address: string): Promise<void> {
  const ticket = await (await whose(address)!.ask("/ticket", { method: "POST", page: null })).text();
  await p.goto(`${address}#t=${ticket}`);
}
/** The middle of an item on the screen. */
export const spot = (p: Page, id: string) =>
  p.evaluate((id) => {
    const { items, view } = (window as any).whiteboard;
    const i = items.get(id);
    return i && { x: (i.x + i.w / 2 - view.x) * view.zoom, y: (i.y + i.h / 2 - view.y) * view.zoom, w: i.w * view.zoom, h: i.h * view.zoom };
  }, id);
export const item = (p: Page, id: string) => p.evaluate((id) => ({ ...(window as any).whiteboard.items.get(id) }), id);

/** A small web shop: five parts, two pains and an open question. */
export const SHOP = {
  doing: "Drawing the order flow",
  add: [
    { id: "shop", text: "Storefront", meaning: "system", color: "blue", style: "fill" },
    { id: "backend", kind: "section", text: "Backend", place: "right of shop" },
    { id: "api", text: "Orders API", meaning: "system", place: "inside backend" },
    { id: "queue", text: "Job queue", shape: "pill", place: "right of api" },
    { id: "worker", text: "Payment worker", place: "below queue" },
    { id: "db", text: "Orders", shape: "cylinder", color: "teal", style: "fill", place: "below api" },
    { id: "slow", text: "Checkout is slow at noon", meaning: "pain", place: "below shop" },
    { id: "twice", text: "Some cards are charged twice when a job runs again", meaning: "pain", place: "right of worker" },
    { id: "which", text: "Do we keep card details, or let the bank do it?", meaning: "question", place: "above twice" },
  ],
  arrows: ["shop -> api: HTTPS", "api -> queue: jobs", "queue -> worker", "worker -> db: result", "api -> db: orders", "twice -> worker"],
};

/** A small PDF with one line of words on each page. */
export function pdf(pages: string[], [w, h] = [600, 800]): string {
  const objects = ["<</Type/Catalog/Pages 2 0 R>>", `<</Type/Pages/Kids[${pages.map((_, k) => `${4 + k * 2} 0 R`).join(" ")}]/Count ${pages.length}>>`, "<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>"];
  pages.forEach((words, k) => {
    const draw = `0.2 0.4 0.9 rg 0 0 ${w} 60 re f 0 g BT /F1 40 Tf 40 ${h - 100} Td (${words}) Tj ET`;
    objects.push(`<</Type/Page/Parent 2 0 R/MediaBox[0 0 ${w} ${h}]/Resources<</Font<</F1 3 0 R>>>>/Contents ${5 + k * 2} 0 R>>`, `<</Length ${draw.length}>>stream\n${draw}\nendstream`);
  });
  let out = "%PDF-1.4\n";
  const at = objects.map((o, k) => ((out += `${k + 1} 0 obj${o}endobj\n`), out.length - `${k + 1} 0 obj${o}endobj\n`.length));
  const xref = out.length;
  return `${out}xref\n0 ${at.length + 1}\n0000000000 65535 f \n${at.map((n) => `${String(n).padStart(10, "0")} 00000 n \n`).join("")}trailer<</Size ${at.length + 1}/Root 1 0 R>>\nstartxref\n${xref}\n%%EOF`;
}

/** Whether the window of White on a Mac can be tried here, or why not. For `skip`. WHITE_NO_WINDOW leaves these out where somebody is working. */
export const noWindow = process.env.WHITE_NO_WINDOW ? "no windows wanted" : !(process.platform === "darwin" && /debug/.test(program)) && "only with a debug build on a Mac";
/** Opens a window behind all others, does these things in it one after the other, and gives back what came of them. */
export async function inWindow(env: NodeJS.ProcessEnv, lines: string[], file: string[] = []): Promise<string> {
  const dir = mkdtempSync(join(tmpdir(), "white-window-"));
  writeFileSync(join(dir, "do.txt"), [...lines, "close"].join("\n"));
  const child = spawn(program, ["window", ...file], { env: { ...env, WHITE_WINDOW_TRY: dir }, stdio: "ignore" }), ended = new Promise((done) => child.on("exit", done));
  const late = setTimeout(() => child.kill(), 40_000);
  await ended;
  clearTimeout(late);
  return existsSync(join(dir, "said.txt")) ? readFileSync(join(dir, "said.txt"), "utf8") : "nothing";
}

/** Until the board stands still. Counted in pictures and not in time: without a graphics card the next one can take longer than one thinks. */
export const rest = (p: Page) => p.evaluate(() => new Promise<void>((done) => {
  let last = "", same = 0, left = 400;
  const look = () => {
    const now = JSON.stringify((window as any).whiteboard.view);
    same = now === last ? same + 1 : 0;
    last = now;
    same >= 4 || !left-- ? done() : requestAnimationFrame(look);
  };
  requestAnimationFrame(look);
}));
