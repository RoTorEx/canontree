---
scope: core
owns_code:
  - src/lib.rs
  - src/model.rs
  - src/config.rs
---

# Core Domain Model & Workspace Discovery

## Law: `core.zero-unsafe`
- **Title:** Safe Rust and deterministic workspace loading
- **Rules:**
  - The crate enforces `unsafe_code = "forbid"` across library, binary, and tests.
  - Workspace configuration works zero-config when `BUSINESS.md` and `business/` exist, and supports optional `canontree.toml` overrides for custom entry states, screen directories, and multi-repository workspaces (`git_repos`).
  - Screen boards support both `frames.json` manifests and plain folders of `.png`, `.webp`, `.jpg`, `.jpeg`, `.svg`, or `.html` assets indexed by filename stem.

## Law: `core.home-precedence`
- **Title:** Self-contained installation home resolution
- **Rules:**
  - Active CanonTree home resolves in strict order: non-empty `CANONTREE_HOME`, then parent `<home>` of `<home>/bin/canontree` when `<home>` is `~/.canontree` or contains a regular `.canontree-install` marker file, then `~/.canontree`.
