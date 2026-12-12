---
scope: mcp
owns_code:
  - src/mcp.rs
---

# Built-in JSON-RPC 2.0 Stdio MCP Server

## Law: `mcp.catalog-budget`
- **Title:** Token-lean stdio MCP protocol compliance
- **Rules:**
  - `canontree mcp` speaks newline-delimited JSON-RPC 2.0 over stdin/stdout, writes zero stdout bytes for notifications (messages without `id`), and sends any `-v` diagnostics strictly to stderr.
  - The serialized `tools/list` catalog stays at or under `4,000` bytes with flat JSON Schema inputs and accurate `readOnlyHint: true` annotations so connecting CanonTree never bloats agent context windows.

## State: `mcp.stdio`
- **Title:** MCP session handshake and request loop
- **Status:** `active`
- **Screens:** `api`
- **Laws:** `mcp.catalog-budget`, `cli.flag-hygiene`
- **User sees:** JSON-RPC 2.0 `initialize`, `ping`, and `tools/list` responses over stdio pipe inside Claude Code, Codex, Cursor, or Gemini CLI.
- **Rules:**
  - Ignores `notifications/initialized` silently and returns `-32601` for unknown methods or `-32700` for malformed JSON frames.
- **Transitions:**
  - `system` `[tools/call request]` -> `mcp.tools` : execute targeted read-only contract lookup

## State: `mcp.tools`
- **Title:** Targeted domain-slice MCP tools
- **Status:** `active`
- **Screens:** `api`
- **Laws:** `mcp.catalog-budget`, `app.single-source`
- **User sees:** Structured JSON result for `canon_overview`, `canon_scope`, `canon_state`, or `canon_owner` without reading unrelated business files.
- **Rules:**
  - Returns `-32602` when required parameters (`scope`, `id`, or `path`) are missing or empty.
  - Re-reads workspace contracts on demand so edits made during an agent turn are reflected immediately.
- **Transitions:**
  - `system` -> `mcp.stdio` : flush single-line JSON-RPC response and await next frame
