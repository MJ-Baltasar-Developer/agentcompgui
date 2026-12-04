//! Built-in, versioned prompt sets that testers copy into both agents.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LibPrompt {
    pub no: u32,
    pub title: String,
    pub text: String,
    pub good_result: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PromptSet {
    pub id: String,
    pub name: String,
    pub intro: String,
    pub prompts: Vec<LibPrompt>,
}

#[derive(Deserialize)]
struct File {
    sets: Vec<PromptSet>,
}

/// Parse prompt sets from TOML; prompt numbers must be unique within a set.
pub fn parse(toml: &str) -> Result<Vec<PromptSet>, String> {
    let file: File = toml::from_str(toml).map_err(|e| e.to_string())?;
    for set in &file.sets {
        let mut seen = HashSet::new();
        for p in &set.prompts {
            if !seen.insert(p.no) {
                return Err(format!("set {}: duplicate prompt number {}", set.id, p.no));
            }
        }
    }
    Ok(file.sets)
}

pub fn load_builtin() -> Vec<PromptSet> {
    parse(include_str!("../../prompts.toml")).expect("built-in prompts.toml is valid")
}
