use canontree::home::{MARKER_FILE, platform_asset_name, resolve_home};
use canontree::mcp::{handle_jsonrpc_line, tools_catalog};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_canontree"))
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn cli_version_help_and_verbose_hygiene() {
    let expected_ver = format!("canontree {}", env!("CARGO_PKG_VERSION"));

    for args in [vec!["-V"], vec!["--version"], vec!["version"]] {
        let out = Command::new(bin()).args(&args).output().unwrap();
        assert!(out.status.success(), "args {args:?} failed");
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), expected_ver);
        assert!(out.stderr.is_empty());
    }

    // `-h` must be rejected with a non-zero argument error (`cli-help-version-verbosity`)
    let bad_h = Command::new(bin()).arg("-h").output().unwrap();
    assert!(!bad_h.status.success(), "-h must NOT act as --help");

    // `--help` works on root and subcommands
    for args in [
        vec!["--help"],
        vec!["check", "--help"],
        vec!["mcp", "--help"],
    ] {
        let out = Command::new(bin()).args(&args).output().unwrap();
        assert!(out.status.success(), "help {args:?} failed");
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(text.contains("Usage:"), "missing Usage in {args:?}");
    }

    // `-v` writes diagnostics to stderr without polluting stdout JSON
    let root = repo_root().join("examples/vet-clinic");
    let quiet = Command::new(bin())
        .args(["check", "--json", "--root"])
        .arg(&root)
        .output()
        .unwrap();
    let loud = Command::new(bin())
        .args(["-v", "check", "--json", "--root"])
        .arg(&root)
        .output()
        .unwrap();
    assert!(quiet.status.success() && loud.status.success());
    assert_eq!(quiet.stdout, loud.stdout, "-v must not alter stdout JSON");
    assert!(
        !loud.stderr.is_empty(),
        "-v should emit diagnostic context on stderr"
    );
}

#[test]
fn init_and_check_end_to_end_plus_rule_violation() {
    let tmp = tempfile::tempdir().unwrap();
    let init_out = Command::new(bin())
        .args(["init", "--root"])
        .arg(tmp.path())
        .output()
        .unwrap();
    assert!(
        init_out.status.success(),
        "init failed: {}",
        String::from_utf8_lossy(&init_out.stderr)
    );

    // Generated starter must pass `canontree check --self-test` immediately
    let check_out = Command::new(bin())
        .args(["check", "--self-test", "--root"])
        .arg(tmp.path())
        .output()
        .unwrap();
    assert!(
        check_out.status.success(),
        "starter check failed: {}",
        String::from_utf8_lossy(&check_out.stderr)
    );
    let stdout = String::from_utf8_lossy(&check_out.stdout);
    assert!(stdout.contains("CanonTree self-test: 22 cases pass"));
    assert!(stdout.contains("CanonTree OK:"));

    // Breaking a transition target must fail with file:line and [rule 4]
    let home_flow = tmp.path().join("business/tasks/list.md");
    let broken = fs::read_to_string(&home_flow)
        .unwrap()
        .replace("-> `tasks.add`", "-> `tasks.ghost-state`");
    fs::write(&home_flow, broken).unwrap();

    let fail_out = Command::new(bin())
        .args(["check", "--root"])
        .arg(tmp.path())
        .output()
        .unwrap();
    assert!(!fail_out.status.success());
    let stderr = String::from_utf8_lossy(&fail_out.stderr);
    assert!(
        stderr.contains("business/tasks/list.md:") && stderr.contains("[rule 4]"),
        "unexpected stderr: {stderr}"
    );
}

#[test]
fn mcp_catalog_budget_unit_and_stdio_pipe_smoke() {
    let catalog = tools_catalog();
    let bytes = serde_json::to_vec(&catalog).unwrap();
    assert!(
        bytes.len() <= 4_000,
        "MCP tools/list catalog exceeded 4,000-byte budget: {} bytes",
        bytes.len()
    );

    let root = repo_root().join("examples/vet-clinic");

    // Notification must produce None (zero stdout frames)
    assert!(
        handle_jsonrpc_line(
            &root,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#
        )
        .is_none()
    );

    // Invalid params -> -32602
    let bad = handle_jsonrpc_line(
        &root,
        r#"{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"canon_state","arguments":{}}}"#,
    )
    .unwrap();
    assert_eq!(bad["error"]["code"], -32602);

    // Real stdio subprocess pipe smoke test
    let mut child = Command::new(bin())
        .args(["mcp", "--root"])
        .arg(&root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    {
        let stdin = child.stdin.as_mut().unwrap();
        for msg in [
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"test","version":"1.0"}}}),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
            json!({"jsonrpc":"2.0","id":2,"method":"ping"}),
            json!({"jsonrpc":"2.0","id":3,"method":"tools/list"}),
            json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"canon_overview","arguments":{}}}),
            json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"canon_scope","arguments":{"scope":"account"}}}),
            json!({"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"canon_state","arguments":{"id":"account.email"}}}),
            json!({"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"canon_owner","arguments":{"path":"src/account.ts"}}}),
        ] {
            writeln!(stdin, "{}", serde_json::to_string(&msg).unwrap()).unwrap();
        }
    }

    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let lines: Vec<Value> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| serde_json::from_str(l).expect("valid JSON-RPC frame"))
        .collect();
    // 8 messages sent, 1 notification -> exactly 7 responses!
    assert_eq!(lines.len(), 7);
    assert_eq!(lines[0]["id"], 1);
    assert_eq!(lines[1]["id"], 2);
    assert_eq!(lines[2]["result"]["tools"].as_array().unwrap().len(), 4);

    let owner_text = lines[6]["result"]["content"][0]["text"].as_str().unwrap();
    let owner_json: Value = serde_json::from_str(owner_text).unwrap();
    assert_eq!(
        owner_json["owners"][0]["contract_file"],
        "business/account/sign-in.md"
    );
}

#[test]
fn personal_distribution_install_home_precedence_and_self_update() {
    let tmp = tempfile::tempdir().unwrap();
    let fake_user_home = tmp.path().join("userhome");
    fs::create_dir_all(&fake_user_home).unwrap();

    // Package current test binary into a genuine `.tar.gz` release archive
    let asset = platform_asset_name().expect("supported test host platform");
    let stage = tmp.path().join("stage");
    fs::create_dir_all(&stage).unwrap();
    fs::copy(bin(), stage.join("canontree")).unwrap();

    let archive_v1 = tmp.path().join(asset);
    let tar_status = Command::new("tar")
        .arg("-czf")
        .arg(&archive_v1)
        .arg("-C")
        .arg(&stage)
        .arg("canontree")
        .status()
        .unwrap();
    assert!(tar_status.success());

    // 1. Custom `--dir` with a space overrides `CANONTREE_INSTALL_DIR` and creates `.canontree-install`
    let custom_home = tmp.path().join("Custom Canon Home");
    let env_dir = tmp.path().join("IgnoredEnvHome");
    let script = repo_root().join("scripts/install.sh");

    let inst = Command::new("sh")
        .arg(&script)
        .arg("--archive")
        .arg(&archive_v1)
        .arg("--dir")
        .arg(&custom_home)
        .arg("--no-profile")
        .env("HOME", &fake_user_home)
        .env("CANONTREE_INSTALL_DIR", &env_dir)
        .output()
        .unwrap();
    assert!(
        inst.status.success(),
        "install.sh failed: {}",
        String::from_utf8_lossy(&inst.stderr)
    );
    assert!(
        !env_dir.exists(),
        "--dir must override CANONTREE_INSTALL_DIR"
    );
    assert!(custom_home.join(MARKER_FILE).is_file());
    let installed_bin = custom_home.join("bin/canontree");
    assert!(installed_bin.is_file());

    // Verify `resolve_home` picks up `<custom_home>/bin/canontree` via `.canontree-install`
    assert_eq!(
        fs::canonicalize(resolve_home(Some(&installed_bin))).unwrap(),
        fs::canonicalize(&custom_home).unwrap()
    );

    // 2. Test `canontree update` (stable by default, `--prerelease` opts into rc)
    // Add an extra user file inside `custom_home` to ensure `update` never wipes user home files
    let user_note = custom_home.join("keep-me.txt");
    fs::write(&user_note, "precious").unwrap();

    let archive_bytes = fs::read(&archive_v1).unwrap();
    let digest = format!("{:x}", Sha256::digest(&archive_bytes));
    let sums_path = tmp.path().join("SHA256SUMS");
    fs::write(&sums_path, format!("{digest}  {asset}\n")).unwrap();

    let archive_url = format!("file://{}", archive_v1.display());
    let sums_url = format!("file://{}", sums_path.display());
    let releases_json = tmp.path().join("releases.json");
    fs::write(
        &releases_json,
        serde_json::to_string_pretty(&json!([
            {
                "tag_name": "v0.2.0-rc.1",
                "prerelease": true,
                "draft": false,
                "assets": [
                    { "name": asset, "browser_download_url": archive_url },
                    { "name": "SHA256SUMS", "browser_download_url": sums_url }
                ]
            },
            {
                "tag_name": "v0.1.9",
                "prerelease": false,
                "draft": false,
                "assets": [
                    { "name": asset, "browser_download_url": archive_url },
                    { "name": "SHA256SUMS", "browser_download_url": sums_url }
                ]
            }
        ]))
        .unwrap(),
    )
    .unwrap();

    // Default `update` must select stable `0.1.9` and ignore `0.2.0-rc.1`
    let upd_stable = Command::new(&installed_bin)
        .arg("update")
        .env("HOME", &fake_user_home)
        .env("CANONTREE_RELEASES_JSON", &releases_json)
        .output()
        .unwrap();
    assert!(
        upd_stable.status.success(),
        "stable update failed: {}",
        String::from_utf8_lossy(&upd_stable.stderr)
    );
    assert!(
        String::from_utf8_lossy(&upd_stable.stdout).contains("Updated canontree to 0.1.9"),
        "unexpected stdout: {}",
        String::from_utf8_lossy(&upd_stable.stdout)
    );
    assert_eq!(fs::read_to_string(&user_note).unwrap(), "precious");

    // `--prerelease` must select `0.2.0-rc.1`
    let upd_rc = Command::new(&installed_bin)
        .args(["update", "--prerelease"])
        .env("HOME", &fake_user_home)
        .env("CANONTREE_RELEASES_JSON", &releases_json)
        .output()
        .unwrap();
    assert!(upd_rc.status.success());
    assert!(String::from_utf8_lossy(&upd_rc.stdout).contains("Updated canontree to 0.2.0-rc.1"));
}

fn http_get(addr: &str, path: &str) -> (u16, String) {
    let mut stream = TcpStream::connect(addr).unwrap();
    let req = format!("GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).unwrap();
    let mut raw = String::new();
    stream.read_to_string(&mut raw).unwrap();
    let (head, body) = raw.split_once("\r\n\r\n").unwrap_or((&raw, ""));
    let code: u16 = head
        .lines()
        .next()
        .unwrap_or("")
        .split_whitespace()
        .nth(1)
        .unwrap_or("0")
        .parse()
        .unwrap_or(0);
    (code, body.to_string())
}

fn start_server(root: &Path) -> (std::process::Child, String) {
    let mut child = Command::new(bin())
        .args(["serve", "--port", "0", "--root"])
        .arg(root)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    let mut line = String::new();
    {
        let stdout = child.stdout.as_mut().unwrap();
        let mut reader = BufReader::new(stdout);
        reader.read_line(&mut line).unwrap();
    }
    // "CanonTree on http://127.0.0.1:<port> (Ctrl-C stops it)"
    let addr = line
        .split_whitespace()
        .find_map(|tok| tok.strip_prefix("http://"))
        .expect("bound http address")
        .to_string();

    (child, addr)
}

#[test]
fn http_server_endpoints_and_path_traversal_guard() {
    let (mut child, addr) = start_server(&repo_root().join("examples/vet-clinic"));
    let (code_ui, body_ui) = http_get(&addr, "/");
    assert_eq!(code_ui, 200);
    assert!(body_ui.contains("Tree Map") && body_ui.contains("Step Flow"));

    let (code_api, body_api) = http_get(&addr, "/api/map");
    assert_eq!(code_api, 200);
    let payload: Value = serde_json::from_str(&body_api).unwrap();
    assert_eq!(payload["problems"].as_array().unwrap().len(), 0);
    assert!(payload["counts"]["states"].as_u64().unwrap() >= 6);

    let (code_scr, body_scr) = http_get(&addr, "/screens/account-email.html");
    assert_eq!(code_scr, 200);
    assert!(body_scr.contains("Enter your email"));

    // Path traversal attempts MUST return 404
    for evil in [
        "/screens/../../BUSINESS.md",
        "/screens/..%2fBUSINESS.md",
        "/screens/../src/account.ts",
    ] {
        let (code_evil, _) = http_get(&addr, evil);
        assert_eq!(code_evil, 404, "traversal {evil} did not return 404");
    }

    let _ = child.kill();
    let _ = child.wait();
}

#[test]
fn law_links_resolve_only_declared_project_documents() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("project");
    fs::create_dir_all(root.join("business/demo")).unwrap();
    fs::create_dir(root.join("docs")).unwrap();
    fs::write(root.join("BUSINESS.md"), "# Entry").unwrap();
    fs::write(root.join("docs/A B.md"), "# First Steps\n<b>literal</b>\n").unwrap();
    fs::write(root.join("docs/other.md"), "unlisted").unwrap();
    fs::write(tmp.path().join("outside.md"), "outside").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(tmp.path().join("outside.md"), root.join("docs/escape.md")).unwrap();
    fs::write(
        root.join("business/demo/law.md"),
        r#"---
scope: demo
owns_code:
  - BUSINESS.md
---

## Notes
## Law: `demo.links`
- **Title:** Links
- **Rules:**
  - [Guide](../../docs/A%20B.md#first-steps) [Section](#notes) [Line](../../BUSINESS.md#L1)
  - [Missing](missing.md) [Broken](#unknown) [External](https://example.org)
  - [Outside](../../../outside.md) [Symlink](../../docs/escape.md)
  - [Unsafe](javascript:bad) [Absolute](/BUSINESS.md) `[Literal](../../docs/other.md)`
"#,
    )
    .unwrap();
    let (mut child, addr) = start_server(&root);
    let get = |target: &str| http_get(&addr, &format!("/law-document/demo.links/{target}"));
    let (status, doc) = get("..%2F..%2Fdocs%2FA%2520B.md%23first-steps");
    let section = get("%23notes");
    let line = get("..%2F..%2FBUSINESS.md%23L1");
    let rejected = [
        "missing.md",
        "%23unknown",
        "javascript%3Abad",
        "%2FBUSINESS.md",
        "..%2F..%2F..%2Foutside.md",
        "..%2F..%2Fdocs%2Fescape.md",
        "..%2F..%2Fdocs%2Fother.md",
    ]
    .map(|target| (target, get(target).0));
    let _ = child.kill();
    let _ = child.wait();
    assert_eq!(status, 200);
    assert!(doc.contains(r#"id="first-steps""#));
    assert!(doc.contains("&lt;b&gt;literal&lt;/b&gt;"));
    assert_eq!(section.0, 200);
    assert!(section.1.contains(r#"id="notes""#));
    assert_eq!(line.0, 200);
    for (target, status) in rejected {
        assert_eq!(status, 404, "{target}");
    }
}

#[allow(dead_code)]
fn _assert_path(_p: &Path) {}
