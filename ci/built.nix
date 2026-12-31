# 「[Opus 5.6] The workflow that offers names to be put on a machine. .github/workflows/built.yml is emitted」
# 「[Opus 5.6] from this and is never edited by hand:」
#
#   「[Opus 5.6] nix eval --json --file ci/built.nix | jq . > .github/workflows/built.yml」
#
# "but Mycelia could own this"
#
# 「[Opus 5.6] A machine whose pbt says it serves quick-names-enter has it put by mycelia (Ground-Institute/mycelia」
# 「[Opus 5.6] stands.d). The tree is what goes in a vault's plugins/names, and commit. It is the same for every」
# 「[Opus 5.6] machine, and is offered for the Mac, where the vault is open. A pushed branch is offered; a pull」
# 「[Opus 5.6] request builds and tests, and offers nothing.」
let
  commit = "\${{ github.event.pull_request.head.sha || github.sha }}";
  release = "built-\${{ github.ref_name }}";
in
{
  name = "built";
  on = {
    push.branches = [ "main" "*-stack" ];
    pull_request = { };
  };
  concurrency = {
    group = "built-\${{ github.event.pull_request.number || github.ref_name }}";
    cancel-in-progress = false;
  };
  permissions.contents = "write";

  jobs.tree = {
    name = "names, as a tree a machine is put";
    runs-on = "ubuntu-latest";
    env = {
      COMMIT = commit;
      RELEASE = release;
      GH_TOKEN = "\${{ github.token }}";
    };
    steps = [
      { uses = "actions/checkout@v6"; }
      {
        name = "Built and tested";
        run = "rustup target add wasm32-unknown-unknown && make names-test";
      }
      {
        name = "The tree, opened: it is what the vault takes";
        run = ''
          mkdir -p tree opened
          install -m 644 obsidian/names/main.js obsidian/names/manifest.json obsidian/names/names.wasm tree/
          printf '%s\n' "$COMMIT" > tree/commit
          tar -czf "quick-names-enter-aarch64-macos-$COMMIT.tar.gz" -C tree .
          tar -xzf "quick-names-enter-aarch64-macos-$COMMIT.tar.gz" -C opened
          test "$(cat opened/commit)" = "$COMMIT"
          for f in main.js manifest.json names.wasm; do cmp "opened/$f" "obsidian/names/$f"; done
        '';
      }
      {
        name = "On the release a machine asks, and head names it";
        "if" = "github.event_name == 'push'";
        # 「[Opus 5.6] named, so that bash runs with pipefail: a list of trees that could not be read stops the run.」
        shell = "bash";
        run = ''
          if ! gh release view "$RELEASE" > /dev/null 2>&1; then
            gh release create "$RELEASE" --prerelease --target "$COMMIT" --title "$RELEASE" \
              --notes "names as a tree for each commit, and head naming the newest: what mycelia puts on a machine that serves quick-names-enter."
          fi
          gh release upload "$RELEASE" "quick-names-enter-aarch64-macos-$COMMIT.tar.gz" --clobber
          printf '%s\n' "$COMMIT" > head
          gh release upload "$RELEASE" head --clobber
          gh release view "$RELEASE" --json assets --jq '.assets | map(select(.name != "head")) | sort_by(.createdAt) | reverse | .[10:] | .[].name' |
            while read -r old; do gh release delete-asset "$RELEASE" "$old" --yes; done
        '';
      }
    ];
  };
}
