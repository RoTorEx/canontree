---
scope: cli
owns_code:
  - src/main.rs
  - src/home.rs
  - src/init.rs
  - scripts/install.sh
  - scripts/release.py
---

# Command-Line Interface & Self-Distribution

## Law: `cli.flag-hygiene`
- **Title:** Predictable CLI flags and clean stdout streams
- **Rules:**
  - `-V`, `--version`, and `canontree version` print `canontree <version>` on stdout; `--help` documents root and every subcommand; `-h` is never bound to help and exits non-zero.
  - `-v` / `--verbose` emits diagnostic lines exclusively to stderr so `--json` and MCP stdout streams remain machine-parseable.

## State: `cli.check`
- **Title:** Contract validation and JSON export command
- **Status:** `active`
- **Screens:** `cli`
- **Laws:** `cli.flag-hygiene`, `graph.ten-invariants`
- **User sees:** Human-readable validation summary or pretty-printed JSON graph (`--json`) with exit code `0` on pass and `1` on any invariant violation.
- **Rules:**
  - Combines `--self-test`, `--diff`, and `--json` cleanly in a single invocation.
- **Transitions:**
  - `system` -> `graph.validation` : parse and validate target workspace

## State: `cli.serve`
- **Title:** Local HTTP + SSE visual server startup
- **Status:** `active`
- **Screens:** `cli`
- **Laws:** `cli.flag-hygiene`, `ui.localhost-safety`
- **User sees:** Bound local URL (`http://127.0.0.1:5179`) printed on stdout and optional default browser launch (`--open`).
- **Rules:**
  - Binds `127.0.0.1` by default and watches `BUSINESS.md`, `business/`, and screen boards for live SSE reloads.
- **Transitions:**
  - `system` -> `ui.tree-map` : serve interactive dark Tree Map in browser

## State: `cli.init`
- **Title:** Zero-to-working contract starter generator
- **Status:** `active`
- **Screens:** `cli`
- **Laws:** `cli.flag-hygiene`, `app.single-source`
- **User sees:** Confirmation of created `BUSINESS.md`, `business/`, and `screens/` starter files ready for `canontree check` and `canontree`.
- **Rules:**
  - Refuses to overwrite an existing `BUSINESS.md` so owner contracts are never clobbered accidentally.
  - The starter is an invented to-do list: one `tasks` scope, one law of its own, four states, and three plain mock screens.
- **Transitions:**
  - `system` -> `cli.check` : generated starter passes `canontree check` immediately

## State: `cli.update`
- **Title:** Verified in-place binary self-updater
- **Status:** `active`
- **Screens:** `cli`
- **Laws:** `cli.flag-hygiene`, `core.home-precedence`
- **User sees:** Confirmation of the updated version and target binary path under `<home>/bin/canontree`.
- **Rules:**
  - Selects the latest stable GitHub Release by default (`--prerelease` opts into `-alpha`/`-beta`/`-rc`), verifies `SHA256SUMS`, and atomically renames the staged binary into `<home>/bin/canontree`.
- **Transitions:**
  - `system` -> `app.launch` : updated binary serves subsequent CLI invocations
