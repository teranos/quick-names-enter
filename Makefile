.PHONY: names names-test names-install

NAMES_WASM := crates/names-wasm/target/wasm32-unknown-unknown/release/names_wasm.wasm

names: ## Build the Names pane's wasm module, beside its shim in obsidian/names
	@cargo build --release --target wasm32-unknown-unknown --manifest-path crates/names-wasm/Cargo.toml --target-dir crates/names-wasm/target
	@cp $(NAMES_WASM) obsidian/names/names.wasm
	@ls -lh obsidian/names/names.wasm

names-test: names ## Run the Names pane's tests: the crate's, then the shim's over the module
	@cargo test --manifest-path crates/names-wasm/Cargo.toml
	@node --test obsidian/names/main.test.js

names-install: names-test ## Put the Names pane into VAULT
	@test -n "$(VAULT)" || { echo "VAULT is the vault's folder: make names-install VAULT=<path>"; exit 1; }
	@mkdir -p "$(VAULT)/.obsidian/plugins/names"
	@cp obsidian/names/main.js obsidian/names/manifest.json obsidian/names/names.wasm "$(VAULT)/.obsidian/plugins/names/"
	@echo "names is in $(VAULT)"
