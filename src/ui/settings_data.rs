//! UI-free part of the Settings window: an editable draft and its validation.

use super::runs_tab::parse_cell;
use crate::core::store::Settings;

/// Text fields as the tester types them; turned into `Settings` on Save.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsDraft {
    pub tester: String,
    pub claude_context_window: String,
    pub google_context_window_fallback: String,
    pub google_extra_ids: Vec<String>,
    pub dark_mode: bool,
}

impl SettingsDraft {
    pub fn from_settings(s: &Settings) -> SettingsDraft {
        SettingsDraft {
            tester: s.tester.clone(),
            claude_context_window: s.claude_context_window.to_string(),
            google_context_window_fallback: s.google_context_window_fallback.to_string(),
            google_extra_ids: s.google_extra_ids.clone(),
            dark_mode: s.dark_mode,
        }
    }

    pub fn remove_extra_id(&mut self, i: usize) {
        if i < self.google_extra_ids.len() {
            self.google_extra_ids.remove(i);
        }
    }

    /// Valid settings, or a message naming the bad field. Windows must be whole numbers above 0.
    pub fn to_settings(&self) -> Result<Settings, String> {
        let window = |name: &str, v: &str| match parse_cell(v) {
            Some(n) if n > 0 => Ok(n),
            _ => Err(format!("{name} must be a whole number above 0 (got \"{}\").", v.trim())),
        };
        Ok(Settings {
            tester: self.tester.trim().to_string(),
            claude_context_window: window("Claude context window", &self.claude_context_window)?,
            google_context_window_fallback: window(
                "Google context window fallback",
                &self.google_context_window_fallback,
            )?,
            google_extra_ids: self.google_extra_ids.clone(),
            dark_mode: self.dark_mode,
        })
    }
}
