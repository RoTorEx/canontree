use crate::config::CanonConfig;
use crate::parser::{parse_files, source_files};
use crate::server::build_map;
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};
use std::path::Path;

pub fn run_stdio(root: &Path, verbose: bool) -> Result<(), String> {
    if verbose {
        eprintln!(
            "canontree mcp: stdio JSON-RPC 2.0 started for {}",
            root.display()
        );
    }
    let stdin = io::stdin();
    let mut stdout = io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| format!("stdin error: {e}"))?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(resp) = handle_jsonrpc_line(root, trimmed) {
            let encoded = serde_json::to_string(&resp).unwrap_or_default();
            writeln!(stdout, "{encoded}").map_err(|e| format!("stdout error: {e}"))?;
            stdout
                .flush()
                .map_err(|e| format!("stdout flush error: {e}"))?;
        }
    }
    Ok(())
}

pub fn tools_catalog() -> Value {
    let ro = json!({
        "readOnlyHint": true,
        "destructiveHint": false,
        "idempotentHint": true,
        "openWorldHint": false
    });
    json!([
        {
            "name": "canon_overview",
            "description": "Return scopes, state/law/screen counts, git changed blocks, and graph validation problems.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "check_diff": { "type": "boolean", "description": "Also run Rule 10 owned-code co-change gate." }
                },
                "additionalProperties": false
            },
            "annotations": ro
        },
        {
            "name": "canon_scope",
            "description": "List all states, laws, and owns_code paths declared inside one business scope.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "scope": { "type": "string", "minLength": 1, "description": "Scope name (e.g. account, pets)." }
                },
                "required": ["scope"],
                "additionalProperties": false
            },
            "annotations": ro
        },
        {
            "name": "canon_state",
            "description": "Inspect one State or Law by ID, including rules, screens, attached laws, and incoming/outgoing transitions.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string", "minLength": 1, "description": "State or Law ID (e.g. account.code)." }
                },
                "required": ["id"],
                "additionalProperties": false
            },
            "annotations": ro
        },
        {
            "name": "canon_owner",
            "description": "Resolve which business/<scope>/*.md contract(s) own a given source file path via owns_code.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "minLength": 1, "description": "Repo-relative code file path." }
                },
                "required": ["path"],
                "additionalProperties": false
            },
            "annotations": ro
        }
    ])
}

pub fn handle_jsonrpc_line(root: &Path, raw: &str) -> Option<Value> {
    let parsed: Value = match serde_json::from_str(raw) {
        Ok(v) => v,
        Err(e) => {
            return Some(json!({
                "jsonrpc": "2.0",
                "id": Value::Null,
                "error": { "code": -32700, "message": format!("Parse error: {e}") }
            }));
        }
    };

    // Notifications have no `id` field -> must produce NO stdout frame!
    let id = parsed.get("id")?.clone();
    let method = parsed.get("method").and_then(Value::as_str).unwrap_or("");
    let params = parsed.get("params").cloned().unwrap_or_else(|| json!({}));

    match method {
        "initialize" => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "protocolVersion": "2025-03-26",
                "capabilities": { "tools": {} },
                "serverInfo": {
                    "name": "canontree",
                    "version": env!("CARGO_PKG_VERSION")
                }
            }
        })),
        "ping" => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {}
        })),
        "tools/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": { "tools": tools_catalog() }
        })),
        "tools/call" => {
            let Some(name) = params.get("name").and_then(Value::as_str) else {
                return Some(rpc_error(id, -32602, "Missing tool name"));
            };
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            match dispatch_tool(root, name, &args) {
                Ok(payload) => Some(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": [{
                            "type": "text",
                            "text": serde_json::to_string_pretty(&payload).unwrap_or_default()
                        }],
                        "isError": false
                    }
                })),
                Err((code, msg)) if code != 0 => Some(rpc_error(id, code, &msg)),
                Err((_, msg)) => Some(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": [{ "type": "text", "text": msg }],
                        "isError": true
                    }
                })),
            }
        }
        _ => Some(rpc_error(
            id,
            -32601,
            &format!("Method not found: {method}"),
        )),
    }
}

fn rpc_error(id: Value, code: i32, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message }
    })
}

fn dispatch_tool(root: &Path, name: &str, args: &Value) -> Result<Value, (i32, String)> {
    let ws = CanonConfig::load(root).map_err(|e| (0, e))?;
    match name {
        "canon_overview" => {
            let check_diff = args
                .get("check_diff")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let map = build_map(&ws, check_diff).map_err(|e| (0, e))?;
            let changed_states: Vec<&str> = map
                .states
                .iter()
                .filter(|s| s.changed)
                .map(|s| s.id.as_str())
                .collect();
            let changed_laws: Vec<&str> = map
                .laws
                .iter()
                .filter(|l| l.changed)
                .map(|l| l.id.as_str())
                .collect();
            Ok(json!({
                "root": map.root,
                "counts": map.counts,
                "scopes": map.scopes,
                "foundation": map.foundation,
                "change_base": map.change,
                "changed_states": changed_states,
                "changed_laws": changed_laws,
                "problems": map.problems
            }))
        }
        "canon_scope" => {
            let sc = args
                .get("scope")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .ok_or((-32602, "Parameter 'scope' is required".to_string()))?;
            let files = source_files(
                &ws.root,
                &ws.config.root_file,
                &ws.config.business_dir,
                &ws.config.ignore_dirs,
            )
            .map_err(|e| (0, e))?;
            let parsed = parse_files(&files, &ws.config.business_dir);
            let map = build_map(&ws, false).map_err(|e| (0, e))?;
            let owns: Vec<String> = parsed
                .files
                .iter()
                .filter(|f| f.dir_scope.as_deref() == Some(sc))
                .flat_map(|f| {
                    f.meta
                        .iter()
                        .flat_map(|m| m.owns.iter().map(|o| o.path.clone()))
                })
                .collect();
            let states: Vec<Value> = map
                .states
                .iter()
                .filter(|s| s.scope == sc)
                .map(|s| json!({ "id": s.id, "title": s.title, "status": s.status, "file": s.file, "line": s.line }))
                .collect();
            let laws: Vec<Value> = map
                .laws
                .iter()
                .filter(|l| l.scope == sc)
                .map(|l| json!({ "id": l.id, "title": l.title, "file": l.file, "line": l.line }))
                .collect();
            if states.is_empty() && laws.is_empty() {
                return Err((0, format!("Unknown or empty scope '{sc}'")));
            }
            Ok(json!({ "scope": sc, "owns_code": owns, "states": states, "laws": laws }))
        }
        "canon_state" => {
            let target_id = args
                .get("id")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .ok_or((-32602, "Parameter 'id' is required".to_string()))?;
            let map = build_map(&ws, false).map_err(|e| (0, e))?;
            if let Some(st) = map.states.iter().find(|s| s.id == target_id) {
                let incoming: Vec<Value> = map
                    .states
                    .iter()
                    .flat_map(|o| {
                        o.transitions
                            .iter()
                            .filter(|t| t.target == st.id)
                            .map(move |t| json!({ "from": o.id, "trigger": t.trigger, "guard": t.guard, "effect": t.effect }))
                    })
                    .collect();
                let attached_laws: Vec<&crate::model::LawOut> = map
                    .laws
                    .iter()
                    .filter(|l| st.laws.contains(&l.id))
                    .collect();
                return Ok(json!({
                    "kind": "state",
                    "state": st,
                    "incoming": incoming,
                    "attached_laws": attached_laws
                }));
            }
            if let Some(law) = map.laws.iter().find(|l| l.id == target_id) {
                return Ok(json!({ "kind": "law", "law": law }));
            }
            Err((0, format!("No State or Law found with ID '{target_id}'")))
        }
        "canon_owner" => {
            let code_path = args
                .get("path")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .ok_or((-32602, "Parameter 'path' is required".to_string()))?
                .trim_start_matches("./");
            let files = source_files(
                &ws.root,
                &ws.config.root_file,
                &ws.config.business_dir,
                &ws.config.ignore_dirs,
            )
            .map_err(|e| (0, e))?;
            let parsed = parse_files(&files, &ws.config.business_dir);
            let mut matches = Vec::new();
            for f in &parsed.files {
                let Some(meta) = &f.meta else {
                    continue;
                };
                let hit = meta.owns.iter().any(|o| {
                    let p = o.path.trim_end_matches('/');
                    code_path == p || code_path.starts_with(&format!("{p}/"))
                });
                if hit {
                    let block_ids: Vec<&str> = f.blocks.iter().map(|b| b.id.as_str()).collect();
                    matches.push(json!({
                        "contract_file": f.path,
                        "scope": f.dir_scope,
                        "blocks": block_ids
                    }));
                }
            }
            Ok(json!({ "path": code_path, "owners": matches }))
        }
        _ => Err((-32602, format!("Unknown tool: {name}"))),
    }
}
