# CanonTree — Product Contract Router

CanonTree (`canontree`) compiles human-readable, domain-scoped Markdown business
contracts (`BUSINESS.md` + `business/<scope>/*.md`) into a CI-verified state
graph, a compact JSON-RPC 2.0 `stdio` MCP server for AI coding agents, and a
live dark interactive **Tree Map + Step Flow** visual control window.

## Scope index

| Scope | Contract | Owns |
| --- | --- | --- |
| `core` | [business/core/invariants.md](business/core/invariants.md) | `src/lib.rs`, `src/model.rs`, `src/config.rs` |
| `graph` | [business/graph/engine.md](business/graph/engine.md) | `src/parser.rs`, `src/validate.rs`, `src/git_diff.rs`, `src/selftest.rs` |
| `cli` | [business/cli/commands.md](business/cli/commands.md) | `src/main.rs`, `src/home.rs`, `src/init.rs`, `scripts/install.sh`, `scripts/release.py` |
| `ui` | [business/ui/viewer.md](business/ui/viewer.md) | `src/server.rs`, `src/ui.html` |
| `mcp` | [business/mcp/server.md](business/mcp/server.md) | `src/mcp.rs` |

## Law: `app.single-source`
- **Title:** Scoped Markdown contracts are the single product truth
- **Rules:**
  - Even if CanonTree has never been installed, the Markdown documents must form a connected, readable tree. A person or coding agent starting at `BUSINESS.md` must be able to follow each rule dependency and state transition using only the source files.
  - Keep each transition's trigger, destination and any conditions or effects in the text. Support all path forms that identify a document in the repository, including plain paths and Markdown links. Prefer paths from the repository root, such as `business/home/undo.md`.
  - CanonTree visualizes the relationships already present in Markdown. Reading and navigating the contracts must require no generated documentation, graph metadata or running service.
  - Every product state, user-visible rule, screen binding, and allowed state transition lives in `BUSINESS.md` or `business/<scope>/*.md`.
  - Every scoped contract declares `owns_code` front matter naming the files or directories it governs so coding agents load only the touched domain slice instead of scanning the entire specification.

## State: `app.launch`
- **Title:** CLI invocation entry point
- **Status:** `active`
- **Screens:** `cli`
- **Laws:** `app.single-source`, `core.zero-unsafe`, `cli.flag-hygiene`
- **User sees:** Either the interactive local map server starting on 127.0.0.1 (default command), or immediate dispatch to check, init, mcp, update, or version.
- **Rules:**
  - Running `canontree` with no subcommand starts `canontree serve` on `127.0.0.1:5179` (or `PORT`).
  - Passing `-V`, `--version`, or `version` prints `canontree <semver>` to stdout and exits `0`.
  - Passing `-v` or `--verbose` writes diagnostic context (active home and root) to stderr without changing stdout output.
- **Transitions:**
  - `system` `[default command]` -> `cli.serve` : start the local HTTP + SSE viewer
  - `system` `[subcommand is check]` -> `cli.check` : validate contracts and print text or JSON report
  - `system` `[subcommand is init]` -> `cli.init` : scaffold a starter BUSINESS.md + business/ tree
  - `system` `[subcommand is update]` -> `cli.update` : self-update binary from verified GitHub Release archive
  - `system` `[subcommand is mcp]` -> `mcp.stdio` : start JSON-RPC 2.0 stdio MCP server for AI coding agents
