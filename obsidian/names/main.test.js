// 「[Opus 5.5] node --test main.test.js, beside the names.wasm `make names` builds.」
const test = require("node:test");
const assert = require("node:assert/strict");
const Module = require("node:module");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");

// 「[Opus 5.5] The few parts of Obsidian a pane touches: its leaf, the workspace's events, and」
// 「[Opus 5.5] elements that remember whether they were given the cursor.」
function element() {
  return {
    style: {},
    focused: false,
    empty() {},
    setText() {},
    addClass() {},
    addEventListener() {},
    scrollIntoView() {},
    focus() {
      this.focused = true;
    },
    select() {},
    createEl(_tag, options) {
      return Object.assign(element(), options, { value: "" });
    },
    createDiv() {
      return element();
    },
  };
}

class ItemView {
  constructor(leaf) {
    this.leaf = leaf;
    this.app = leaf.app;
    this.contentEl = element();
  }
  registerEvent() {}
}

const load = Module._load;
Module._load = (request, ...rest) => (request === "obsidian" ? { Plugin: class {}, ItemView, PluginSettingTab: class {}, Setting: class {} } : load(request, ...rest));
const { pure, NamesView } = require("./main.js");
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
  assert.equal(answer.error.title, "the pane did not understand what happened");
  assert.equal(answer.error.raw, '{"pressed":"Enter"}');
  // 「[Claude] The Error is in the shape of error.proto: where it broke, and of whom, is its chain's.」
  assert.equal(answer.error.chain[0].source, "names");
  // 「[Claude] What the pane draws is what the module says of it, not read here.」
  assert.match(answer.shown, /^the pane did not understand what happened: ./);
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

// "i press on the search icon"
// "and i want to type"
// "i wont let me,"
// "i need to press the inputfield"
test("Tim clicks the Names tab at the top of the sidebar, and what he types lands in Name", async () => {
  const heard = {};
  const workspace = { on: (name, then) => (heard[name] = then) };
  const leaf = { app: { workspace } };
  const plugin = { say() {}, settings: { agents: "" }, held: () => [], bytes: readFileSync(join(__dirname, "names.wasm")) };
  const pane = new NamesView(leaf, plugin);
  await pane.onOpen();
  heard["active-leaf-change"]({ app: leaf.app });
  assert.equal(pane.input.focused, false, "another pane made active leaves Name alone");
  heard["active-leaf-change"](leaf);
  assert.equal(pane.input.focused, true, "the Names pane made active puts the cursor in Name");
});
