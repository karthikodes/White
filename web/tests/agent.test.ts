// A real MCP client and a real browser on the same board at the same time.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { after, before, test } from "node:test";
import type { Browser, Page } from "playwright-core";
import { type AgentHands, type Running, SHOP, browser, item, open, overHttp, overStdio, pause, spot, start, stopAll } from "./kit.ts";

let s: Running, b: Browser, p: Page, claude: AgentHands;
const saved = async () => {
  await pause(500);
  return JSON.parse(readFileSync(s.file, "utf8"));
};
before(async () => {
  s = await start();
  b = await browser();
  p = await open(b, s.address);
  claude = await overHttp(s.address);
});
after(stopAll);

test("the client sees the tools, and they explain themselves", async () => {
  const { tools } = await claude.client.listTools();
  assert.deepEqual(tools.map((t) => t.name).sort(), ["arrange", "draw", "look", "map", "picture", "say", "wait"]);
  assert.ok(tools.every((t) => t.description!.length > 40 && t.inputSchema.type === "object"));
  // Every agent pays for this on every turn. Version 1 took 8,875 characters.
  const cost = claude.client.getInstructions()!.length + tools.reduce((n, t) => n + JSON.stringify([t.name, t.description, t.inputSchema]).length, 0);
  assert.ok(cost < 3700, `${cost} characters`);
  assert.match(claude.client.getInstructions()!, /wait/);
});

test("an agent draws over HTTP while a person drags a box, and both survive", async () => {
  await claude.call("change", { doing: "First two boxes", add: SHOP.add.slice(0, 3), arrows: ["shop -> api: HTTPS"] });
  await p.waitForFunction(() => (window as any).whiteboard.items.size === 4);
  await pause(1200);
  // A person who has moved the board keeps their view, so the places below stay where they are.
  await p.mouse.move(700, 200);
  await p.mouse.wheel(2, 2);
  await pause(300);
  const from = await spot(p, "api"), first = await item(p, "api");
  await p.mouse.move(from.x, from.y);
  await p.mouse.down();
  await p.mouse.move(from.x + 60, from.y + 40, { steps: 5 });
  // In the middle of the drag the agent draws the rest, and also tries to move, reword and colour the held box.
  const drawing = claude.call("change", {
    ...SHOP, add: SHOP.add.slice(3), arrows: SHOP.arrows.slice(1),
    edit: [{ id: "api", x: -4000, text: "Taken over", color: "violet" }],
  });
  for (let k = 0; k < 20; k++) {
    await p.mouse.move(from.x + 60 + k * 4, from.y + 40 + k * 9, { steps: 1 });
    await pause(15);
  }
  const answer = await drawing;
  await p.keyboard.down("ControlOrMeta");
  await p.mouse.move(from.x + 140, from.y + 230);
  await p.mouse.up();
  await p.keyboard.up("ControlOrMeta");
  assert.match(answer.text, /Not done, because the person comes first/);
  assert.match(answer.text, /"api": Person is moving or writing in it right now, so x, text was left alone/);

  const file = await saved();
  const on = Object.fromEntries(file.items.map((i: any) => [i.id, i]));
  const zoom = await p.evaluate(() => (window as any).whiteboard.view.zoom);
  assert.ok(Math.abs(on.api.x - first.x - 140 / zoom) < 2 && Math.abs(on.api.y - first.y - 230 / zoom) < 2, "the box is where the person dropped it");
  assert.equal(on.api.text, "Orders API");
  assert.equal(on.api.color, "violet", "what the person did not hold on to is the agent's to change");
  for (const i of SHOP.add) assert.ok(on[i.id], `${i.id} is on the board`);
  assert.equal(file.items.filter((i: any) => i.kind === "arrow").length, SHOP.arrows.length);
  assert.deepEqual([on.api.by, on.api.edited_by], ["Claude", "Person"]);
});

test("an agent that thought too long does not undo what the person did meanwhile", async () => {
  await claude.call("look");
  await p.keyboard.press("Escape");
  await pause(500);
  const old = await item(p, "slow"), at = await spot(p, "slow");
  await p.mouse.move(at.x, at.y);
  await p.mouse.down();
  await p.mouse.move(at.x - 60, at.y + 50, { steps: 6 });
  await p.mouse.up();
  await pause(150);
  const mine = await item(p, "slow");
  assert.notEqual(mine.x, old.x);
  // The agent still has the old picture. The place stays the person's, the colour goes through.
  const edit = { edit: [{ id: "slow", x: old.x, y: old.y, color: "violet" }] };
  const first = await claude.call("change", edit);
  assert.match(first.text, new RegExp(`"slow": Person moved it to ${mine.x},${mine.y} since you last looked, so x, y was left alone. Send it again`));
  await p.waitForFunction(() => (window as any).whiteboard.items.get("slow").color === "violet");
  assert.deepEqual([(await item(p, "slow")).x, (await item(p, "slow")).y], [mine.x, mine.y]);
  // It has been told now, so asking again means it.
  assert.doesNotMatch((await claude.call("change", edit)).text, /left alone/);
  await p.waitForFunction((x) => (window as any).whiteboard.items.get("slow").x === x, old.x);
});

test("the board calls the agent: a chat line goes out, an answer and a change come back", async () => {
  await claude.call("look");
  const waiting = claude.call("wait", { seconds: 20 });
  await p.waitForSelector("#agent.listening");
  await p.click("#ask");
  await p.fill("#say", "Add a cache next to the API please");
  await p.keyboard.press("Enter");
  const heard = await waiting;
  assert.match(heard.text, /They wrote:\nPerson: Add a cache next to the API please/);
  await claude.call("change", { doing: "Adding a cache", add: [{ id: "cache", text: "Cache", shape: "cylinder", place: "left of api" }], arrows: ["api -> cache"] });
  await claude.call("say", { text: "Done. Should it hold prices too?", choices: ["Yes", "No"] });
  await p.waitForSelector(".choices button");
  assert.ok(await item(p, "cache"));
  const answer = claude.call("wait", { seconds: 20 });
  await p.click('.choices button:has-text("Yes")');
  assert.match((await answer).text, /Person: Yes/);
});

test("a drag reaches the waiting agent as one change, after the person lets go", async () => {
  // Let go of the chat first.
  await p.keyboard.press("Escape");
  const waiting = claude.call("wait", { seconds: 20 });
  let back = false;
  waiting.then(() => (back = true));
  const at = await spot(p, "slow");
  await p.mouse.move(at.x, at.y);
  await p.mouse.down();
  for (let k = 1; k <= 30; k++) {
    await p.mouse.move(at.x - k * 2, at.y + k * 3);
    await pause(60);
  }
  await pause(1700);
  assert.equal(back, false, "nothing is told while the item is in hand");
  await p.mouse.up();
  const t = (await waiting).text;
  assert.equal(t.match(/moved it/g)?.length, 1, t);
  assert.match(t, /Person changed "Checkout is slow at noon": moved it/);
  assert.equal((await claude.call("wait", { seconds: 1 })).text.startsWith("Nothing new."), true);
});

test("one agent call is undone and brought back as one step, from the page", async () => {
  const before = await p.evaluate(() => (window as any).whiteboard.items.size);
  await claude.call("change", { doing: "Three more ideas", add: ["One", "Two", "Three"].map((text) => ({ text, meaning: "idea" })) });
  await p.waitForFunction((n) => (window as any).whiteboard.items.size === n + 3, before);
  // Offered next to what the agent is doing, and in the chat.
  await p.waitForSelector('#doing .turn:has-text("Undo")');
  await p.click("#ask");
  await p.click('.step:has-text("Three more ideas") .turn:has-text("Undo")');
  await p.waitForFunction((n) => (window as any).whiteboard.items.size === n, before);
  assert.match((await claude.call("look")).text, /Person undid your step "Three more ideas"/);
  await p.click('.step:has-text("Three more ideas") .turn:has-text("Bring back")');
  await p.waitForFunction((n) => (window as any).whiteboard.items.size === n + 3, before);
  await p.keyboard.press("Escape");
});

test("the view follows the agent until the person takes it, and nothing hides under the chat", async () => {
  const fresh = await start();
  const page = await open(b, fresh.address), agent = await overHttp(fresh.address);
  const hidden = () => page.evaluate(() => {
    const { items, view } = (window as any).whiteboard;
    const covers = ["#lines", "#doing", "#ready", "#talk form", "#dock", "#zoom", "#title", "#actions"].map((s) => document.querySelector(s)!.getBoundingClientRect()).filter((r) => r.width);
    return [...items.values()].filter((i: any) => i.kind !== "arrow").filter((i: any) => {
      const [x, y, r, t] = [(i.x - view.x) * view.zoom, (i.y - view.y) * view.zoom, (i.x + i.w - view.x) * view.zoom, (i.y + i.h - view.y) * view.zoom];
      return x < 0 || y < 0 || r > innerWidth || t > innerHeight || covers.some((c) => x < c.right && r > c.left && y < c.bottom && t > c.top);
    }).map((i: any) => i.id);
  });
  const where = () => page.evaluate(() => JSON.stringify((window as any).whiteboard.view));
  await agent.call("change", SHOP);
  await pause(700);
  assert.deepEqual(await hidden(), []);
  // The second step: a wide section below, and to the left.
  await agent.call("change", {
    doing: "What is still open",
    add: [{ id: "open", kind: "section", text: "Still open", x: -1100, y: 420 },
      ...["Name", "Price", "Voice", "Phone", "Languages"].map((text) => ({ id: text.toLowerCase(), kind: "note", text: `${text}?`, meaning: "question", place: "inside open" }))],
  });
  await pause(700);
  assert.deepEqual(await hidden(), []);
  // Its words, with answers to click, take room as well.
  await pause(2500);
  await agent.call("say", { text: "Five things are open. Which one first?", choices: ["Name", "Price", "Voice"] });
  await page.waitForSelector(".choices button");
  await pause(700);
  assert.deepEqual(await hidden(), []);
  // Now the person moves the board: the view is theirs.
  await page.mouse.move(700, 300);
  await page.mouse.wheel(30, 40);
  await pause(200);
  const mine = await where();
  await agent.call("change", { add: [{ id: "far", text: "Far away", x: 4000, y: 3000 }] });
  await pause(700);
  assert.equal(await where(), mine);
  // Showing everything gives it back.
  await page.keyboard.press("1");
  await pause(700);
  await agent.call("change", { add: [{ id: "further", text: "Further", x: 4600, y: 3000 }] });
  await pause(700);
  assert.deepEqual((await hidden()).includes("further"), false);
  await page.context().close();
});

test("words being written stay the person's, and a wait can be broken off", async () => {
  await p.keyboard.press("1");
  await pause(600);
  const at = await spot(p, "twice");
  await p.mouse.dblclick(at.x, at.y);
  await p.keyboard.press("ControlOrMeta+a");
  await p.keyboard.type("Cards charged");
  const r = await claude.call("change", { edit: [{ id: "twice", text: "The agent's words" }] });
  assert.match(r.text, /"twice": Person is moving or writing in it right now, so text was left alone/);
  await p.keyboard.type(" twice");
  await p.keyboard.press("Escape");
  await p.keyboard.press("Escape");
  assert.equal((await item(p, "twice")).text, "Cards charged twice");
  assert.match((await claude.call("wait", { seconds: 5 })).text, /changed the words from "Some cards[^"]*" to "Cards charged twice"/);

  const stop = new AbortController();
  const waiting = claude.client.callTool({ name: "wait", arguments: {} }, undefined, { signal: stop.signal, timeout: 60_000 });
  await p.waitForSelector("#agent.listening");
  stop.abort();
  await assert.rejects(waiting);
  await p.waitForSelector("#agent:not(.listening)");
  // What is written while nobody listens is kept for the next time.
  await p.keyboard.press("/");
  await p.fill("#say", "Still there?");
  await p.keyboard.press("Enter");
  assert.match((await claude.call("wait", { seconds: 5 })).text, /Person: Still there\?/);
  await p.keyboard.press("Escape");
});

test("a second agent joins the open board over stdio", async () => {
  const codex = await overStdio(s.file);
  try {
    assert.match((await codex.call("look", { open: true })).text, /^\? Do we keep card details, or let the bank do it\?$/m);
    const r = await codex.call("change", { edit: [{ id: "which", done: true }] });
    assert.match(r.text, /Done/);
    await p.waitForFunction(() => (window as any).whiteboard.items.get("which").done === true);
    assert.equal((await item(p, "which")).edited_by, "Codex");
    assert.doesNotMatch((await codex.call("look", { only_open: true })).text, /Do we keep card details/);
    const names = await p.evaluate(() => (window as any).whiteboard.app.agents.map((a: any) => a.name));
    assert.ok(names.includes("Codex") && names.includes("Claude"), names.join());
  } finally {
    await codex.close();
  }
  await p.waitForFunction(() => !(window as any).whiteboard.app.agents.some((a: any) => a.name === "Codex"));
});

test("over stdio with no board open, the program opens the file itself", async () => {
  const file = s.file.replace(/\.json$/, "-alone.json");
  const a = await overStdio(file);
  const r = await a.call("change", SHOP);
  assert.match(r.text, /Added shop/);
  const pic = await a.call("picture");
  assert.equal(pic.image!.subarray(1, 4).toString(), "PNG");
  await a.close();
  await pause(400);
  assert.equal(JSON.parse(readFileSync(file, "utf8")).items.length, 15);
});

test("the newest protocol, without sessions, works too", async () => {
  const meta = {
    "io.modelcontextprotocol/protocolVersion": "2026-07-28",
    "io.modelcontextprotocol/clientInfo": { name: "gemini-cli", version: "1" },
    "io.modelcontextprotocol/clientCapabilities": {},
  };
  const r = await fetch(`${s.base}/mcp`, {
    method: "POST",
    headers: {
      Authorization: `Bearer ${s.key}`,
      "Content-Type": "application/json", Accept: "application/json, text/event-stream",
      "MCP-Protocol-Version": "2026-07-28", "Mcp-Method": "tools/call", "Mcp-Name": "change",
    },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name: "change", arguments: { add: [{ id: "gem", text: "From Gemini" }] }, _meta: meta } }),
  });
  const body = await r.text();
  assert.equal(r.status, 200, body);
  assert.match(body, /Added gem/);
  await p.waitForFunction(() => (window as any).whiteboard.items.get("gem")?.by === "Gemini");
});

test("mistakes come back as words that say what to fix", async () => {
  const r = await claude.call("change", { add: [{ id: "x", text: "X", place: "right of storefront-api" }], arrows: ["x -> apii"] });
  assert.equal(r.wrong, true);
  assert.match(r.text, /Nothing was changed. 2 things to fix/);
  assert.match(r.text, /Did you mean "api"\?/);
  assert.equal(await item(p, "x").then((i) => i.id), undefined);
});

test("other websites and other host names get nothing", async () => {
  const ask = (headers: Record<string, string>, path = "/hello") => fetch(s.base + path, { headers: { "x-key": s.key, ...headers } });
  assert.equal((await ask({})).status, 200);
  assert.equal((await ask({ "x-key": "" })).status, 401);
  assert.equal((await ask({ "x-key": s.key.slice(1) + "0" }, "/mcp")).status, 401);
  assert.equal((await ask({ Origin: "https://example.com" })).status, 403);
  assert.equal((await ask({ Origin: "https://example.com" }, "/mcp")).status, 403);
  // A name that points at this computer but is not this board.
  const { request } = await import("node:http");
  const status = await new Promise((done) => {
    const u = new URL(s.address);
    request({ host: u.hostname, port: u.port, path: "/hello", headers: { Host: "evil.example", "x-key": s.key } }, (r) => done(r.statusCode)).end();
  });
  assert.equal(status, 403);
});
