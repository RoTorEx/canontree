# AGENTS.md

Keep this file a short context router. Product truth and invariants live in
[BUSINESS.md](BUSINESS.md) and scoped contracts under `business/<scope>/*.md`.

## Contract-first rules

- **Scoped domain context.** Before editing any Rust module, embedded UI, or
  installer script, read [BUSINESS.md](BUSINESS.md) plus only the
  `business/<scope>/*.md` contract whose `owns_code` front matter covers the
  target file and the `Law` blocks its states reference.
- **Change chain.** Every behavioral change flows top-down in the same commit:
  `business/<scope>/*.md` (`Law`, `State`, `Transitions`) → Rust / HTML
  implementation → `tests/cli_and_contracts.rs` + `src/selftest.rs`.
- **Verification.** Always run `make check` (`cargo fmt --check`, `clippy -D warnings`,
  `cargo test`, `canontree check`, `canontree check --self-test`, and
  `canontree check --root examples/vet-clinic`) before committing.
- **CLI & MCP discipline.**
  - Preserve `-V` / `--version` / `version`, `-v` / `--verbose` (stderr only;
    stdout unchanged), and `--help` everywhere while rejecting `-h`.
  - Keep the serialized `canontree mcp` `tools/list` schema under `4,000` bytes
    and emit zero stdout bytes on JSON-RPC notifications.
  - Keep `#![forbid(unsafe_code)]` (`[lints.rust] unsafe_code = "forbid"`).
