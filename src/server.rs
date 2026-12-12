use crate::config::{CanonConfig, ResolvedWorkspace};
use crate::git_diff::inspect_changes;
use crate::model::{
    LawOut, MapCounts, MapPayload, ScreenAsset, StateOut, is_board_furniture, is_virtual_screen,
};
use crate::parser::{parse_files, source_files};
use crate::validate::{ValidateContext, layout_graph, validate, validate_co_change};
use std::collections::BTreeSet;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime};

const UI_HTML: &str = include_str!("ui.html");

pub fn build_map(ws: &ResolvedWorkspace, check_diff: bool) -> Result<MapPayload, String> {
    let files = source_files(
        &ws.root,
        &ws.config.root_file,
        &ws.config.business_dir,
        &ws.config.ignore_dirs,
    )?;
    let model = parse_files(&files, &ws.config.business_dir);

    let screen_ids: Option<BTreeSet<String>> = ws
        .screens
        .as_ref()
        .map(|b| b.frames.keys().cloned().collect());
    let system_ids: Option<BTreeSet<String>> = ws
        .system
        .as_ref()
        .map(|b| b.frames.keys().cloned().collect());

    let exists = |rel: &str| ws.root.join(rel).exists();
    let vctx = ValidateContext {
        root_file: &ws.config.root_file,
        business_dir: &ws.config.business_dir,
        entry_state: &ws.config.entry_state,
        screen_frames: screen_ids.as_ref(),
        system_frames: system_ids.as_ref(),
        path_exists: &exists,
    };
    let mut problems = validate(&model, &vctx);
    let change = inspect_changes(&ws.root, &ws.config.git_repos);
    if check_diff {
        problems.extend(validate_co_change(&model, &change));
    }

    let mut changed_frames = BTreeSet::new();
    if let Some(sb) = &ws.screens {
        let pfx = format!("{}/", sb.rel_dir.trim_end_matches('/'));
        for p in &change.changed_paths {
            if let Some(rest) = p.strip_prefix(&pfx)
                && let Some(stem) = Path::new(rest).file_stem().and_then(|s| s.to_str())
            {
                changed_frames.insert(stem.to_string());
            }
        }
    }

    let root_scope = ws
        .config
        .entry_state
        .split('.')
        .next()
        .unwrap_or("app")
        .to_string();
    let scope_of = |file: &str| -> String {
        if file == ws.config.root_file {
            root_scope.clone()
        } else {
            file.split('/').nth(1).unwrap_or("app").to_string()
        }
    };

    let resolve_screen = |id: &str| -> ScreenAsset {
        if is_virtual_screen(id) {
            return ScreenAsset {
                id: id.to_string(),
                board: None,
                file: None,
                kind: "virtual".to_string(),
            };
        }
        if let Some(sb) = &ws.screens
            && let Some(file) = sb.frames.get(id)
        {
            return ScreenAsset {
                id: id.to_string(),
                board: Some("screens".to_string()),
                file: Some(file.clone()),
                kind: asset_kind(file),
            };
        }
        if let Some(sysb) = &ws.system
            && let Some(file) = sysb.frames.get(id)
        {
            return ScreenAsset {
                id: id.to_string(),
                board: Some("system".to_string()),
                file: Some(file.clone()),
                kind: asset_kind(file),
            };
        }
        ScreenAsset {
            id: id.to_string(),
            board: Some("screens".to_string()),
            file: Some(format!("{id}.html")),
            kind: "html".to_string(),
        }
    };

    let nodes: Vec<(String, String)> = model
        .states
        .iter()
        .map(|s| (s.id.clone(), scope_of(&s.file)))
        .collect();
    let edges: Vec<(String, String)> = model
        .states
        .iter()
        .flat_map(|s| {
            s.transitions
                .iter()
                .map(move |t| (s.id.clone(), t.target.clone()))
        })
        .collect();
    let positions = layout_graph(&nodes, &edges, std::slice::from_ref(&ws.config.entry_state));

    let states: Vec<StateOut> = model
        .states
        .iter()
        .map(|s| {
            let changed = change.is_block_touched(s)
                || s.screens.iter().any(|x| changed_frames.contains(&x.id));
            StateOut {
                id: s.id.clone(),
                scope: scope_of(&s.file),
                file: s.file.clone(),
                line: s.line,
                title: s.title.clone(),
                status: s.status.clone(),
                user_sees: s.user_sees.clone(),
                screens: s.screens.iter().map(|x| resolve_screen(&x.id)).collect(),
                laws: s.laws.iter().map(|x| x.id.clone()).collect(),
                rules: s.rules.iter().map(|r| r.text.clone()).collect(),
                transitions: s.transitions.clone(),
                changed,
                position: positions.get(&s.id).copied(),
            }
        })
        .collect();

    let laws: Vec<LawOut> = model
        .laws
        .iter()
        .map(|l| LawOut {
            id: l.id.clone(),
            scope: scope_of(&l.file),
            file: l.file.clone(),
            line: l.line,
            title: l.title.clone(),
            rules: l.rules.iter().map(|r| r.text.clone()).collect(),
            changed: change.is_block_touched(l),
        })
        .collect();

    let mut scope_set: BTreeSet<String> = BTreeSet::new();
    for s in &states {
        if s.scope != root_scope {
            scope_set.insert(s.scope.clone());
        }
    }
    let scopes: Vec<String> = scope_set.into_iter().collect();

    let screen_count = ws.screens.as_ref().map_or(0, |b| {
        b.frames.keys().filter(|id| !is_board_furniture(id)).count()
    });

    Ok(MapPayload {
        root: ws.config.entry_state.clone(),
        change: change.base,
        scopes,
        foundation: ws.config.foundation_scopes.clone(),
        counts: MapCounts {
            states: states.len(),
            laws: laws.len(),
            screens: screen_count,
        },
        states,
        laws,
        problems,
    })
}

fn asset_kind(filename: &str) -> String {
    let ext = Path::new(filename)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if matches!(
        ext.as_str(),
        "png" | "webp" | "jpg" | "jpeg" | "svg" | "gif"
    ) {
        "image".to_string()
    } else {
        "html".to_string()
    }
}

pub fn serve(
    root: &Path,
    host: &str,
    port: u16,
    open_browser: bool,
    verbose: bool,
) -> Result<(), String> {
    let listener = TcpListener::bind((host, port))
        .map_err(|e| format!("failed to bind http://{host}:{port}: {e}"))?;
    let local_addr = listener
        .local_addr()
        .map_err(|e| format!("failed to read bound address: {e}"))?;
    let url = format!("http://{local_addr}");
    if verbose {
        eprintln!("canontree: serving workspace {} on {url}", root.display());
    }
    println!("CanonTree on {url} (Ctrl-C stops it)");

    if open_browser {
        let _ = open_url(&url);
    }

    let clients: Arc<Mutex<Vec<TcpStream>>> = Arc::new(Mutex::new(Vec::new()));
    spawn_watcher(root.to_path_buf(), Arc::clone(&clients));

    for incoming in listener.incoming() {
        let Ok(stream) = incoming else {
            continue;
        };
        let root_buf = root.to_path_buf();
        let clients_ref = Arc::clone(&clients);
        thread::spawn(move || {
            let _ = handle_conn(stream, &root_buf, clients_ref);
        });
    }
    Ok(())
}

fn open_url(url: &str) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    let cmd = "open";
    #[cfg(not(target_os = "macos"))]
    let cmd = "xdg-open";
    std::process::Command::new(cmd).arg(url).spawn().map(|_| ())
}

fn spawn_watcher(root: PathBuf, clients: Arc<Mutex<Vec<TcpStream>>>) {
    thread::spawn(move || {
        let mut prev = workspace_stamp(&root);
        loop {
            thread::sleep(Duration::from_millis(350));
            let cur = workspace_stamp(&root);
            if cur != prev {
                prev = cur;
                let mut list = clients.lock().unwrap();
                list.retain_mut(|stream| {
                    stream
                        .write_all(b"event: reload\ndata: {}\n\n")
                        .and_then(|_| stream.flush())
                        .is_ok()
                });
            }
        }
    });
}

fn workspace_stamp(root: &Path) -> u128 {
    let mut acc: u128 = 0;
    let mut visit = |p: &Path| {
        if let Ok(meta) = fs::metadata(p)
            && let Ok(m) = meta.modified()
            && let Ok(d) = m.duration_since(SystemTime::UNIX_EPOCH)
        {
            acc = acc.wrapping_add(d.as_nanos()).wrapping_mul(1099511628211);
        }
    };
    visit(&root.join("BUSINESS.md"));
    visit(&root.join("canontree.toml"));
    walk_stamps(&root.join("business"), &mut visit);
    if let Ok(ws) = CanonConfig::load(root)
        && let Some(sb) = ws.screens
    {
        walk_stamps(&root.join(sb.rel_dir), &mut visit);
    }
    acc
}

fn walk_stamps(dir: &Path, visit: &mut dyn FnMut(&Path)) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk_stamps(&p, visit);
        } else {
            visit(&p);
        }
    }
}

fn handle_conn(
    mut stream: TcpStream,
    root: &Path,
    clients: Arc<Mutex<Vec<TcpStream>>>,
) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut first_line = String::new();
    if reader.read_line(&mut first_line)? == 0 {
        return Ok(());
    }
    loop {
        let mut hdr = String::new();
        if reader.read_line(&mut hdr)? == 0 || hdr == "\r\n" || hdr == "\n" {
            break;
        }
    }
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_target = parts.next().unwrap_or("/");
    if method != "GET" && method != "HEAD" {
        return write_response(
            &mut stream,
            405,
            "text/plain; charset=utf-8",
            b"Method not allowed",
        );
    }
    let pathname = raw_target.split('?').next().unwrap_or("/");

    if pathname == "/" {
        return write_response(
            &mut stream,
            200,
            "text/html; charset=utf-8",
            UI_HTML.as_bytes(),
        );
    }
    if pathname == "/api/map" {
        return match CanonConfig::load(root).and_then(|ws| build_map(&ws, false)) {
            Ok(payload) => {
                let body = serde_json::to_vec(&payload).unwrap_or_default();
                write_response(&mut stream, 200, "application/json", &body)
            }
            Err(err) => write_response(
                &mut stream,
                500,
                "text/plain; charset=utf-8",
                err.as_bytes(),
            ),
        };
    }
    if let Some(request) = pathname.strip_prefix("/law-document/") {
        return match law_document(root, request) {
            Some(html) => write_response(
                &mut stream,
                200,
                "text/html; charset=utf-8",
                html.as_bytes(),
            ),
            None => write_response(
                &mut stream,
                404,
                "text/plain; charset=utf-8",
                b"Document or section unavailable",
            ),
        };
    }
    if pathname == "/events" {
        stream.write_all(
            b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nConnection: keep-alive\r\n\r\nevent: hello\ndata: {}\n\n",
        )?;
        stream.flush()?;
        if let Ok(cloned) = stream.try_clone() {
            clients.lock().unwrap().push(cloned);
        }
        return Ok(());
    }

    if let Ok(ws) = CanonConfig::load(root) {
        if let Some(rest) = pathname.strip_prefix("/screens/")
            && let Some(sb) = &ws.screens
        {
            return serve_static(&mut stream, &ws.root.join(&sb.rel_dir), rest);
        }
        if let Some(rest) = pathname.strip_prefix("/system/")
            && let Some(sysb) = &ws.system
        {
            return serve_static(&mut stream, &ws.root.join(&sysb.rel_dir), rest);
        }
    }

    write_response(&mut stream, 404, "text/plain; charset=utf-8", b"Not found")
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(hex_str) = std::str::from_utf8(&bytes[i + 1..i + 3])
            && let Ok(val) = u8::from_str_radix(hex_str, 16)
        {
            out.push(val);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

// Resolve the exact reference from its law, never a caller-supplied filesystem root.
fn law_document(root: &Path, request: &str) -> Option<String> {
    let (id, encoded) = request.split_once('/')?;
    let id = percent_decode(id);
    // The route encodes the whole Markdown destination, which can itself contain % escapes.
    let target = percent_decode(encoded);
    if target.is_empty() || target.chars().any(char::is_whitespace) {
        return None;
    }
    let (path, fragment) = target.split_once('#').unwrap_or((&target, ""));
    let path = percent_decode(path);
    if path.starts_with('/') || path.contains([':', '\\', '?', '\0']) {
        return None;
    }
    let root = root.canonicalize().ok()?;
    let config = CanonConfig::load(&root).ok()?.config;
    let files = source_files(
        &root,
        &config.root_file,
        &config.business_dir,
        &config.ignore_dirs,
    )
    .ok()?;
    let reference = format!("]({target})");
    let law = parse_files(&files, &config.business_dir)
        .laws
        .into_iter()
        .find(|law| {
            law.id == id
                && law.rules.iter().any(|r| {
                    r.text
                        .split('`')
                        .step_by(2)
                        .any(|span| span.contains(&reference))
                })
        })?;
    let mut file = PathBuf::from(law.file);
    if !path.is_empty() {
        file.pop();
        for part in Path::new(&path).components() {
            match part {
                Component::CurDir => {}
                Component::ParentDir if file.pop() => {}
                Component::Normal(name) if !name.to_string_lossy().starts_with('.') => {
                    file.push(name)
                }
                _ => return None,
            }
        }
    }
    let file = root.join(file).canonicalize().ok()?;
    if !file.is_file()
        || file
            .strip_prefix(&root)
            .ok()?
            .iter()
            .any(|name| name.to_string_lossy().starts_with('.'))
    {
        return None;
    }
    match file.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "md" | "markdown" | "txt" | "rs" | "py" | "toml" | "json" => {}
        _ => return None,
    }
    let text = fs::read_to_string(file).ok()?;
    if text.contains('\0') {
        return None;
    }
    let fragment = percent_decode(fragment);
    let mut html = String::from(
        "<!doctype html><meta charset=utf-8><title>CanonTree document</title>\
         <style>body{color-scheme:light dark;background:Canvas;color:CanvasText;margin:2em}\
         pre{white-space:pre-wrap;overflow-wrap:anywhere;line-height:1.55}\
         :target{background:#ffed93;color:#191911;scroll-margin-top:2em}</style><pre>",
    );
    let mut found = fragment.is_empty();
    for (i, line) in text.lines().enumerate() {
        let escaped = line
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        if !found && (fragment == format!("L{}", i + 1) || heading_matches(line, &fragment)) {
            // Fragment IDs come only from the restricted heading alphabet or L<number>.
            html.push_str(&format!("<span id=\"{fragment}\">{escaped}</span>"));
            found = true;
        } else {
            html.push_str(&escaped);
        }
        html.push('\n');
    }
    html.push_str("</pre>");
    found.then_some(html)
}

fn heading_matches(line: &str, fragment: &str) -> bool {
    let Some((hashes, title)) = line.trim().split_once(' ') else {
        return false;
    };
    (1..=6).contains(&hashes.len())
        && hashes.bytes().all(|b| b == b'#')
        && title
            .trim()
            .to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
            .map(|c| if c == ' ' { '-' } else { c })
            .eq(fragment.chars())
}

fn serve_static(stream: &mut TcpStream, base_dir: &Path, raw_rel: &str) -> std::io::Result<()> {
    let decoded = percent_decode(raw_rel);
    let rel = Path::new(&decoded);
    for comp in rel.components() {
        if !matches!(comp, Component::Normal(_)) {
            return write_response(stream, 404, "text/plain; charset=utf-8", b"Not found");
        }
    }
    let Ok(canon_base) = fs::canonicalize(base_dir) else {
        return write_response(stream, 404, "text/plain; charset=utf-8", b"Not found");
    };
    let candidate = canon_base.join(rel);
    let Ok(canon_file) = fs::canonicalize(&candidate) else {
        return write_response(stream, 404, "text/plain; charset=utf-8", b"Not found");
    };
    if !canon_file.starts_with(&canon_base) || !canon_file.is_file() {
        return write_response(stream, 404, "text/plain; charset=utf-8", b"Not found");
    }
    let Ok(bytes) = fs::read(&canon_file) else {
        return write_response(stream, 404, "text/plain; charset=utf-8", b"Not found");
    };
    let mime = match canon_file
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        _ => "application/octet-stream",
    };
    write_response(stream, 200, mime, &bytes)
}

fn write_response(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    body: &[u8],
) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Internal Server Error",
    };
    write!(
        stream,
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(body)?;
    stream.flush()
}
