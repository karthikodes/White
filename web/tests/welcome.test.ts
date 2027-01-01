// The two questions at the first start, and the three from the menu: when they come, what they change, and that nothing happens unasked.
import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import type { Browser, Page } from "playwright-core";
import { mkdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { browser, newFile, open, ownFolders, pause, program, rest, run, start, stopAll, surroundings } from "./kit.ts";
import { CLAUDE, CODEX, stand, type Stand } from "./standin.ts";

let b: Browser;
before(async () => void (b = await browser()));
after(stopAll);

/** A White that was never used, with these answers about the computer. */
async function fresh(setup: object = {}, how: Parameters<typeof open>[2] = {}, more: Partial<Stand> = {}): Promise<{ p: Page; s: Stand; ask: Awaited<ReturnType<typeof start>>["ask"] }> {
  const w = await start();
  let s!: Stand;
  const p = await open(b, w.address, { calm: true, ...how, before: async (p) => void (s = await stand(p, setup, more)) });
  return { p, s, ask: w.ask };
}
const up = (p: Page) => p.waitForSelector("#welcome");
const at = (p: Page) => p.locator("#welcome .now h1").textContent();
const on = (p: Page) => p.locator("#welcome .now .on");
const gone = (p: Page) => p.waitForFunction(() => !document.querySelector("#welcome"));
const names = (p: Page) => p.evaluate(() => [...(window as any).whiteboard.items.values()].map((i: any) => i.text).filter(Boolean));

/** All three questions, as the menu asks them. */
async function asked(setup: object = {}, how: Parameters<typeof open>[2] = {}) {
  const r = await fresh({ done: true, ...setup }, how);
  await r.p.waitForFunction(() => (window as any).whiteboard?.app.ready);
  await r.p.locator("#menu").click();
  await r.p.getByRole("button", { name: "Set up White" }).click();
  await up(r.p);
  return r;
}

test("it comes by itself once, and never to somebody who has drawn before", async () => {
  const { p, s } = await fresh();
  await up(p);
  assert.deepEqual(s.said, [{ path: "/setup", body: { done: true } }], "being shown is all it notes down");
  // The tab is closed in the middle.
  await p.reload();
  await p.waitForFunction(() => (window as any).whiteboard?.app.ready);
  await pause(300);
  assert.equal(await p.locator("#welcome").count(), 0);
  assert.equal(await p.locator("#starts").isVisible(), true);

  // A board with something on it, and a White that is new to these questions.
  const w = await start();
  await run(["draw", w.file], ["Oven -> Bread"]);
  let old!: Stand;
  const q = await open(b, w.address, { before: async (p) => void (old = await stand(p)) });
  await pause(400);
  assert.equal(await q.locator("#welcome").count(), 0);
  // Also not on the next empty board.
  assert.equal(old.setup.done, true);
  await q.locator("#menu").click();
  await q.getByRole("button", { name: "Set up White" }).click();
  await up(q);
});

test("a look changes the whole page at the press, and the program keeps it", async () => {
  const { p, s } = await asked();
  const ground = () => p.evaluate(() => getComputedStyle(document.querySelector("#welcome")!).backgroundImage), before = await ground();
  await p.getByRole("radio", { name: "Night" }).click();
  assert.notEqual(await ground(), before);
  assert.equal(await p.evaluate(() => document.documentElement.classList.contains("dark")), true);
  await p.getByRole("radio", { name: "Notebook" }).click();
  assert.equal(await p.evaluate(() => document.documentElement.classList.contains("drawn")), true);
  assert.deepEqual(s.said.filter((x) => x.body.look).map((x) => x.body.look), ["night", "notebook"]);
  assert.equal(await p.getByRole("radio", { name: "Notebook" }).getAttribute("aria-checked"), "true");
});

test("the first time there are two questions, and none for somebody whose AI has installed White", async () => {
  const { p } = await fresh();
  await up(p);
  assert.equal(await at(p), "Who draws with you?");
  assert.deepEqual([await p.locator("#welcome .stop1").count(), await p.locator("#welcome .back").count(), await p.locator("#welcome .join").count()], [2, 1, 1]);
  for (const connected of ["yes", "plugin"] as const) {
    const { p, s } = await fresh({ programs: [{ ...CLAUDE, connected }, CODEX] });
    await p.waitForFunction(() => (window as any).whiteboard?.app.ready);
    await pause(400);
    assert.deepEqual([await p.locator("#welcome").count(), await p.locator("#starts").isVisible(), s.setup.done], [0, true, true], connected);
  }
});

test("programs are there at once, whoever is signed in is found out later, and the button says what it does", async () => {
  const { p, s } = await fresh({ programs: [{ ...CLAUDE, signed_in: null }, { ...CODEX, signed_in: null }, { ...CODEX, id: "local", name: "LM Studio", found: false, needs: "Needs LM Studio or Ollama" }] });
  await up(p);
  const row = (name: string) => p.getByRole("checkbox", { name: new RegExp(`^${name}`) });
  assert.match((await row("Claude Code").textContent())!, /Found$/);
  assert.equal(await on(p).textContent(), "Connect both");
  Object.assign(s.setup.programs[0], { signed_in: true });
  Object.assign(s.setup.programs[1], { signed_in: false });
  await p.waitForFunction(() => /Found, signed in/.test(document.querySelector(".ais")!.textContent!) && /not signed in yet/.test(document.querySelector(".ais")!.textContent!));
  await row("Codex").click();
  assert.equal(await on(p).textContent(), "Connect Claude Code");
  // One that is not there cannot be ticked, and says what it needs.
  await row("LM Studio").click({ force: true });
  assert.equal(await row("LM Studio").getAttribute("aria-checked"), "false");
  assert.match((await row("LM Studio").textContent())!, /Needs LM Studio/);
  await p.locator("#welcome summary").click();
  assert.match((await p.locator("#welcome details").textContent())!, /claude mcp add .*To undo it:claude mcp remove white$/);
  await row("Claude Code").click();
  assert.equal(await on(p).textContent(), "Nobody for now");
  await row("Another app").click();
  assert.match((await p.locator("#welcome .below").last().textContent())!, /"mcpServers":\{"white":\{"command":"\/opt\/white\/bin\/white"/);
  assert.equal(await on(p).textContent(), "Next");
  assert.deepEqual(s.said.map((x) => x.path), ["/setup"], "nothing was changed on the computer so far");
  await on(p).click();
  assert.equal(await at(p), "What are you working on?");
  assert.equal(s.said.some((x) => x.path === "/setup/connect"), false);
});

test("one that cannot be connected says why in its row, and the other counts", async () => {
  const { p, s } = await fresh({}, {}, { wait: 250, answers: { codex: { wrong: "It could not be added. Codex says: no room left.", next: "by hand", run: "codex mcp add white" } } });
  await up(p);
  await on(p).click();
  await p.waitForFunction(() => [...document.querySelectorAll(".ais small")].filter((e) => e.textContent === "Connecting").length === 2);
  assert.equal(await on(p).isDisabled(), true);
  await p.waitForSelector("#welcome .wrong");
  assert.match((await p.locator("#welcome .below", { has: p.locator(".wrong") }).textContent())!, /Codex says: no room left\. In a terminal:codex mcp add white/);
  assert.equal(await at(p), "Who draws with you?");
  assert.equal(await on(p).textContent(), "Next");
  assert.deepEqual(s.said.at(-1), { path: "/setup", body: { with: "claude" } });
  // Ticked again it tries again. Now White is in there, and only the sign-in is missing.
  s.answers = { codex: { ok: true, wrong: "Nobody is signed in there.", next: "login", run: "codex login" } };
  await p.getByRole("checkbox", { name: "Codex" }).click();
  assert.equal(await on(p).textContent(), "Connect Codex");
  await on(p).click();
  await p.waitForFunction(() => /nobody is signed in there.*codex login/.test(document.querySelector(".ais")!.textContent!));
  assert.match((await p.getByRole("checkbox", { name: "Codex" }).textContent())!, /Connected, not signed in yet/);
  await on(p).click();
  await p.waitForFunction(() => document.querySelector("#welcome .now h1")!.textContent === "What are you working on?");
  assert.deepEqual(s.said.filter((x) => x.path === "/setup/connect").map((x) => x.body.id), ["claude", "codex", "codex"]);
  assert.match((await p.locator("#welcome .now .in > p").first().textContent())!, /Claude draws your first board/);
});

test("the first sentence is the first line of the chat, and without an AI the forms lie ready", async () => {
  const one = await fresh();
  await up(one.p);
  await on(one.p).click();
  await one.p.waitForFunction(() => document.querySelector("#welcome .now textarea"));
  await one.p.getByRole("button", { name: "Plan a project" }).click();
  await one.p.keyboard.type("a second coffee shop");
  await one.p.keyboard.press("Enter");
  await gone(one.p);
  await one.p.waitForFunction(() => /Plan a project: a second coffee shop/.test(document.querySelector("#lines")!.textContent!));
  assert.deepEqual(await names(one.p), []);

  // The five beginnings, with nobody there.
  const alone = async () => {
    const r = await fresh({ programs: [{ ...CLAUDE, found: false, needs: "Not on this computer" }] });
    await up(r.p);
    assert.match((await r.p.locator("#welcome .now .in > p").textContent())!, /found no AI/);
    assert.ok(await r.p.locator("#welcome .now .ideas").isHidden());
    await on(r.p).click();
    return r.p;
  };
  const press = async (name: string, words = "") => {
    const p = await alone();
    if (words) await p.locator("#welcome textarea").fill(words);
    await p.locator("#welcome").getByRole("button", { name, exact: true }).click();
    await gone(p);
    await pause(250);
    return p;
  };
  await Promise.all([
    press("Plan a project", 'Our "second" shop').then(async (p) => assert.deepEqual((await names(p)).slice(0, 2), ['Our "second" shop', "Now"])),
    press("Decide something").then(async (p) => assert.ok((await names(p)).includes("What do we decide?"))),
    press("Explain how it works").then(async (p) => assert.ok((await names(p)).includes("Database"))),
    press("Draw it", "We're opening a second coffee shop in spring and need to plan it").then(async (p) => {
      const all = await p.evaluate(() => Object.fromEntries([...(window as any).whiteboard.items.values()].filter((i: any) => i.kind === "box").map((i: any) => [i.text.split(" ")[0], [i.x, i.y, i.x + i.w, i.y + i.h]]))) as Record<string, number[]>;
      const mid = all["We're"]!, left = mid[0]! - all.Why![2]!, right = all.What![0]! - mid[2]!;
      assert.ok(left > 60 && Math.abs(left - right) < 60 && mid[1]! > all.Why![1]! && mid[3]! < all.How![3]!, JSON.stringify(all));
    }),
    press("Empty board").then(async (p) => assert.deepEqual([await names(p), await p.locator("#starts").isVisible()], [[], true])),
    press("Map my code").then(async (p) => assert.match((await p.locator("#pop").textContent())!, /Which project\?/)),
  ]);
});

test("whoever leaves keeps what was answered, and nothing else happened", async () => {
  const { p, s } = await asked();
  await p.getByRole("radio", { name: "Night" }).click();
  await on(p).click();
  await p.keyboard.press("Escape");
  await gone(p);
  assert.deepEqual(s.said.map((x) => [x.path, x.body]), [["/setup", { look: "night" }], ["/setup", { done: true }]]);
  assert.equal(await p.evaluate(() => document.documentElement.classList.contains("dark")), true);
  assert.match((await p.locator("#notes").textContent())!, /menu, under "Set up White"/);
  assert.equal(await p.evaluate(() => document.activeElement!.id), "board");
  // Nothing on a Mac either, unless it is ticked.
  const two = await fresh({ mac: true });
  await up(two.p);
  await on(two.p).click();
  await two.p.waitForFunction(() => document.querySelector("#welcome .now textarea"));
  await two.p.getByRole("checkbox", { name: "Also put White in my Applications" }).click();
  assert.equal(two.s.said.some((x) => x.path === "/setup/app"), false);
  await two.p.getByRole("button", { name: "Empty board" }).click();
  await two.p.waitForFunction(() => /in your Applications now/.test(document.querySelector("#notes")!.textContent!));
});

test("keys alone are enough, each heading is said, and only the page in front can be reached", async () => {
  const { p, s } = await asked();
  const focused = () => p.evaluate(() => document.activeElement!.textContent);
  assert.equal(await focused(), "How should it look?");
  await p.keyboard.press("3");
  assert.equal(await p.evaluate(() => document.documentElement.classList.contains("dark")), true);
  await p.keyboard.press("ArrowRight");
  assert.equal(await focused(), "Notebook");
  await p.keyboard.press("ArrowUp");
  assert.equal(await focused(), "Day");
  await p.keyboard.press("Enter");
  assert.equal(await focused(), "Who draws with you?");
  assert.ok(await p.locator("#welcome .now .ideas").isVisible());
  assert.deepEqual(await p.evaluate(() => [...document.querySelectorAll<HTMLElement>("#welcome .stop1")].map((e) => e.inert)), [true, false, true]);
  await p.keyboard.press("2");
  assert.equal(await on(p).textContent(), "Connect Claude Code");
  await p.keyboard.press("ArrowUp");
  await p.keyboard.press("Space");
  assert.equal(await on(p).textContent(), "Nobody for now");
  await p.keyboard.press("Enter");
  assert.equal(await focused(), "What are you working on?");
  // Whoever just writes is understood, also when it begins with a number or a key of the board.
  await p.keyboard.type("My team");
  assert.equal(await p.locator("#welcome textarea").inputValue(), "My team");
  await p.locator("#welcome textarea").fill("");
  await p.locator("#welcome .now h1").focus();
  await p.keyboard.type("3 new shops");
  assert.equal(await p.locator("#welcome textarea").inputValue(), "3 new shops");
  await p.keyboard.press("Enter");
  await gone(p);
  await p.waitForFunction(() => [...(window as any).whiteboard.items.values()].some((i: any) => i.text === "3 new shops"));
  assert.deepEqual(s.said.filter((x) => x.body.look).map((x) => x.body.look), ["night", "notebook", "day"]);
});

test("it fits a phone and a low window: what is in it scrolls, and the buttons stay", async () => {
  for (const [w, h, touch] of [[360, 640, true], [1100, 600, false], [1280, 480, false]] as const) {
    const { p } = await asked({ mac: true, programs: [CLAUDE, CODEX, { ...CODEX, id: "local", name: "A model on this computer" }] }, { w, h, touch });
    for (let n = 0; n < 3; n++) {
      const r = await p.evaluate(() => {
        const card = document.querySelector("#welcome .now section")!.getBoundingClientRect(), on = document.querySelector("#welcome .now .on")!.getBoundingClientRect(), top = document.querySelector("#welcome .top")!.getBoundingClientRect();
        const wide = [...document.querySelectorAll("#welcome .now .in *")].filter((e) => e.getBoundingClientRect().right > card.right + 1).length;
        return { left: card.left, right: innerWidth - card.right, over: card.top - top.bottom, under: innerHeight - card.bottom, on: innerHeight - on.bottom, wide, moved: document.querySelector("#welcome")!.scrollLeft };
      });
      assert.ok(r.left >= 10 && r.right >= 10 && r.over >= 4 && r.under >= 8 && r.on >= 16, `${w}x${h}, step ${n + 1}: ${JSON.stringify(r)}`);
      assert.deepEqual([r.wide, r.moved], [0, 0], `${w}x${h}, step ${n + 1}`);
      if (n < 2) await on(p).click();
      await pause(n ? 700 : 100);
    }
  }
});

const client = new URL("../node_modules/@modelcontextprotocol/sdk/dist/esm/client/", import.meta.url).href;
/** A Claude Code that can be asked who is signed in, gets White as a tool, and draws when it is called. */
const PRETEND = `#!/usr/bin/env node
import { appendFileSync, readFileSync, writeFileSync } from "node:fs";
import { Client } from "${client}index.js";
import { StdioClientTransport } from "${client}stdio.js";
const a = process.argv.slice(2), at = (k) => a[a.indexOf(k) + 1], out = (o) => process.stdout.write(JSON.stringify(o) + "\\n");
appendFileSync("LOG", JSON.stringify(a[0] === "mcp" ? a : [a[0]]) + "\\n");
if (a[0] === "auth") { console.log('{ "loggedIn": true }'); process.exit(0); }
if (a[1] === "add") { const [command, ...args] = a.slice(a.indexOf("--") + 1); writeFileSync(process.env.CLAUDE_CONFIG_DIR + "/.claude.json", JSON.stringify({ mcpServers: { white: { command, args } } })); process.exit(0); }
if (a[0] === "mcp") process.exit(1);
const said = readFileSync(0, "utf8"), server = JSON.parse(at("--mcp-config")).mcpServers.white, c = new Client({ name: "claude-code", version: "1" });
await c.connect(new StdioClientTransport({ command: server.command, args: server.args, env: { ...process.env, ...server.env } }));
out({ type: "system", subtype: "init", session_id: "t", tools: (await c.listTools()).tools.map((t) => "mcp__white__" + t.name) });
await new Promise((r) => setTimeout(r, 1200));
if (said.includes("second coffee shop")) await c.callTool({ name: "draw", arguments: { lines: "# Second coffee shop\\nFind a place -> Sign the lease -> Open\\nGift cards [maybe]\\n? Which month\\n? Which place\\n" + ["Money", "Team", "Menu", "Works", "Launch"].map((n) => n + ":\\n  [ ] First\\n  [ ] Second\\n").join("") } });
out({ type: "assistant", message: { content: [{ type: "tool_use", name: "mcp__white__say", input: {} }] } });
await c.callTool({ name: "say", arguments: { text: "The way to the opening." + " Tell me the month and the place, and I add the dates to each step.".repeat(4) } });
await new Promise((r) => setTimeout(r, 900));
out({ type: "result", subtype: "success", is_error: false, result: "Done.", session_id: "t" });
await c.close();
process.exit(0);
`;

/** A computer with the pretend Claude Code, on which White was never started. */
async function newComputer(how: Parameters<typeof open>[2] = {}) {
  const { env: around, log } = surroundings({ claude: PRETEND }), own = ownFolders(false), env: NodeJS.ProcessEnv = { ...own, WHITE_ONLY_PATH: around.WHITE_ONLY_PATH, HOME: join(own.WHITE_DATA!, "../home") };
  for (const f of [env.HOME!, env.CLAUDE_CONFIG_DIR!, env.CODEX_HOME!]) mkdirSync(f, { recursive: true });
  const w = await start(newFile("first.board.json"), undefined, [], env);
  return { env, log, w, p: await open(b, w.address, { calm: true, ...how }) };
}

test("the whole way with the real program: from the first page to the first board, and the next page knows", async () => {
  const { env, log, w, p } = await newComputer(), setup = () => JSON.parse(readFileSync(join(env.WHITE_DATA!, "setup.json"), "utf8"));
  await up(p);
  await p.waitForFunction(() => /Found, signed in/.test(document.querySelector(".ais")!.textContent!));
  assert.match((await p.getByRole("checkbox", { name: "Codex" }).textContent())!, /Not on this computer/);
  assert.deepEqual(log().filter((a) => a[0] === "mcp"), [], "looking connects nobody");
  await on(p).click();
  await p.waitForFunction(() => document.querySelector("#welcome .now textarea"));
  assert.deepEqual(log().filter((a) => a[0] === "mcp"), [["mcp", "add", "--scope", "user", "white", "--", program, "mcp"]]);
  await p.keyboard.type("We're opening a second coffee shop");
  await p.keyboard.press("Enter");
  await gone(p);
  assert.equal(await p.locator("#empty h1").textContent(), "Claude is drawing");
  await p.waitForFunction(() => (window as any).whiteboard.items.size >= 6);
  assert.equal(await p.locator("#empty").isVisible(), false);
  await p.waitForFunction(() => /The way to the opening/.test(document.querySelector("#lines")!.textContent!));
  assert.deepEqual(await p.evaluate(() => (window as any).whiteboard.app.lines.filter((l: any) => !l.step).slice(0, 2).map((l: any) => `${l.who}: ${l.text.split(" Tell")[0]}`)), ["Person: We're opening a second coffee shop", "Claude: The way to the opening."]);
  assert.equal(await p.locator("#lines p b").first().textContent(), "You", "on one's own screen");
  // Then the board gets the room: the chat closes, the answer stays as a bubble, and nothing lies under it.
  const covered = () => p.evaluate(() => {
    const { items, view } = (window as any).whiteboard, top = document.querySelector("#talk")!.getBoundingClientRect().top;
    return [...items.values()].filter((i: any) => i.kind !== "arrow" && (i.y + i.h - view.y) * view.zoom > top).length;
  });
  const zoom = () => p.evaluate(() => (window as any).whiteboard.view.zoom), before = await zoom();
  await p.waitForFunction(() => !document.querySelector("#talk")!.classList.contains("open"));
  await rest(p);
  assert.match((await p.locator("#lines").textContent())!, /The way to the opening/);
  assert.deepEqual([await covered(), await zoom() > before], [0, true]);
  await p.mouse.click(12, 450);
  await p.waitForFunction(() => document.querySelector<HTMLElement>("#lines")!.hidden);
  // Any later question is an ordinary one. The chat stays, and all that comes into it leaves the board free.
  await p.locator("#all").click();
  await p.keyboard.press("/");
  await p.keyboard.type("And the second coffee shop?");
  await p.keyboard.press("Enter");
  await p.waitForFunction(() => (window as any).whiteboard.app.lines.filter((l: any) => l.agent && !l.step).length === 2 && document.querySelectorAll("#ready button").length > 2);
  await pause(900);
  await rest(p);
  assert.deepEqual([await p.locator("#talk.open").count(), await covered()], [1, 0]);
  // Its ideas stand there pale, which is the usual.
  assert.equal(await p.evaluate(() => [...(window as any).whiteboard.items.values()].some((i: any) => i.maybe)), true);
  assert.deepEqual(setup(), { done: true, look: null, ideas: "suggest" });
  // Another browser, or the window on a Mac, is dressed the same and asks nothing.
  const q = await open(b, w.address, { calm: true });
  await q.waitForFunction(() => (window as any).whiteboard?.app.ready);
  await pause(300);
  assert.equal(await q.locator("#welcome").count(), 0);
  await q.keyboard.press("Escape");
  await q.locator("#look").click();
  await q.getByRole("button", { name: "Notebook" }).click();
  await p.waitForFunction(() => document.documentElement.classList.contains("drawn"));
  assert.equal(setup().look, "notebook");
  // `white setup` asks again.
  await p.goto((await run(["setup"], [], 0, env)).out.match(/http\S+/)![0]);
  await up(p);
  assert.doesNotMatch(p.url(), /setup/);
});

test("a look from before is handed up once, and a board in use gets the first one beside it", async () => {
  const env = ownFolders(), w = await start(newFile(), undefined, [], env);
  await run(["draw", w.file], ["Oven -> Bread"]);
  const p = await open(b, w.address, { calm: true, before: (p) => p.addInitScript(() => localStorage.setItem("whiteboard-theme", "night")) });
  for (let k = 0; k < 40 && !/night/.test(readFileSync(join(env.WHITE_DATA!, "setup.json"), "utf8")); k++) await pause(50);
  assert.deepEqual(JSON.parse(readFileSync(join(env.WHITE_DATA!, "setup.json"), "utf8")), { done: true, look: "night", ideas: "suggest" });
  await p.locator("#menu").click();
  await p.getByRole("button", { name: "Set up White" }).click();
  await up(p);
  await on(p).click();
  await on(p).click();
  await p.locator("#welcome textarea").fill("Bakery on wheels");
  await p.keyboard.press("Enter");
  await p.waitForURL((u) => !w.address.endsWith(u.pathname));
  await p.waitForFunction(() => [...((window as any).whiteboard?.items.values() ?? [])].some((i: any) => i.text === "Bakery on wheels"));
  await p.goBack();
  await p.waitForFunction(() => (window as any).whiteboard?.items.size === 3);
});

test("whoever writes or looks elsewhere when the first board is finished keeps the chat and the view", async () => {
  await Promise.all([async (p: Page) => void (await p.locator("#say").fill("And what does it cost")), async (p: Page) => void (await p.mouse.move(600, 200), await p.mouse.wheel(0, 90))].map(async (act) => {
    const { p } = await newComputer();
    await up(p);
    await on(p).click();
    await on(p).click();
    await p.waitForFunction(() => document.querySelector("#welcome .now textarea"));
    await p.keyboard.type("A second coffee shop");
    await p.keyboard.press("Enter");
    await gone(p);
    await p.waitForFunction(() => (window as any).whiteboard.items.size >= 6);
    await act(p);
    await p.waitForFunction(() => (window as any).whiteboard.app.lines.some((l: any) => l.agent && !l.step));
    await rest(p);
    const view = () => p.evaluate(() => JSON.stringify((window as any).whiteboard.view)), before = await view();
    // Its call ends 900 ms after its last words, and 700 ms later the chat would close.
    await pause(2300);
    assert.equal(await p.locator("#talk.open").count(), 1);
    if (!await p.locator("#say").inputValue()) assert.equal(await view(), before);
  }));
});
