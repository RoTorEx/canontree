---
name: canontree
description: Validate, query, and visualize scoped Markdown business contracts (BUSINESS.md + business/<scope>/*.md) as a 10-invariant state graph, stdio MCP server, and live screen map. Use before editing domain code owned by a business contract or when scaffolding contract-first specs for AI coding agents.
---

# CanonTree (`canontree`)

CanonTree links human-readable, domain-scoped Markdown business rules and user
flows (`BUSINESS.md` + `business/<scope>/*.md`) directly to owned source files
(`owns_code`) and UI screen frames (`screens/`).

## Agent workflow

1. **Locate owning contract before editing code:**
   - Via MCP (`canontree mcp`): call `canon_owner` with `{ "path": "src/..." }`, then `canon_state` or `canon_scope` to read only the relevant states and attached `Law` blocks.
   - Via CLI: read `BUSINESS.md`, find the target scope under `business/<scope>/*.md` whose YAML front matter `owns_code` covers the file you plan to touch, and read only that file plus the `Law` blocks its states list.
2. **Update contract first (top-down change chain):**
   - When product behavior, rules, screens, or transitions change, update the `## Law:` or `## State:` block in `business/<scope>/*.md` in the same task before or alongside the code change.
3. **Verify all 10 invariants before committing:**
   ```sh
   canontree check
   canontree check --diff
   ```
   - `canontree check` enforces Rules 1–9 (unique IDs, scope alignment, required fields, valid transition verbs & targets, full BFS reachability from `app.launch` with zero dead ends, valid `Law` attachments, 100% screen frame coverage, and existing `owns_code` paths).
   - `canontree check --diff` enforces Rule 10: every modified file under a contract's `owns_code` in `git diff` must be accompanied by an edit to that owning contract (unless pure refactoring with unchanged behavior).

## Key commands

- `canontree` (or `canontree serve --open`) — start the live dark **Tree Map + Step Flow** visual control window on `http://127.0.0.1:5179`.
- `canontree check [--diff] [--self-test] [--json]` — validate contracts in CI or pre-commit hooks.
- `canontree init` — scaffold a zero-config `BUSINESS.md` + `business/<scope>/*.md` + `screens/` starter.
- `canontree mcp` — start the built-in JSON-RPC 2.0 `stdio` MCP server (`canon_overview`, `canon_scope`, `canon_state`, `canon_owner`).
