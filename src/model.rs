use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const VIRTUAL_SCREENS: &[&str] = &["system", "api", "worker", "event", "cli"];

pub fn is_virtual_screen(id: &str) -> bool {
    VIRTUAL_SCREENS.contains(&id)
}

pub fn is_board_furniture(id: &str) -> bool {
    id.starts_with("label-") || id.starts_with("divider-") || id.ends_with("-notes")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OwnedPath {
    pub path: String,
    pub line: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrontMatter {
    pub scope: Option<String>,
    pub service: Option<String>,
    pub owns: Vec<OwnedPath>,
    pub line: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefToken {
    pub id: String,
    pub line: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuleLine {
    pub text: String,
    pub line: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transition {
    pub trigger: String,
    pub guard: String,
    pub target: String,
    pub effect: String,
    #[serde(skip_serializing)]
    pub line: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BlockKind {
    State,
    Law,
}

#[derive(Debug, Clone)]
pub struct ParsedBlock {
    pub kind: BlockKind,
    pub id: String,
    pub file: String,
    pub line: usize,
    pub end: usize,
    pub title: String,
    pub status: String,
    pub screens: Vec<RefToken>,
    pub laws: Vec<RefToken>,
    pub user_sees: String,
    pub rules: Vec<RuleLine>,
    pub transitions: Vec<Transition>,
    pub fields: BTreeMap<String, usize>,
}

#[derive(Debug, Clone)]
pub struct ParsedFile {
    pub path: String,
    pub dir_scope: Option<String>,
    pub meta: Option<FrontMatter>,
    pub blocks: Vec<ParsedBlock>,
}

#[derive(Debug, Clone, Default)]
pub struct ParsedModel {
    pub files: Vec<ParsedFile>,
    pub states: Vec<ParsedBlock>,
    pub laws: Vec<ParsedBlock>,
    pub problems: Vec<Problem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Problem {
    pub file: String,
    pub line: usize,
    pub rule: u8,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScreenAsset {
    pub id: String,
    pub board: Option<String>,
    pub file: Option<String>,
    pub kind: String, // "html" | "image" | "virtual"
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct NodePosition {
    pub layer: usize,
    pub row: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StateOut {
    pub id: String,
    pub scope: String,
    pub file: String,
    pub line: usize,
    pub title: String,
    pub status: String,
    #[serde(rename = "userSees")]
    pub user_sees: String,
    pub screens: Vec<ScreenAsset>,
    pub laws: Vec<String>,
    pub rules: Vec<String>,
    pub transitions: Vec<Transition>,
    pub changed: bool,
    pub position: Option<NodePosition>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LawOut {
    pub id: String,
    pub scope: String,
    pub file: String,
    pub line: usize,
    pub title: String,
    pub rules: Vec<String>,
    pub changed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapCounts {
    pub states: usize,
    pub laws: usize,
    pub screens: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapPayload {
    pub root: String,
    pub change: String,
    pub scopes: Vec<String>,
    pub foundation: Vec<String>,
    pub counts: MapCounts,
    pub states: Vec<StateOut>,
    pub laws: Vec<LawOut>,
    pub problems: Vec<Problem>,
}
