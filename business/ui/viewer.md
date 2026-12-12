---
scope: ui
owns_code:
  - src/server.rs
  - src/ui.html
---

# Interactive Tree Map & Step Flow Control Window

## Law: `ui.localhost-safety`
- **Title:** Localhost binding and traversal-proof screen serving
- **Rules:**
  - `/screens/<file>` canonicalizes both the board directory and requested file path, rejecting `..` or symlink escapes outside the board directory with HTTP `404`.
  - All viewer rendering uses embedded zero-CDN vanilla HTML/CSS/SVG so it works completely offline and inside air-gapped sandboxes.
  - Local law links can open only referenced text documents inside the canonical workspace. Missing targets, unknown fragments and escapes return 404. Treat Markdown content and HTML as inert text.
  - Every HTTP/1.1 connection drains request headers through the blank line before sending the response and closing the socket.

## State: `ui.tree-map`
- **Title:** Domain-aware horizontal tidy mindmap (Tree Map)
- **Status:** `active`
- **Screens:** `system`
- **Laws:** `ui.localhost-safety`
- **User sees:** Left-to-right collapsible mindmap rooted at `app.launch` with smooth cubic Bezier edges, scope filter pills, depth presets (`+1`, `+2`, `All`), git-changed badges, and pan/zoom canvas.
- **Rules:**
  - Computes a domain-aware spanning tree with Reingold-Tilford bottom-up subtree contour layout so sibling branches never overlap vertically.
  - Collapsing or expanding a node badge (`+N`) reveals or folds downstream states smoothly while preserving zoom focus.
- **Transitions:**
  - `tap state node` -> `ui.inspector` : open right-hand screen preview, rules, laws, and transitions drawer
  - `tap Step Flow` -> `ui.step-flow` : switch to 3-column state-machine stepper focused on active state

## State: `ui.step-flow`
- **Title:** Three-column state-machine stepper (Step Flow)
- **Status:** `active`
- **Screens:** `system`
- **Laws:** `ui.localhost-safety`
- **User sees:** Incoming callers on the left, the active state card in the center, and outgoing `[trigger + guard] -> target` transitions on the right.
- **Rules:**
  - Clicking any incoming caller or outgoing transition card walks through the product flow step-by-step and updates the URL hash.
- **Transitions:**
  - `tap transition card` -> `ui.inspector` : focus target state and refresh live screen preview
  - `tap Tree Map` -> `ui.tree-map` : return to full mindmap overview

## State: `ui.inspector`
- **Title:** Live screen preview, law drawer, and transition inspector
- **Status:** `active`
- **Screens:** `system`
- **Laws:** `ui.localhost-safety`, `app.single-source`
- **User sees:** Scaled live HTML or PNG/SVG screen frame preview, `User sees` copy, attached `Laws` accordion, bullet `Rules`, source `file:line`, and clickable incoming/outgoing transitions.
- **Rules:**
  - Live SSE `/events` refreshes the map automatically whenever an agent edits any `BUSINESS.md`, `business/<scope>/*.md`, or screen asset on disk.
  - Both law panels support keyboard-accessible inline links. Resolve relative paths and heading or line fragments from the declaring contract. Permit HTTPS, leave other schemes and inline code inert, and keep graph selection in the original tab.
  - A state with several screens shows one pill per screen, labelled with the screen id exactly as the contract writes it.
- **Transitions:**
  - `open law link` -> `ui.inspector` : keep the selected state while opening the document in another tab
  - `tap target state` -> `ui.inspector` : navigate directly to target state
  - `tap canvas` -> `ui.tree-map` : pan or select another branch in mindmap view
