# CanonTree

CanonTree checks the business rules and user flows in your Markdown files.
Run it in CI to catch unreachable screens and changes to code whose contract
was left behind. Explore the same graph in a browser or query it from an
AI coding agent over [MCP](#mcp-server-for-claude-code-codex--cursor).

With Git and stable Rust, try the sample veterinary clinic before writing a contract.

```sh
git clone https://github.com/RoTorEx/canontree.git
cd canontree
cargo run --locked -- check --root examples/vet-clinic
```

The check validates the example without launching a server.
[Install the CLI](#install) or [start your own graph](#60-second-quickstart).

[![CI](https://github.com/RoTorEx/canontree/actions/workflows/ci.yml/badge.svg)](https://github.com/RoTorEx/canontree/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-38bdf8.svg)](LICENSE)
[![Rust 2024](https://img.shields.io/badge/Rust-2024_Edition-f97316.svg)](Cargo.toml)
[![MCP Ready](https://img.shields.io/badge/MCP-stdio_JSON--RPC_2.0-34d399.svg)](#mcp-server-for-claude-code-codex--cursor)

<!-- mcp-name: io.github.RoTorEx/canontree -->

![How CanonTree works: scoped Markdown contracts become one verified state graph read by CI, coding agents, and people](https://raw.githubusercontent.com/RoTorEx/canontree/main/docs/assets/how-it-works.png)

---

## The Problem: Why Specs Break in Agentic Coding

CanonTree grew out of a sprawl of spec files and rules that piled up while its author was building an iOS app with coding agents.

When teams build real products with **Claude Code, OpenAI Codex, Cursor, Windsurf, or Gemini CLI**, product truth usually dies in one of two ways:

1. **The Monolithic `SPEC.md` Context Bomb** — Putting every business rule, edge case, and user story into one giant `BUSINESS.md` or `PRD.md` forces every agent turn to ingest tens of thousands of irrelevant tokens. After context compaction ("agent amnesia"), agents hallucinate rules from neighboring domains and silently break invariants.
2. **Dead Diagrams & Disconnected User Stories** — Miro boards, Figma flow arrows, Gherkin feature walls, and Jira user stories are invisible to CI. Nobody knows whether every screen belongs to a real state, whether a state is unreachable, or whether an agent changed `src/account.ts` while forgetting to update the business rule it implements.

**CanonTree (`canontree`)** fixes both in a single zero-runtime-dependency Rust binary:

- **Domain-Scoped Markdown Contracts (`BUSINESS.md` + `business/<scope>/*.md`)** — Each file owns explicit code paths (`owns_code`), declares reusable invariants (`## Law:`) and user-facing states (`## State:`), claims UI screen frames (`Screens:`), and wires explicit transitions (`trigger [guard] -> target : effect`).
- **10 Graph & Git-Diff Invariants in Milliseconds (`canontree check`)** — Fails CI with exact `file:line` diagnostics on dead-end states, unreachable flows, broken law references, unclaimed UI screens, missing `owns_code` paths, or modified code whose owning contract wasn't updated (`--diff`).
- **Built-in Stdio MCP Server (`canontree mcp`, tool catalog under 2 KB)** — Gives AI agents 4 surgical read-only tools (`canon_overview`, `canon_scope`, `canon_state`, `canon_owner`) so they load **only** the touched domain slice.
- **Interactive dark Control Window (`canontree`)** — Renders a tidy horizontal collapsible mindmap (**Tree Map**) and a 3-column state-machine stepper (**Step Flow**) with live HTML / PNG / SVG screen previews and instant SSE reload as agents edit files on disk.

![Tree Map of the bundled vet clinic example: every state of the product, with the selected state's rules and screen on the right](https://raw.githubusercontent.com/RoTorEx/canontree/main/docs/assets/tree-map.png)

![Step Flow of the same example: one state in the middle, the ways in on the left, the ways out on the right](https://raw.githubusercontent.com/RoTorEx/canontree/main/docs/assets/step-flow.png)

---

## See It Catch Two Agent Mistakes in 30 Seconds

![CanonTree demo: check passes, a code-only change fails the diff gate, an unreachable state fails the graph check, then the live map shows the fixed flow](https://raw.githubusercontent.com/RoTorEx/canontree/main/docs/assets/demo.gif)

The two failures from the recording, as one still:

![canontree check failing with file and line: a code-only change breaks rule 10, an unreachable dead-end state breaks rules 5 and 6](https://raw.githubusercontent.com/RoTorEx/canontree/main/docs/assets/check-failure.png)

Run the same walkthrough yourself. It copies `examples/vet-clinic`, a made-up vet clinic website, into a throwaway Git repository and touches nothing else:

```sh
git clone https://github.com/RoTorEx/canontree && cd canontree
sh examples/demo.sh                 # needs `canontree` on PATH
CANONTREE="npx -y canontree" sh examples/demo.sh   # or run it without installing
```

1. `canontree check` passes on a healthy 6-state, 5-screen product map.
2. An agent makes sign-in codes last 30 minutes in `src/account.ts` and forgets the business rule: `canontree check --diff` fails at `business/account/sign-in.md:4` (rule 10).
3. Updating the owning contract in the same change opens the gate.
4. The agent adds a Vaccines screen and a `pets.vaccines` state wired to nothing: rules 5 and 6 fail with `file:line`.
5. One patch wires it in, the graph is valid again with 7 states and 6 screens, and `canontree serve` shows the new state with its own screen.

---

## Where CanonTree Fits

CanonTree is not another spec-writing workflow. Spec Kit, OpenSpec, BMAD, and Kiro organize **how a change gets specified and built** (proposal, tasks, code). CanonTree maintains **what the product is** once those changes land: a long-lived map of states, screens, and rules that CI can verify. Use it alongside them.

| You already use | What it gives you | What CanonTree adds |
| --- | --- | --- |
| Spec Kit, OpenSpec, BMAD, Kiro specs | Per-feature or per-change specs and task plans | A persistent product state graph that every change must keep valid: reachability, no dead ends, screen coverage |
| Path-scoped agent rules (`.claude/rules` `paths`, Cursor `globs`, Kiro `fileMatch`) | Instructions loaded by file path | Product rules scoped by business domain, plus reverse lookup from a source file to its owning contract (`canon_owner`) |
| Spec and docs drift linters | A signal that documentation and code diverged | A co-change gate driven by an explicit ownership map (`owns_code`) |
| Figma or Miro flows, statechart editors | A picture of the user flow | The same flow as Git-diffable text, checked in CI and bound to screen frames |

Honest limits:

- CanonTree reads only its own Markdown grammar. There is no importer or adapter for Spec Kit, OpenSpec, or Kiro files yet.
- Rule 10 proves the owning contract changed in the same diff. It does not prove the new wording is right; a human or reviewing agent still has to read it.
- It models user-facing states and rules. It is not a model checker for your code.

---

## Measured Agent Context Savings (A/B on One Codebase)

Measured on the production iOS app codebase CanonTree grew out of (**123 states, 63 laws, 240 screens**), before and after moving from a monolithic specification plus user-story board (`~800 KB`) to scoped contracts (`192 KB` across 11 scopes). The suite is **3 product-rule question tasks × 2 models × before/after = 12 runs**, one run each. It was run with the Node prototype CanonTree grew out of, before the MCP server existed, so it measures the scoped-contract layout rather than the `canontree mcp` tools.

| Model / Agent Harness | Metric | Monolithic Spec (`before`) | Scoped Contracts (`after`) | Delta |
| --- | --- | ---: | ---: | ---: |
| **Qwen (`qwen4-max`)** | Total tokens across the 3 tasks | `501,076` | `216,544` | **-56.8%** |
| **Qwen (`qwen4-max`)** | Wall-clock completion time | `110.5 s` | `67.6 s` | **-38.8%** |
| **Qwen (`qwen4-max`)** | File / search tool calls | `22` | `14` | **-36.4%** |
| **Kimi (`kimi-code`)** | Cumulative multi-turn tool context | `950.7 KB` | `250.9 KB` | **-73.6%** |
| **Kimi (`kimi-code`)** | Raw tool payload read | `414.9 KB` | `142.7 KB` | **-65.6%** |
| **Both models** | Answer accuracy on 15 checked facts | `15/15` | `15/15` | **no change** |

Accuracy was already perfect before, so this shows a cost and speed gain, not an accuracy gain. The sample is small; treat the numbers as directional and measure on your own repository.

---

## Install

### One-Line Shell Installer (macOS & Linux, SHA-256 Verified)

```sh
curl -fsSL https://raw.githubusercontent.com/RoTorEx/canontree/main/scripts/install.sh | sh
```

### npm / npx (Zero-Install CLI & MCP Server)

```sh
npx canontree init
npx canontree check
npx -y canontree mcp
```

### Python / uvx / pipx

```sh
uvx canontree check
pipx install canontree
```

### Cargo (`crates.io`, Rust 1.85+)

```sh
cargo install canontree --locked
```

### Agent Skill (`Claude Code` / `Codex` / `Cursor`)

Copy [`SKILL.md`](SKILL.md) (or `skills/canontree/SKILL.md`) into your agent's skills folder, for example `.claude/skills/canontree/SKILL.md`.

---

## 60-Second Quickstart

```sh
# 1. Scaffold BUSINESS.md + business/<scope>/*.md + screens/ in any repo
canontree init

# 2. Validate all 10 structural, reachability, screen, and owns_code invariants
canontree check

# 3. Open the live dark Tree Map + Step Flow viewer on http://127.0.0.1:5179
canontree serve --open
```

Want to click through a complete tiny product first? The bundled example is a made-up vet clinic website: open the site, sign in with an email code, register your dog (6 states, 3 laws, 5 screens).

```sh
canontree serve --root examples/vet-clinic --open
```

---

## Scoped Markdown Contract Grammar

CanonTree requires **zero DSL compilers or proprietary databases** — everything is plain Git-diffable Markdown.

### 1. Root Router (`BUSINESS.md`)

Holds cross-cutting `app.*` laws and the single entry state `app.launch`:

```markdown
# Vet Clinic — Product Truth Router

## Law: `app.one-thing-per-screen`
- **Title:** One thing per screen
- **Rules:**
  - Every screen asks for one thing and has exactly one primary button.

## State: `app.launch`
- **Title:** Open the clinic website
- **Status:** `active`
- **Screens:** `system`
- **Laws:** `app.one-thing-per-screen`
- **User sees:** The site loads and decides where the visitor goes first.
- **Rules:**
  - Nobody needs an account to see the opening hours.
- **Transitions:**
  - `system` `[not signed in]` -> `site.home` : show the public home page
  - `system` `[already signed in]` -> `pets.list` : go straight to the owner's pets
```

### 2. Scoped Domain Contracts (`business/<scope>/*.md`)

Every file under `business/<scope>/` starts with YAML front matter declaring its `scope` and `owns_code` paths:

```markdown
---
scope: account
owns_code:
  - src/account.ts
---

## Law: `account.email-code`
- **Title:** Sign in with a one-time email code
- **Rules:**
  - There are no passwords. Signing in sends a 6-digit code to the owner's email.
  - A code works once and expires after 10 minutes.

## State: `account.code`
- **Title:** Enter the code from the email
- **Status:** `active`
- **Screens:** `account-code`
- **Laws:** `account.email-code`
- **User sees:** Six boxes for the code and a "Confirm" button.
- **Rules:**
  - A wrong or expired code keeps the owner on this screen with a short message.
- **Transitions:**
  - `tap Confirm` `[code is correct]` -> `pets.list` : sign the owner in
  - `tap Use another email` -> `account.email` : go back and change the email
```

- **Supported `Status` values:** `` `active` `` (live in production) and `` `later` `` (roadmap / unbuilt state)
- **Screen assets (`Screens:`):** Auto-discovers `screens/*.{png,webp,jpg,svg,html}` (or `design/**/screens/frames.json`), plus virtual tokens `` `system` ``, `` `api` ``, `` `worker` ``, `` `event` ``, `` `cli` `` for headless states.

---

## The 10 CI Invariants (`canontree check`)

| Rule | Invariant Enforced |
| :---: | --- |
| **1** | `BUSINESS.md` defines the entry state (`app.launch`) exactly once with at least one outgoing transition. |
| **2** | Every `State` and `Law` ID is globally unique across all files (reported with both `file:line` locations). |
| **3** | Folder name `business/<scope>/`, front matter `scope:`, and every `<scope>.*` block ID prefix agree 100%. |
| **4** | Every `Transitions` line parses cleanly and points to an existing `State` ID (never a `Law` or typo). |
| **5** | **Full Graph Reachability:** every `State` is reachable from `app.launch` via BFS (zero orphan states). |
| **6** | **Zero Dead Ends:** every `active` `State` has at least one transition to another `State`. |
| **7** | **Zero Ambiguous Branches:** duplicate `(trigger, guard)` pairs on a `State` cannot point to different targets. |
| **8** | **100% Screen Coverage:** every screen token named by a `State` exists on disk, and every screen file in `screens/` is claimed by at least one `State`. |
| **9** | Every required field (`Title`, valid `Status`, `Screens`, `User sees`, non-empty `Rules`), referenced `Law`, and `owns_code` path on disk exists. |
| **10** | **Contract-First Diff Gate (`canontree check --diff`):** if `git diff` modifies a source file covered by `owns_code`, the owning `business/<scope>/*.md` contract must also be reviewed/updated in the diff. |

---

## MCP Server for Claude Code, Codex & Cursor

`canontree mcp` runs a fast, zero-bloat JSON-RPC 2.0 `stdio` server whose entire `tools/list` catalog is under **2 KB** (CI enforces a 4,000-byte budget):

| Tool | Purpose |
| --- | --- |
| `canon_overview` | Return scopes, state/law/screen counts, git-changed blocks, and any graph invariant violations. |
| `canon_scope` | List all states, laws, and `owns_code` paths inside one scope (`e.g. "account"`). |
| `canon_state` | Inspect one `State` or `Law` by ID, including full rules, screens, attached laws, and incoming + outgoing transitions. |
| `canon_owner` | Reverse-lookup which `business/<scope>/*.md` contract owns a source file (`e.g. "src/account.ts"`) before editing it. |

### Claude Code (`.mcp.json`) / Cursor (`.cursor/mcp.json`)

```json
{
  "mcpServers": {
    "canontree": {
      "command": "canontree",
      "args": ["mcp"]
    }
  }
}
```

No install? Use `"command": "npx", "args": ["-y", "canontree", "mcp"]` (or `uvx canontree mcp`). MCP Registry name: `io.github.RoTorEx/canontree`.

### OpenAI Codex (`~/.codex/config.toml`)

```toml
[mcp_servers.canontree]
command = "canontree"
args = ["mcp"]
```

---

## Multi-Repo & Microservice Workspaces (`canontree.toml`)

CanonTree works **zero-config** out of the box. When running agents from a parent umbrella folder above multiple microservice repositories, drop an optional `canontree.toml` in the workspace root:

```toml
root_file = "BUSINESS.md"
business_dir = "business"
entry_state = "app.launch"
screens_dir = "screens"
ignore_dirs = ["examples", "vendor"]
foundation_scopes = ["ledger", "design", "core"]

# Multi-repo Rule 10 `--diff` inspection across child microservice Git checkouts:
git_repos = [".", "services/billing", "services/auth", "apps/web"]
```

And inside each contract's front matter, point `owns_code` to child service paths (`services/billing/src/capture.rs`).

---

## CLI Reference

```text
canontree [OPTIONS] [COMMAND]

Commands:
  serve    Start the local interactive Tree Map and Step Flow control window on 127.0.0.1 (default)
  check    Validate all graph, law, screen-coverage, and owned-code invariants
  init     Scaffold a working BUSINESS.md + business/<scope>/*.md + screens/ starter
  mcp      Run the built-in JSON-RPC 2.0 stdio MCP server for AI coding agents
  update   Update the active canontree installation in place from GitHub Releases
  version  Print the installed version and exit

Global Options:
      --root <ROOT>  Project or multi-repo workspace root directory [default: .]
  -v, --verbose      Print extra diagnostic context on stderr
  -V, --version      Print the installed version and exit
      --help         Show help for canontree or the selected subcommand
```

---

## License

MIT. See [LICENSE](LICENSE).
