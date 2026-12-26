// After a release: puts its version and the SHA-256 of its files into install.sh and the plugin, which take nothing else.
//   gh release download v0.3.0 -p SHA256SUMS -O /tmp/SHA256SUMS && node tools/ready.mjs /tmp/SHA256SUMS
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const at = (path) => fileURLToPath(new URL(`../${path}`, import.meta.url));
const lines = readFileSync(process.argv[2] ?? "SHA256SUMS", "utf8").trim().split("\n").map((l) => l.match(/^([0-9a-f]{64}) [ *](white-(\d+\.\d+\.\d+)-(\w+-\w+)\.(?:gz|exe))$/));
const kinds = ["linux-arm64", "linux-x64", "mac-arm64", "mac-x64", "windows-x64"];
if (lines.some((l) => !l) || lines.map((l) => l[4]).sort().join() !== kinds.join() || new Set(lines.map((l) => l[3])).size !== 1) {
  console.error(`That is not the list of one release with ${kinds.join(", ")}.`);
  process.exit(1);
}
const version = lines[0][3];
const list = `ready() {\n  VERSION="${version}"\n  PROGRAMS="\n${lines.map((l) => `    ${l[1]}  ${l[2]}\n`).join("")}  "\n}`;
for (const file of ["install.sh", "plugin/start.sh"].filter((f) => existsSync(at(f)))) {
  const old = readFileSync(at(file), "utf8"), now = old.replace(/^ready\(\) \{\n[^}]*\n\}/m, list);
  if (!now.includes(list)) throw new Error(`${file} has no list`);
  writeFileSync(at(file), now);
  console.log(`${file}: White ${version}`);
}
// Claude Code fetches a plugin again when its version is another one.
const plugin = at("plugin/.claude-plugin/plugin.json");
if (existsSync(plugin)) {
  writeFileSync(plugin, readFileSync(plugin, "utf8").replace(/("version": ")[^"]*/, `$1${version}`));
  console.log(`plugin.json: ${version}`);
}
