---
scope: graph
owns_code:
  - src/parser.rs
  - src/validate.rs
  - src/git_diff.rs
  - src/selftest.rs
---

# Contract Parser & 10-Invariant Graph Validator

## Law: `graph.ten-invariants`
- **Title:** Ten structural, reachability, screen, and co-change invariants
- **Rules:**
  - Every workspace must satisfy Rules 1–9 on `canontree check`: (1) unique root state in `BUSINESS.md` with >= 1 outgoing transition; (2) globally unique IDs; (3) directory/front-matter/ID-prefix alignment; (4) valid transition targets; (5) full BFS reachability from entry state; (6) no dead-end active states; (7) no ambiguous duplicate transitions; (8) existing screen assets and 100% board frame claim coverage; (9) required fields, valid `Status`, valid `Laws`, and valid `owns_code` paths on disk.
  - With `--diff`, Rule 10 requires every modified file under a contract's `owns_code` in `git diff` to be accompanied by an edit in that owning contract file.

## State: `graph.validation`
- **Title:** Parse and validate contract graph
- **Status:** `active`
- **Screens:** `cli`
- **Laws:** `app.single-source`, `graph.ten-invariants`
- **User sees:** Exact `file:line: [rule N] message` diagnostics on stderr when an invariant breaks, or `CanonTree OK` summary counts on stdout when valid.
- **Rules:**
  - Reports every violation across all files in deterministic order rather than stopping at the first error.
  - Assigns deterministic topological `(layer, row)` positions to every reachable state.
- **Transitions:**
  - `system` `[--diff enabled]` -> `graph.diff-gate` : verify git diff co-change compliance against owns_code
  - `system` `[--self-test enabled]` -> `graph.selftest` : run built-in 22-case negative and positive mutation suite
  - `system` `[validation complete]` -> `cli.check` : return exit status 0 (valid) or 1 (violations found)

## State: `graph.diff-gate`
- **Title:** Rule 10 owned-code git diff co-change gate
- **Status:** `active`
- **Screens:** `cli`
- **Laws:** `graph.ten-invariants`
- **User sees:** Rule 10 failure naming any modified code file whose owning `business/<scope>/*.md` contract was left untouched.
- **Rules:**
  - Supports both single-repo workspaces and multi-repo parent directories declared via `git_repos` in `canontree.toml`.
- **Transitions:**
  - `system` -> `cli.check` : merge Rule 10 problems into check output

## State: `graph.selftest`
- **Title:** Built-in 22-case broken-graph self-test suite
- **Status:** `active`
- **Screens:** `cli`
- **Laws:** `graph.ten-invariants`
- **User sees:** `CanonTree self-test: 22 cases pass` confirming every parser and validator rule catches its targeted failure mode.
- **Rules:**
  - The baseline preserves inline law links and the declaring contract path for the viewer.
  - Exercises positive baseline plus synthetic mutations covering Rules 1 through 10 without touching user files.
- **Transitions:**
  - `system` -> `graph.validation` : proceed to workspace validation after self-tests pass
