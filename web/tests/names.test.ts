// Whose board the lines of a terminal or an agent land on, and what is said when a name fits nothing.
import assert from "node:assert/strict";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, test } from "node:test";
import { overStdio, ownFolders, run, stopAll } from "./kit.ts";

after(stopAll);

/** Two folders with a project each. Only the first one has a page "Ideas". */
async function two() {
  const env = ownFolders(), at = realpathSync(mkdtempSync(join(tmpdir(), "white-two-"))), one = join(at, "one"), second = join(at, "two");
  for (const f of [one, second]) mkdirSync(join(f, ".white"), { recursive: true });
  const white = (words: string[], lines: string[] = [], cwd = second) => run(words, lines, 0, env, cwd);
  const files = (f: string) => readdirSync(join(f, ".white")).filter((n) => n.endsWith(".json")).sort();
  const words = (f: string, page: string) => (existsSync(join(f, ".white", page)) ? JSON.parse(readFileSync(join(f, ".white", page), "utf8")).items.map((i: any) => i.text).filter(Boolean).sort() : null);
  assert.equal((await white(["draw", one, "--new", "--page", "Ideas"], ["A -> B"], one)).code, 0);
  assert.equal((await white(["draw", second], ["Q -> R"])).code, 0);
  return { env, at, one, second, white, files, words };
}

test("a new page and a named project never lead to somebody else's page", async () => {
  const t = await two();
  // From the folder of the second one.
  assert.match((await t.white(["draw", "--new", "--page", "Ideas"], ["C -> D"])).out, /\[page Ideas, project two\]/);
  assert.deepEqual([t.words(t.one, "Ideas.board.json"), t.words(t.second, "Ideas.board.json")], [["A", "B"], ["C", "D"]]);
  // A project named by its name or its folder, from anywhere. Nothing is found elsewhere, and nothing is made that nobody asked for.
  assert.equal((await t.white(["draw", t.one, "--new", "--page", "Plans"], ["P"], t.one)).code, 0);
  for (const project of ["two", t.second]) for (const words of [["draw", "--project", project, "--page", "Plans"], ["look", "--project", project, "--page", "Plans"]]) {
    const r = await t.white(words, ["X"], t.at);
    assert.ok(r.code !== 0, r.out);
  }
  assert.match((await t.white(["look", "--project", "two", "--page", "Plans"], [], t.at)).out, /There is no page "Plans" in project two\. .*Project one has a page with this name\./s);
  assert.match((await t.white(["draw", "--project", "two", "--new", "--page", "Plans"], ["E -> F"], t.at)).out, /\[page Plans, project two\]/);
  assert.deepEqual([t.words(t.one, "Plans.board.json"), t.words(t.second, "Plans.board.json")], [["P"], ["E", "F"]]);
  // Without either, a name that only one project has still leads there, as before.
  assert.match((await t.white(["look", "--page", "Ideas"], [], t.one)).out, /project one/);
});

test("an agent makes its new page where it works, too", async () => {
  const t = await two(), a = await overStdio(null, "claude-code", t.env, [], t.second);
  assert.match((await a.call("draw", { page: "Ideas", new: true, lines: "C -> D" })).text, /\[page Ideas, project two\]/);
  assert.match((await a.call("say", { page: "Ideas", new: true, text: "Hello" })).text, /project two/);
  assert.deepEqual([t.words(t.one, "Ideas.board.json"), t.words(t.second, "Ideas.board.json")], [["A", "B"], ["C", "D"]]);
  // Started for one project, it stays there.
  const b = await overStdio(null, "claude-code", t.env, ["--project", "two"], t.at);
  await t.white(["draw", t.one, "--new", "--page", "Plans"], ["P"], t.one);
  assert.match((await b.call("draw", { page: "Plans", lines: "X" })).text, /There is no page "Plans" in project two/);
  assert.deepEqual(t.words(t.one, "Plans.board.json"), ["P"]);
});

test("the terminal says why it was refused, and what helps there", async () => {
  const t = await two();
  for (const words of [["draw", "--page", "Nowhere"], ["look", "--page", "Nowhere"]]) {
    const from = performance.now(), r = await t.white(words, ["X -> Y"]);
    assert.equal(r.code, 1);
    assert.equal(r.out, 'There is no page "Nowhere". Pages here: "two". To make it here, add --new.\n');
    assert.ok(performance.now() - from < 2000);
  }
  assert.match((await t.white(["draw", "--project", "three"], ["X"])).out, /^There is no project "three"\. There are: /);
  const agent = await overStdio(null, "claude-code", t.env, [], t.second);
  assert.match((await agent.call("draw", { page: "Nowhere", lines: "X" })).text, /To make it here, add new: true\./);
});

test("a title in the lines gives the page a new name, and the answer says so", async () => {
  const t = await two();
  const r = await t.white(["draw", "--new", "--page", "Plan"], ["# Plan, first part", "A -> B"]);
  assert.equal(r.out, 'Done: 2 new items, 1 new arrow. [page "Plan, first part", project two]\n`# Plan, first part` gave the page this name. It is not called "Plan" any more.\n');
  const old = await t.white(["draw", "--page", "Plan"], ["C"]);
  // Names stand in quotes, so that one with a comma is one name.
  assert.equal(old.out, 'There is no page "Plan". Pages here: "Plan, first part", "two". To make it here, add --new.\n');
  assert.equal((await t.white(["draw", "--page", "Plan, first part"], ["C"])).code, 0);
  // The same title again, or a page nobody named, is no news.
  assert.equal((await t.white(["draw", "--page", "plan, first part"], ["# Plan, first part", "D"])).out, 'Done: 1 new item. [page "Plan, first part", project two]\n');
  assert.doesNotMatch((await t.white(["draw", t.one], ["# Another name", "E"])).out, /this name/);
  const a = await overStdio(null, "claude-code", t.env, [], t.second);
  assert.match((await a.call("draw", { page: "Map", new: true, lines: "# Map of all\nX" })).text, /It is not called "Map" any more\.[^]*\[page Map of all, project two\]/);
});
