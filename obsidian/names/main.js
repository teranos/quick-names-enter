// "downgrade the role of js to be a small shim in order to comply with their API, but nothing more"
// "and do the Names component in WASM?"
// 「[Opus 5.5] Obsidian's API on one side, names.wasm (crates/names-wasm) on the other.」
// 「[Opus 5.5] What happened goes in, the pane as it is comes out and is drawn; nothing is」
// 「[Opus 5.5] decided here. What it does is written to log.txt beside it.」
const { Plugin, ItemView, PluginSettingTab, Setting } = require("obsidian");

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

  // 「[Opus 5.5] Each pane holds a names.wasm of its own, so what one pane typed is never」
  // 「[Opus 5.5] what another pane's Enter or click opens.」
  begin() {
    if (this.step || !this.plugin.bytes) return;
    this.step = bridge(this.plugin.bytes);
    this.step({ agents: this.plugin.settings.agents || null });
    this.step({ files: this.plugin.held() });
  }

  async onOpen() {
    this.plugin.say("pane opened");
    this.begin();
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
    // "i press on the search icon"
    // "and i want to type"
    // "i wont let me,"
    // "i need to press the inputfield"
    // 「[Opus 5.5] The pane's own tab at the top of the sidebar makes it the active leaf without」
    // 「[Opus 5.5] reveal(), so the cursor is put in Name whenever this pane becomes active.」
    this.registerEvent(
      this.app.workspace.on("active-leaf-change", (leaf) => {
        if (leaf === this.leaf && this.input) this.input.focus();
      }),
    );
    if (this.step) this.send({ typed: this.input.value });
    else this.draw({ typed: "", rows: [], failed: this.plugin.unloaded || "names.wasm is not loaded yet" });
  }

  send(event) {
    if (!this.step || !this.list) return;
    this.draw(this.step(event));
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
      // "there is too much margin above and under the row result each time,"
      // 「[Opus 5.5] Obsidian's tree-item-self starts with a zero-width ::before; in a row turned to a」
      // 「[Opus 5.5] column it stood as an empty line above the name. The row stays Obsidian's, and」
      // 「[Opus 5.5] the name and its folder stack inside it.」
      const item = this.list.createDiv({ cls: "tree-item-self is-clickable" });
      if (row.active) {
        item.addClass("is-active");
        active = item;
      }
      const inner = item.createDiv({ cls: "tree-item-inner" });
      inner.createDiv({ text: row.agent ? row.agent + " · " + row.name : row.name });
      if (row.folder) {
        const where = inner.createDiv({ text: row.folder });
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

// 「[Opus 5.5] The one setting: the folder whose notes name agents. Empty is none.」
class NamesSettings extends PluginSettingTab {
  constructor(app, plugin) {
    super(app, plugin);
    this.plugin = plugin;
  }

  display() {
    this.containerEl.empty();
    new Setting(this.containerEl)
      .setName("Agents folder")
      .setDesc("A note in a folder of this name names an agent, and comes first. Empty: no agents.")
      .addText((text) =>
        text.setValue(this.plugin.settings.agents).onChange(async (agents) => {
          this.plugin.settings.agents = agents;
          await this.plugin.saveData(this.plugin.settings);
          this.plugin.agents();
        }),
      );
  }
}

class Names extends Plugin {
  panes() {
    return this.app.workspace
      .getLeavesOfType(VIEW)
      .map((leaf) => leaf.view)
      .filter((view) => view instanceof NamesView);
  }

  agents() {
    for (const pane of this.panes()) pane.send({ agents: this.settings.agents || null });
  }

  here() {
    return (this.manifest && this.manifest.dir ? this.manifest.dir : this.app.vault.configDir + "/plugins/names") + "/";
  }

  say(line) {
    this.said = (this.said || Promise.resolve())
      .then(() => this.app.vault.adapter.append(this.here() + "log.txt", new Date().toISOString() + " " + line + "\n"))
      .catch(() => {});
  }

  held() {
    return this.app.vault.getFiles().map((f) => ({ path: f.path, mtime: f.stat.mtime }));
  }

  files() {
    const files = this.held();
    this.say("files " + files.length + " to " + this.panes().length + " panes");
    for (const pane of this.panes()) pane.send({ files });
  }

  async onload() {
    this.say("loaded");
    this.settings = Object.assign({ agents: "" }, await this.loadData());
    this.addSettingTab(new NamesSettings(this.app, this));
    this.registerView(VIEW, (leaf) => new NamesView(leaf, this));
    this.addRibbonIcon("search", "Names", () => this.reveal());
    this.addCommand({ id: "open", name: "Find a name", callback: () => this.reveal() });
    try {
      const bytes = await this.app.vault.adapter.readBinary(this.here() + "names.wasm");
      bridge(bytes);
      this.bytes = bytes;
      this.say("names.wasm instantiated");
      for (const pane of this.panes()) {
        pane.begin();
        if (pane.input) pane.send({ typed: pane.input.value });
      }
    } catch (e) {
      this.unloaded = "names.wasm did not load: " + e;
      this.say(this.unloaded);
      for (const pane of this.panes()) {
        if (pane.list) pane.draw({ typed: pane.input.value, rows: [], failed: this.unloaded });
      }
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
module.exports.NamesView = NamesView;
