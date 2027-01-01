// Somebody who has never seen this: only the mouse (or a finger) and the words they write. No keys, no search box.
// Counts every click, and fails when it takes more than it should.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { after, before, test } from "node:test";
import type { Browser, Page } from "playwright-core";
import { type AgentHands, type Running, browser, open, newFile, overHttp, pause, rest, run, spot, start, stopAll } from "./kit.ts";

let s: Running, b: Browser, claude: AgentHands;
before(async () => {
  [s, b] = await Promise.all([start(), browser()]);
});
after(stopAll);
const all = (p: Page) => p.evaluate(() => [...(window as any).whiteboard.items.values()].map((i: any) => ({ ...i })));
const until = (p: Page, n: number) => p.waitForFunction((n) => (window as any).whiteboard.items.size === n, n);
/** Where the plus next to an item is, on the screen. */
const plus = async (p: Page, id: string) => {
  const at = await spot(p, id);
  return [at.x + at.w / 2 + 24, at.y] as const;
};
const shots = process.env.SHOTS;

/** Nothing at the edges may lie over anything else there. */
async function apart(p: Page, where: string): Promise<void> {
  const over = await p.evaluate(() => {
    const list = ["#title", "#actions", "#zoom", "#dock", "#lines", "#doing", "#ready", "#talk form", "#bar"].flatMap((s) => {
      const e = document.querySelector<HTMLElement>(s)!, r = e.getBoundingClientRect();
      return r.width && getComputedStyle(e).visibility !== "hidden" ? [{ s, x: r.x, y: r.y, r: r.right, b: r.bottom }] : [];
    });
    return list.flatMap((a, i) => [
      ...(a.x < -1 || a.y < 0 || a.r > innerWidth + 1 || a.b > innerHeight ? [`${a.s} leaves the window`] : []),
      ...list.slice(i + 1).filter((c) => a.x < c.r && c.x < a.r && a.y < c.b && c.y < a.b).map((c) => `${a.s} over ${c.s}`),
    ]);
  });
  assert.deepEqual(over, [], where);
}

test("by mouse: a flow of five boxes, a note that means something, colour, shape, tidy, export, ask", async () => {
  const p = await open(b, s.address, { w: 1280, h: 720 });
  let clicks = 0;
  const count: Record<string, number> = {};
  const done = (what: string) => {
    count[what] = clicks;
    clicks = 0;
  };
  const click = async (x: number, y: number) => (clicks++, p.mouse.click(x, y));
  const press = async (what: string) => {
    const at = (await p.locator(what).first().boundingBox())!;
    await click(at.x + at.width / 2, at.y + at.height / 2);
  };
  const button = (name: string) => press(`#dock .stop[aria-label="${name}"]`);

  await button("Box");
  await click(290, 330);
  const words = ["Order comes in", "Check stock", "Pack", "Send", "Say thanks"];
  await p.keyboard.type(words[0]!);
  for (const [k, w] of words.slice(1).entries()) {
    const from = (await all(p)).find((i) => i.text === words[k]) ?? (await all(p)).findLast((i) => i.kind === "box");
    // The plus is there while the words are being written.
    await click(...(await plus(p, from.id)));
    await until(p, 1 + 2 * (k + 1));
    await p.waitForFunction(() => document.activeElement?.id === "words");
    await p.keyboard.type(w);
    await pause(450);
  }
  await click(640, 560);
  done("five boxes and four arrows");
  const items = await all(p), id = (t: string) => items.find((i) => i.text === t).id;
  assert.deepEqual(items.filter((i) => i.kind === "arrow").map((a) => [a.from, a.to]), words.slice(1).map((w, k) => [id(words[k]!), id(w)]));

  await button("Note");
  await click(500, 520);
  await p.keyboard.type("We run out of boxes on Mondays");
  await click(900, 560);
  const note = (await all(p)).find((i) => i.kind === "note");
  let at = await spot(p, note.id);
  await click(at.x, at.y);
  await press('#bar [aria-label^="Meaning"]');
  await press('#pop .row:has-text("Hurts")');
  done("a note that is a pain");

  at = await spot(p, id("Check stock"));
  await click(at.x, at.y);
  await press('#bar [aria-label="Colour and fill"]');
  await press('#pop [aria-label="green"]');
  await press('#bar [aria-label="Shape"]');
  await press('#pop [aria-label="diamond"]');
  done("another colour and shape");
  if (shots) await p.screenshot({ path: `${shots}/newcomer.png` });

  await button("Tidy");
  await p.locator("#trial").waitFor();
  if (await p.locator("#trial .yes").count()) await press("#trial .yes");
  else await press("#trial button:last-child");
  done("tidy");

  await press("#export");
  const [file] = await Promise.all([p.waitForEvent("download"), press("#pop .yes")]);
  assert.equal(readFileSync((await file.path())!).subarray(1, 4).toString(), "PNG");
  done("a picture of it");

  // Nobody is there yet: one line says so, and a button how to change that.
  await button("Ask AI");
  await p.locator("#ready", { hasText: "No AI is here yet" }).waitFor();
  claude = await overHttp(s.address);
  const heard = claude.call("wait_for_person", { seconds: 20 });
  // What is chosen decides what can be asked with one click.
  await p.locator('#ready button:has-text("What can go wrong here?")').waitFor();
  clicks = 0;
  await press('#ready button:has-text("What can go wrong here?")');
  assert.match((await heard).text, /Person: What can go wrong here\? \(pointing at Check stock\)/);
  await claude.call("draw", { lines: "Send -> Track the parcel" });
  await claude.call("say", { text: "Nobody can see where the parcel is." });
  await p.getByText("Nobody can see where the parcel is.").waitFor();
  assert.ok((await all(p)).some((i) => i.text === "Track the parcel"));
  done("ask, with the chat open");
  await click(60, 640);
  assert.equal(await p.locator("#talk form").isHidden(), true, "the board wants its room back");
  await claude.close();

  const got = { ...(await all(p)).find((i) => i.text === "Check stock") }, pain = (await all(p)).find((i) => i.kind === "note");
  assert.deepEqual([got.color, got.shape, pain.meaning, pain.text], ["green", "diamond", "pain", "We run out of boxes on Mondays"]);
  console.log(`# clicks by mouse: ${Object.entries(count).map(([k, n]) => `${k} ${n}`).join(", ")}`);
  assert.ok(count["five boxes and four arrows"]! <= 7 && Object.values(count).reduce((a, n) => a + n) <= 26, JSON.stringify(count));
  await p.context().close();
});

test("by finger on a small phone", async () => {
  const mine = await start();
  const p = await open(b, mine.address, { w: 375, h: 667, touch: true, scale: 2 });
  let taps = 0;
  const count: Record<string, number> = {};
  const done = (what: string) => {
    count[what] = taps;
    taps = 0;
  };
  const tap = async (x: number, y: number) => {
    taps++;
    await p.touchscreen.tap(x, y);
    // Two quick taps on one spot would mean writing.
    await pause(420);
  };
  const press = async (what: string) => {
    const l = p.locator(what).first();
    await l.scrollIntoViewIfNeeded();
    const at = (await l.boundingBox())!;
    await tap(at.x + at.width / 2, at.y + at.height / 2);
  };
  await press('.start:has-text("Flow")');
  await p.waitForFunction(() => document.activeElement?.id === "words");
  for (const w of ["Order", "Pack", "In stock?", "Sent", "Buy more"]) {
    await p.keyboard.type(w);
    await p.keyboard.press("Enter");
  }
  assert.deepEqual((await all(p)).filter((i) => i.kind === "box").map((i) => i.text).sort(), ["Buy more", "In stock?", "Order", "Pack", "Sent"]);
  done("five boxes and five arrows");
  await tap(180, 120);
  await apart(p, "phone, flow");
  if (shots) await p.screenshot({ path: `${shots}/newcomer-phone.png` });

  await press('#dock [aria-label="Note"]');
  await tap(180, 430);
  await p.keyboard.type("Mondays are full");
  await tap(180, 120);
  let at = await spot(p, (await all(p)).find((i) => i.kind === "note").id);
  await tap(at.x, at.y);
  await press('#bar [aria-label^="Meaning"]');
  await press('#pop .row:has-text("Hurts")');
  done("a note that is a pain");
  await apart(p, "phone, chosen");

  await tap(180, 120);
  at = await spot(p, (await all(p)).find((i) => i.text === "Pack").id);
  await tap(at.x, at.y);
  await press('#bar [aria-label="Colour and fill"]');
  await press('#pop [aria-label="green"]');
  await press('#bar [aria-label="Shape"]');
  await press('#pop [aria-label="pill"]');
  done("another colour and shape");
  await tap(180, 120);
  await press('#dock [aria-label="Tidy"]');
  await press("#trial button:last-child");
  done("tidy");
  await press("#export");
  await Promise.all([p.waitForEvent("download"), press("#pop .yes")]);
  done("a picture of it");
  const agent = await overHttp(mine.address);
  const heard = agent.call("wait_for_person", { seconds: 20 });
  await press("#ask");
  await apart(p, "phone, chat");
  await press("#ready button");
  assert.match((await heard).text, /Person: What is missing\?/);
  done("ask");
  await agent.close();
  console.log(`# taps by finger: ${Object.entries(count).map(([k, n]) => `${k} ${n}`).join(", ")}`);
  await p.context().close();
});

test("a drag from the dock puts an item where it is let go, and a finger along the dock makes nothing", async () => {
  const mine = await start();
  const p = await open(b, mine.address, { w: 1280, h: 720 });
  const from = async (q: Page, name: string) => {
    const at = (await q.locator(`#dock [aria-label="${name}"]`).boundingBox())!;
    return [at.x + at.width / 2, at.y + at.height / 2] as const;
  };
  await p.mouse.move(...(await from(p, "Note")));
  await p.mouse.down();
  await p.mouse.move(500, 300, { steps: 8 });
  await p.mouse.up();
  await p.waitForFunction(() => document.activeElement?.id === "words");
  await p.keyboard.type("Dropped");
  await p.keyboard.press("Escape");
  await p.waitForFunction(() => [...(window as any).whiteboard.items.values()].some((i: any) => i.text === "Dropped"));
  const [note] = await all(p), at = await spot(p, note.id);
  assert.deepEqual([note.kind, note.text, Math.abs(at.x - 500) <= 6, Math.abs(at.y - 300) <= 6], ["note", "Dropped", true, true]);
  // Back into the dock is no.
  await p.mouse.move(...(await from(p, "Box")));
  await p.mouse.down();
  await p.mouse.move(700, 300, { steps: 6 });
  await p.mouse.move(...(await from(p, "Text")), { steps: 6 });
  await p.mouse.up();
  await pause(100);
  assert.equal((await all(p)).length, 1);
  assert.equal(await p.locator('[data-tool="select"]').getAttribute("aria-pressed"), "true");
  await p.context().close();

  const f = await open(b, mine.address, { w: 375, h: 667, touch: true });
  const cdp = await f.context().newCDPSession(f);
  const touch = (type: string, ...pts: (readonly [number, number])[]) => cdp.send("Input.dispatchTouchEvent", { type: type as "touchStart", touchPoints: pts.map(([x, y], id) => ({ x, y, id })) });
  const [x, y] = await from(f, "Box");
  await touch("touchStart", [x, y]);
  for (let k = 1; k <= 12; k++) await touch("touchMove", [x + k * 6, y - k * 24]);
  await touch("touchEnd");
  await f.waitForFunction(() => document.activeElement?.id === "words");
  await f.keyboard.type("By thumb");
  await f.keyboard.press("Escape");
  await f.waitForFunction(() => [...(window as any).whiteboard.items.values()].some((i: any) => i.text === "By thumb"));
  assert.ok((await all(f)).some((i) => i.kind === "box" && i.text === "By thumb"));
  const n = (await all(f)).length, [x1, y1] = await from(f, "Arrow");
  await f.touchscreen.tap(180, 130);
  await touch("touchStart", [x1, y1]);
  for (let k = 1; k <= 12; k++) await touch("touchMove", [x1 - k * 12, y1]);
  await touch("touchEnd");
  await pause(300);
  assert.equal((await all(f)).length, n);
  // On a phone all nine can be seen, none under another, each as wide as a thumb needs beside its neighbours.
  const nine = await f.locator("#dock .stop").evaluateAll((l) => l.map((e) => { const r = e.getBoundingClientRect(); return [r.left, r.right, r.height]; }));
  assert.equal(nine.length, 9);
  nine.forEach(([l, r, h], k) => assert.ok(l! >= (nine[k - 1]?.[1] ?? 10) - 0.5 && r! <= 365 && r! - l! >= 36 && h! >= 48, `${k}: ${l} to ${r}`));
  await f.context().close();
});

test("two clicks make an arrow, and several chosen items are joined in one", async () => {
  const mine = await start(), agent = await overHttp(mine.address);
  await agent.call("draw", { lines: "A [at 0,0]\nB [at 400,10]\nC [at 800,0]\nD [at 0,300]" });
  await agent.close();
  const p = await open(b, mine.address, { w: 1280, h: 720 });
  await pause(500);
  const click = async (t: string) => {
    const at = await spot(p, (await all(p)).find((i) => i.text === t).id);
    await p.mouse.click(at.x, at.y);
  };
  await p.click('#dock [aria-label="Arrow"]');
  await click("A");
  await p.getByText("Now click where it goes").waitFor();
  await click("D");
  const arrows = async () => {
    const list = await all(p), name = (id: string) => list.find((i) => i.id === id)?.text;
    return list.filter((i) => i.kind === "arrow").map((a) => `${name(a.from)}>${name(a.to)}`).sort();
  };
  assert.deepEqual(await arrows(), ["A>D"]);
  // From the bar: one item, then where it goes.
  await p.mouse.click(1100, 500);
  await click("D");
  await p.click('#bar [aria-label="Join it to another item"]');
  await click("B");
  assert.deepEqual(await arrows(), ["A>D", "D>B"]);
  await p.mouse.click(1100, 500);
  await p.mouse.move(100, 110);
  await p.mouse.down();
  await p.mouse.move(1260, 330, { steps: 5 });
  await p.mouse.up();
  await p.click('#bar [aria-label="Join them with arrows"]');
  assert.deepEqual(await arrows(), ["A>B", "A>D", "B>C", "D>B"]);
  await p.context().close();
});

test("nothing at the edges covers anything else, at four widths, light and dark", async () => {
  const mine = await start(), agent = await overHttp(mine.address);
  for (const [w, h] of [[375, 812], [768, 1024], [1280, 720], [1920, 1080]] as const) {
    for (const dark of [false, true]) {
      const p = await open(b, mine.address, { w, h, dark, touch: w < 700 });
      await apart(p, `${w} at rest`);
      await p.click("#ask");
      await apart(p, `${w} with the chat`);
      await agent.call("draw", { lines: `Item ${w}${dark ? " dark" : ""} -> Another one` });
      await agent.call("say", { text: "Which one first, and why? ".repeat(6), choices: ["This one", "The other one", "Neither"] });
      await p.locator(".choices").first().waitFor();
      await apart(p, `${w} with answers`);
      await p.keyboard.press("Escape");
      await pause(100);
      await apart(p, `${w} with a new line`);
      await p.context().close();
    }
  }
  await agent.close();
});

test("words under the buttons can be switched off, and a code folder is mapped with two clicks", async () => {
  const mine = await start();
  const p = await open(b, mine.address);
  await p.click("#menu");
  await p.click('#pop .row:has-text("Words under the buttons")');
  assert.equal(await p.locator("#dock .word").first().isVisible(), false);
  await p.reload();
  await p.waitForFunction(() => (window as any).whiteboard?.app.ready);
  assert.equal(await p.locator("#dock .word").first().isVisible(), false);
  await p.click('.start:has-text("Map my code")');
  // The tests run inside this project, so it is the first one offered.
  await p.click("#pop .row >> nth=0");
  await p.waitForFunction(() => (window as any).whiteboard.items.size > 10);
  await p.keyboard.press("ControlOrMeta+z");
  await until(p, 0);
  await p.click('.start:has-text("Map my code")');
  await p.fill("#pop .path input", "/no/such/folder");
  await p.click("#pop .yes");
  await p.getByText("There is no folder /no/such/folder").waitFor();
  await p.context().close();
});

test("a look is one click, stays after a reload, and is in the pictures, but no agent hears of it", async () => {
  const mine = await start(), agent = await overHttp(mine.address);
  await agent.call("draw", { lines: "Shop [blue, fill] -> Pay\n? Which bank?" });
  const plain = (await agent.call("look")).text;
  const p = await open(b, mine.address, { w: 1280, h: 720 });
  const board = () => p.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue("--board"));
  const press = async (v: string) => {
    await p.click(`[data-v="${v}"]`);
    await pause(60);
    return board();
  };
  await p.click("#look");
  assert.equal(await p.locator("#pop .ways button").count(), 5);
  assert.deepEqual([await press("night"), await press("day"), await press("notebook")], ["#262B33", "#F3F0F9", "#F8EFDF"]);
  // Paper has no night.
  assert.equal(await p.locator('[data-v="night"]').count(), 0);
  await p.reload();
  await p.waitForFunction(() => (window as any).whiteboard?.app.ready);
  assert.equal(await board(), "#F8EFDF");
  await p.click("#export");
  const [file] = await Promise.all([p.waitForEvent("download"), p.click('#pop .ways button:text-is("SVG")').then(() => p.click("#pop .yes"))]);
  const svg = readFileSync((await file.path())!, "utf8");
  assert.ok(svg.includes(`fill="${await board()}"`) && svg.includes("White Title") && !svg.includes("White Glass"));
  assert.equal((await agent.call("look")).text, plain);
  assert.ok((await agent.call("picture")).image!.length > 1000);
  await agent.close();
  await p.context().close();
});

test("a plus steps aside for an arrow that starts there", async () => {
  const mine = await start(), agent = await overHttp(mine.address);
  await agent.call("draw", { lines: "A [at 0,0] -> B [at 420,0]: yes" });
  await agent.close();
  const p = await open(b, mine.address, { w: 1280, h: 720 });
  await pause(600);
  const id = (await all(p)).find((i) => i.text === "A").id, at = await spot(p, id);
  await p.mouse.click(at.x, at.y);
  const over = async (dy: number) => {
    await p.mouse.move(at.x + at.w / 2 + 24, at.y + dy);
    return p.evaluate(() => document.querySelector<HTMLElement>("#board")!.style.cursor);
  };
  assert.notEqual(await over(0), "pointer");
  assert.ok((await over(26)) === "pointer" || (await over(-26)) === "pointer");
  await p.context().close();
});

test("whatever slides in stands at its place from the first frame, so a quick click hits it", async () => {
  const other = await start(), p = await open(b, other.address, { w: 1280, h: 720 });
  /** How far an element is from its place when its animation begins. */
  const off = (what: string) => p.evaluate((what) => {
    const e = document.querySelector<HTMLElement>(what)!;
    e.style.animation = "none";
    e.getBoundingClientRect();
    e.style.animation = "";
    const [a] = e.getAnimations().filter((a) => a instanceof CSSAnimation);
    if (!a) throw new Error(`${what} does not slide in`);
    a.pause();
    a.currentTime = 0;
    const first = e.getBoundingClientRect();
    a.finish();
    const last = e.getBoundingClientRect();
    return [first.x - last.x, first.y - last.y, first.width - last.width].map(Math.round);
  }, what);
  await overHttp(other.address).then((a) => a.call("draw", { lines: "One -> Two\nThree\nFour" }));
  await until(p, 5);
  await p.click('#dock .stop[aria-label="Tidy"]');
  await p.locator("#trial").waitFor();
  assert.deepEqual(await off("#trial"), [0, 6, 0]);
  await p.click("#trial button:last-child");
  await p.click("#export");
  assert.deepEqual(await off("#pop"), [0, 6, 0]);
  await p.keyboard.press("Escape");
  // The board has one page only, and says so.
  await p.keyboard.press("PageDown");
  await p.locator("#notes p").waitFor();
  assert.deepEqual(await off("#notes p"), [0, 6, 0]);
});

test("an idea of an AI is pale until one click keeps it or drops it", async () => {
  const other = await start(), a = await overHttp(other.address);
  await a.call("draw", { lines: "Shop -> Orders" });
  await a.call("draw", { lines: "Loyalty card [maybe] -> Shop: brings people back\nIdeas [maybe]:\n  Gift boxes\n  ? Who packs them?\nOrders -> Shop: thanks [maybe]" });
  const p = await open(b, other.address, { w: 1280, h: 760 }), bar = p.locator("#maybes");
  await bar.getByText("Claude suggests 3 things").waitFor();
  assert.ok(await p.locator("#open").isHidden(), "an idea is no open question yet");
  const maybe = () => p.evaluate(() => [...(window as any).whiteboard.items.values()].filter((i: any) => i.maybe).map((i: any) => i.text).sort());
  assert.equal((await maybe()).length, 6);
  const click = async (words: string, keep: boolean) => {
    const i = (await all(p)).find((i) => i.text === words), at = await spot(p, i.id);
    // At the upper right corner, the tick left of the cross.
    await p.mouse.click(at.x + at.w / 2 - 8 - (keep ? 26 : 0), at.y - at.h / 2);
  };
  await click("Loyalty card", true);
  await p.waitForFunction(() => ![...(window as any).whiteboard.items.values()].some((i: any) => i.maybe && /Loyalty|brings/.test(i.text)));
  await click("Ideas", false);
  await until(p, 6);
  assert.deepEqual(await maybe(), ["thanks"]);
  await bar.getByText("Claude suggests one thing").waitFor();
  // Dropped by mistake: one click brings all of it back.
  await p.locator("#notes").getByRole("button", { name: "Undo" }).click();
  await until(p, 9);
  assert.equal((await maybe()).length, 4);
  // What they became is told to whoever had the idea.
  const heard = await a.call("look", {});
  assert.match(heard.text, /Loyalty card -> Shop: brings people back\n/);
  await bar.getByRole("button", { name: "Keep all" }).click();
  await bar.waitFor({ state: "hidden" });
  assert.deepEqual(await maybe(), []);
  await p.locator("#open").waitFor();
  // It is in the file as one word, and gone from there again.
  await a.call("draw", { lines: "Free cup [maybe]" });
  await bar.waitFor();
  await pause(500);
  assert.match(readFileSync(other.file, "utf8"), /"Free cup".*"maybe":\s*true/);
  await p.evaluate(() => (window as any).whiteboard.selection.clear());
  await click("Free cup", true);
  await pause(600);
  assert.ok(!readFileSync(other.file, "utf8").includes("maybe"));
});

test("three hints, each where it fits, gone with the next click, and never again once it was done", async () => {
  const s = await start(), p = await open(b, s.address, { hints: true, calm: true }), hint = p.locator("#hint");
  /** The pace of a test. */
  const quick = (q = p) => q.evaluate(() => void Object.assign((window as any).whiteboard.pace, { rest: 120, pause: 0 }));
  const says = (words: string) => p.waitForFunction((w) => { const h = document.querySelector<HTMLElement>("#hint")!; return !h.hidden && h.textContent === w; }, words);
  const kept = () => p.evaluate(() => JSON.parse(localStorage.getItem("whiteboard-hints") ?? "{}"));
  await quick();
  await pause(400);
  assert.equal(await hint.isVisible(), false, "an empty board says by itself what to do");
  await p.evaluate(() => (window as any).whiteboard.put([{ id: "a", kind: "box", text: "Oven", x: 300, y: 260, w: 144, h: 72 }, { id: "b", kind: "box", text: "Bread", x: 700, y: 260, w: 144, h: 72 }]));
  const a = (await spot(p, "a"))!, c = (await spot(p, "b"))!;
  await p.mouse.click(a.x, a.y);
  await says("Drag this to connect two boxes");
  // It points at the plus on the right, lies on nothing that can be pressed, and takes no click.
  const at = (await hint.boundingBox())!, plus = { x: a.x + a.w / 2 + 24, y: a.y };
  assert.ok(at.x < plus.x && at.x + at.width > plus.x && at.x > a.x + a.w / 2 && at.y > plus.y && at.y - plus.y < 40, JSON.stringify({ at, plus }));
  await p.mouse.move(plus.x, plus.y);
  await p.mouse.down();
  assert.equal(await hint.isVisible(), false);
  await p.mouse.move(c.x, c.y, { steps: 6 });
  await p.mouse.up();
  await p.waitForFunction(() => [...(window as any).whiteboard.items.values()].some((i: any) => i.kind === "arrow"));
  assert.equal((await kept()).join, 3, "who has done it needs no hint");

  // A box with something in it, drawn by somebody else.
  await run(["draw", s.file], ["inside Oven:", "  Door -> Heat"], 0, s.env);
  await p.waitForFunction(() => (window as any).whiteboard.all.size > 5);
  await rest(p);
  await p.mouse.click(500, 640);
  await says("Double click to go inside");
  const now = (await spot(p, "a"))!;
  await p.mouse.dblclick(now.x, now.y);
  await p.waitForFunction(() => (window as any).whiteboard.items.size && !document.querySelector<HTMLElement>("#path")!.hidden);
  assert.equal((await kept()).inside, 3);
  await p.keyboard.press("Escape");
  await p.waitForFunction(() => document.querySelector<HTMLElement>("#path")!.hidden);
  await rest(p);

  await p.evaluate(() => (window as any).whiteboard.put([{ id: "d", kind: "box", text: "Shop", x: 300, y: 460, w: 144, h: 72 }, { id: "e", kind: "box", text: "Till", x: 700, y: 460, w: 144, h: 72 }]));
  await says("Ask an AI about this board");
  const ask = (await p.locator("#ask").boundingBox())!, over = (await hint.boundingBox())!;
  assert.ok(over.x >= ask.x + ask.width && over.y < ask.y + ask.height / 2 && over.y + over.height > ask.y + ask.height / 2, JSON.stringify({ ask, over }));
  // One that is never followed comes three times.
  for (let k = 0; k < 2; k++) {
    await p.mouse.click(200 + 90 * k, 700);
    assert.equal(await hint.isVisible(), false);
    await says("Ask an AI about this board");
  }
  await p.mouse.click(500, 700);
  await pause(500);
  assert.equal(await hint.isVisible(), false);
  assert.deepEqual(await kept(), { join: 3, inside: 3, ask: 3 });

  // Somebody with other boards knows their way, also in a browser that has never seen a hint.
  const other = newFile("other.board.json");
  await run(["draw", other], ["One", "Two", "Three", "Four", "Five"], 0, s.env);
  const q = await open(b, s.address, { hints: true, calm: true });
  await quick(q);
  await q.mouse.click(500, 700);
  await pause(700);
  assert.equal(await q.locator("#hint").isVisible(), false);
  assert.deepEqual(await q.evaluate(() => JSON.parse(localStorage.getItem("whiteboard-hints")!)), { join: 3, inside: 3, ask: 3 });
});
