// 「[Opus 5.5] node --test main.test.js, beside the names.wasm `make names` builds.」
const test = require("node:test");
const assert = require("node:assert/strict");
const Module = require("node:module");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");

const load = Module._load;
Module._load = (request, ...rest) => (request === "obsidian" ? { Plugin: class {}, ItemView: class {}, PluginSettingTab: class {}, Setting: class {} } : load(request, ...rest));
const { pure } = require("./main.js");
Module._load = load;

const step = pure.bridge(readFileSync(join(__dirname, "names.wasm")));

test("Tim names the agents folder, types Ada, and Enter opens Ada's note", () => {
  step({ agents: "Crew" });
  step({
    files: [
      { path: "Ship/Crew/Ada Agent.md", mtime: 1 },
      { path: "Ada notes.md", mtime: 2 },
    ],
  });
  const shown = step({ typed: "Ada" });
  assert.deepEqual(shown.rows[0], { name: "Ada Agent", folder: "Ship/Crew", active: true, agent: "Ada" });
  const opened = step({ key: { key: "Enter", meta: false } });
  assert.deepEqual(opened.open, { path: "Ship/Crew/Ada Agent.md", new_tab: false });
});

test("Spike sends what the pane cannot read, and it comes back as a sacred Error of names", () => {
  const answer = step({ pressed: "Enter" });
  assert.equal(answer.error.source, "names");
  assert.equal(answer.error.title, "the pane did not understand what happened");
  assert.equal(answer.error.raw, '{"pressed":"Enter"}');
});

// "Names leaves share one result list, so one leaf can open another leaf's result."
test("Jenny opens two Names panes, types Ada in one and Bo in the other, and each Enter opens its own", () => {
  const bytes = readFileSync(join(__dirname, "names.wasm"));
  const files = [
    { path: "Ship/Crew/Ada Agent.md", mtime: 1 },
    { path: "Ship/Crew/Bo Agent.md", mtime: 2 },
  ];
  const left = pure.bridge(bytes);
  const right = pure.bridge(bytes);
  for (const pane of [left, right]) {
    pane({ agents: "Crew" });
    pane({ files });
  }
  left({ typed: "Ada" });
  right({ typed: "Bo" });
  assert.equal(left({ key: { key: "Enter", meta: false } }).open.path, "Ship/Crew/Ada Agent.md");
  assert.equal(right({ key: { key: "Enter", meta: false } }).open.path, "Ship/Crew/Bo Agent.md");
});
