// 「[Opus 5.5] node --test main.test.js, beside the names.wasm `make names` builds.」
const test = require("node:test");
const assert = require("node:assert/strict");
const Module = require("node:module");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");

const load = Module._load;
Module._load = (request, ...rest) => (request === "obsidian" ? { Plugin: class {}, ItemView: class {} } : load(request, ...rest));
const { pure } = require("./main.js");
Module._load = load;

const step = pure.bridge(readFileSync(join(__dirname, "names.wasm")));

test("Perf finds Perf's governance, and Enter opens it", () => {
  step({
    files: [
      { path: "QNTX/AgentInstructions/Perf Agent.md", mtime: 1 },
      { path: "Perf notes.md", mtime: 2 },
    ],
  });
  const shown = step({ typed: "Perf" });
  assert.deepEqual(shown.rows[0], { name: "Perf Agent", folder: "QNTX/AgentInstructions", active: true, agent: "Perf" });
  const opened = step({ key: { key: "Enter", meta: false } });
  assert.deepEqual(opened.open, { path: "QNTX/AgentInstructions/Perf Agent.md", new_tab: false });
});

test("what the pane cannot read comes back as a sacred Error of names", () => {
  const answer = step({ pressed: "Enter" });
  assert.equal(answer.error.source, "names");
  assert.equal(answer.error.title, "the pane did not understand what happened");
  assert.equal(answer.error.raw, '{"pressed":"Enter"}');
});
