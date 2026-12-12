use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CanonConfig {
    pub root_file: String,
    pub business_dir: String,
    pub entry_state: String,
    pub screens_dir: Option<String>,
    pub system_dir: Option<String>,
    pub ignore_dirs: Vec<String>,
    pub foundation_scopes: Vec<String>,
    pub git_repos: Vec<String>,
}

impl Default for CanonConfig {
    fn default() -> Self {
        Self {
            root_file: "BUSINESS.md".to_string(),
            business_dir: "business".to_string(),
            entry_state: "app.launch".to_string(),
            screens_dir: None,
            system_dir: None,
            ignore_dirs: vec!["examples".to_string()],
            foundation_scopes: vec![
                "ledger".to_string(),
                "design".to_string(),
                "core".to_string(),
            ],
            git_repos: vec![".".to_string()],
        }
    }
}

#[derive(Debug, Clone)]
pub struct ResolvedBoard {
    pub rel_dir: String,
    /// frame_id -> relative filename inside `rel_dir` (e.g. "home.html" or "login.png")
    pub frames: BTreeMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct ResolvedWorkspace {
    pub root: PathBuf,
    pub config: CanonConfig,
    pub screens: Option<ResolvedBoard>,
    pub system: Option<ResolvedBoard>,
}

impl CanonConfig {
    pub fn load(root: &Path) -> Result<ResolvedWorkspace, String> {
        let cfg_path = root.join("canontree.toml");
        let config: CanonConfig = if cfg_path.is_file() {
            let raw = fs::read_to_string(&cfg_path)
                .map_err(|e| format!("failed to read {}: {e}", cfg_path.display()))?;
            toml::from_str(&raw)
                .map_err(|e| format!("invalid canontree.toml in {}: {e}", cfg_path.display()))?
        } else {
            Self::default()
        };

        let screens_rel = config
            .screens_dir
            .clone()
            .or_else(|| auto_detect_board(root, &["screens", "design/screens"], "screens"));
        let system_rel = config
            .system_dir
            .clone()
            .or_else(|| auto_detect_board(root, &["design/system"], "system"));

        let screens = screens_rel.and_then(|rel| load_board(root, &rel));
        let system = system_rel.and_then(|rel| load_board(root, &rel));

        Ok(ResolvedWorkspace {
            root: root.to_path_buf(),
            config,
            screens,
            system,
        })
    }
}

fn auto_detect_board(root: &Path, direct_candidates: &[&str], leaf_name: &str) -> Option<String> {
    for c in direct_candidates {
        if root.join(c).is_dir() {
            return Some((*c).to_string());
        }
    }
    let design = root.join("design");
    if let Ok(entries) = fs::read_dir(&design) {
        let mut dirs: Vec<String> = entries
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                if p.is_dir() && p.join(leaf_name).is_dir() {
                    Some(format!(
                        "design/{}/{leaf_name}",
                        e.file_name().to_string_lossy()
                    ))
                } else {
                    None
                }
            })
            .collect();
        dirs.sort();
        if let Some(last) = dirs.pop() {
            return Some(last);
        }
    }
    None
}

#[derive(Deserialize)]
struct FramesManifest {
    frames: Vec<FrameEntry>,
}

#[derive(Deserialize)]
struct FrameEntry {
    id: String,
    file: Option<String>,
}

pub fn load_board(root: &Path, rel_dir: &str) -> Option<ResolvedBoard> {
    let dir = root.join(rel_dir);
    if !dir.is_dir() {
        return None;
    }
    let manifest_path = dir.join("frames.json");
    let mut frames = BTreeMap::new();
    if manifest_path.is_file() {
        if let Ok(raw) = fs::read_to_string(&manifest_path)
            && let Ok(parsed) = serde_json::from_str::<FramesManifest>(&raw)
        {
            for f in parsed.frames {
                let file = f.file.unwrap_or_else(|| format!("{}.html", f.id));
                frames.insert(f.id, file);
            }
        }
        return Some(ResolvedBoard {
            rel_dir: rel_dir.to_string(),
            frames,
        });
    }

    // Plain folder mode: index *.png, *.webp, *.jpg, *.jpeg, *.svg, *.html by stem!
    if let Ok(entries) = fs::read_dir(&dir) {
        let mut names: Vec<String> = entries
            .flatten()
            .filter_map(|e| {
                if e.path().is_file() {
                    Some(e.file_name().to_string_lossy().to_string())
                } else {
                    None
                }
            })
            .collect();
        names.sort();
        for name in names {
            let p = Path::new(&name);
            let Some(ext) = p.extension().and_then(|s| s.to_str()) else {
                continue;
            };
            let ext_low = ext.to_ascii_lowercase();
            if matches!(
                ext_low.as_str(),
                "html" | "png" | "webp" | "jpg" | "jpeg" | "svg"
            ) && let Some(stem) = p.file_stem().and_then(|s| s.to_str())
            {
                frames.entry(stem.to_string()).or_insert(name);
            }
        }
    }
    Some(ResolvedBoard {
        rel_dir: rel_dir.to_string(),
        frames,
    })
}
