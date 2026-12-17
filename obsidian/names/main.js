// "downgrade the role of js to be a small shim in order to comply with their API, but nothing more"
// "and do the Names component in WASM?"
// 「[Opus 5.5] Obsidian's API on one side, names.wasm (crates/names-wasm) on the other.」
// 「[Opus 5.5] What happened goes in, the pane as it is comes out and is drawn; nothing is」
// 「[Opus 5.5] decided here. What it does is written to log.txt beside it.」
const { Plugin, ItemView } = require("obsidian");

const VIEW = "names";

// 「[Opus 5.5] names_step over the module's memory: the string in at (ptr, len), the」
// 「[Opus 5.5] answer back packed as (ptr << 32) | len, both freed after.」
function bridge(bytes) {
  const { exports } = new WebAssembly.Instance(new WebAssembly.Module(bytes), {});
  return (event) => {
    const sent = new TextEncoder().encode(JSON.stringify(event));
    const at = exports.wasm_alloc(sent.length);
    new Uint8Array(exports.memory.buffer, at, sent.length).set(sent);
    const packed = exports.names_step(at, sent.length);
    exports.wasm_free(at, sent.length);
    const ptr = Number(packed >> 32n);
    const len = Number(packed & 0xffffffffn);
    const text = new TextDecoder().decode(new Uint8Array(exports.memory.buffer, ptr, len));
    exports.wasm_free(ptr, len);
    return JSON.parse(text);
  };
}

class NamesView extends ItemView {
  constructor(leaf, plugin) {
    super(leaf);
    this.plugin = plugin;
  }
  getViewType() {
    return VIEW;
  }
  getDisplayText() {
    return "Names";
  }
  getIcon() {
    return "search";
  }

  async onOpen() {
    this.plugin.say("pane opened");
    const el = this.contentEl;
    el.empty();
    this.input = el.createEl("input", { type: "search", placeholder: "Name" });
    this.input.style.width = "100%";
    this.input.style.marginBottom = "8px";
    this.list = el.createDiv();
    this.input.addEventListener("input", () => this.send({ typed: this.input.value }));
    this.input.addEventListener("keydown", (e) => {
      if (["Enter", "ArrowDown", "ArrowUp", "Escape"].includes(e.key)) {
        e.preventDefault();
        this.send({ key: { key: e.key, meta: e.metaKey || e.ctrlKey } });
      }
    });
    if (this.plugin.step) this.send({ typed: this.input.value });
    else this.draw({ typed: "", rows: [], failed: this.plugin.unloaded || "names.wasm is not loaded yet" });
  }

  send(event) {
    if (!this.plugin.step) return;
    this.draw(this.plugin.step(event));
  }

  draw(answer) {
    if (this.input.value !== answer.typed) this.input.value = answer.typed;
    this.list.empty();
    if (answer.error || answer.failed) {
      this.plugin.say("error " + JSON.stringify(answer.error || answer.failed));
      const said = this.list.createDiv();
      said.style.color = "var(--text-error)";
      said.setText(answer.error ? answer.error.title + ": " + answer.error.why : answer.failed);
    }
    let active;
    answer.rows.forEach((row, i) => {
      const item = this.list.createDiv({ cls: "tree-item-self is-clickable" });
      item.style.flexDirection = "column";
      item.style.alignItems = "flex-start";
      if (row.active) {
        item.addClass("is-active");
        active = item;
      }
      item.createDiv({ text: row.agent ? row.agent + " · " + row.name : row.name });
      if (row.folder) {
        const where = item.createDiv({ text: row.folder });
        where.style.fontSize = "var(--font-ui-smaller)";
        where.style.color = "var(--text-muted)";
      }
      item.addEventListener("click", (e) => this.send({ clicked: { row: i, meta: e.metaKey || e.ctrlKey } }));
    });
    if (active) active.scrollIntoView({ block: "nearest" });
    if (answer.open) {
      const file = this.app.vault.getAbstractFileByPath(answer.open.path);
      if (file) this.app.workspace.getLeaf(answer.open.new_tab ? "tab" : false).openFile(file);
      else this.plugin.say("not in the vault: " + answer.open.path);
    }
  }
}

class Names extends Plugin {
  here() {
    return (this.manifest && this.manifest.dir ? this.manifest.dir : this.app.vault.configDir + "/plugins/names") + "/";
  }

  say(line) {
    this.said = (this.said || Promise.resolve())
      .then(() => this.app.vault.adapter.append(this.here() + "log.txt", new Date().toISOString() + " " + line + "\n"))
      .catch(() => {});
  }

  files() {
    if (!this.step) return;
    const files = this.app.vault.getFiles().map((f) => ({ path: f.path, mtime: f.stat.mtime }));
    const answer = this.step({ files });
    this.say("files " + files.length);
    for (const leaf of this.app.workspace.getLeavesOfType(VIEW)) {
      if (leaf.view instanceof NamesView && leaf.view.list) leaf.view.draw(answer);
    }
  }

  async onload() {
    this.say("loaded");
    this.registerView(VIEW, (leaf) => new NamesView(leaf, this));
    this.addRibbonIcon("search", "Names", () => this.reveal());
    this.addCommand({ id: "open", name: "Find a name", callback: () => this.reveal() });
    try {
      this.step = bridge(await this.app.vault.adapter.readBinary(this.here() + "names.wasm"));
      this.say("names.wasm instantiated");
    } catch (e) {
      this.unloaded = "names.wasm did not load: " + e;
      this.say(this.unloaded);
    }
    this.app.workspace.onLayoutReady(() => {
      this.files();
      if (this.app.workspace.getLeavesOfType(VIEW).length === 0) {
        this.app.workspace.getLeftLeaf(false).setViewState({ type: VIEW });
      }
    });
    let waiting;
    const again = () => {
      clearTimeout(waiting);
      waiting = setTimeout(() => this.files(), 300);
    };
    for (const kind of ["create", "delete", "rename", "modify"]) this.registerEvent(this.app.vault.on(kind, again));
  }

  async reveal() {
    let leaf = this.app.workspace.getLeavesOfType(VIEW)[0];
    if (!leaf) {
      leaf = this.app.workspace.getLeftLeaf(false);
      await leaf.setViewState({ type: VIEW, active: true });
    }
    await this.app.workspace.revealLeaf(leaf);
    if (leaf.loadIfDeferred) await leaf.loadIfDeferred();
    this.say("revealed: " + (leaf.view && leaf.view.getViewType()));
    if (leaf.view instanceof NamesView && leaf.view.input) {
      leaf.view.input.focus();
      leaf.view.input.select();
    }
  }
}

module.exports = Names;
module.exports.pure = { bridge };
