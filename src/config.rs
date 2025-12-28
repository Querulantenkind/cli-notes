use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

/// Application state that persists between sessions
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppState {
    /// Set of folder paths that are currently expanded in the UI
    #[serde(default)]
    pub expanded_folders: HashSet<PathBuf>,
}

impl AppState {
    /// Load application state from config file
    /// Returns default state if file doesn't exist or can't be parsed
    pub fn load() -> Self {
        match Self::load_inner() {
            Ok(state) => state,
            Err(e) => {
                eprintln!("Warning: Could not load state: {}. Using defaults.", e);
                Self::default()
            }
        }
    }

    fn load_inner() -> Result<Self> {
        let path = Self::state_file_path()?;
        
        if !path.exists() {
            return Ok(Self::default());
        }

        let contents = fs::read_to_string(&path)
            .with_context(|| format!("Failed to read state file: {}", path.display()))?;
        
        let state: AppState = serde_json::from_str(&contents)
            .with_context(|| "Failed to parse state file")?;
        
        Ok(state)
    }

    /// Save application state to config file
    pub fn save(&self) -> Result<()> {
        let path = Self::state_file_path()?;
        
        // Ensure parent directory exists
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create config directory: {}", parent.display()))?;
        }

        let contents = serde_json::to_string_pretty(self)
            .with_context(|| "Failed to serialize state")?;
        
        fs::write(&path, contents)
            .with_context(|| format!("Failed to write state file: {}", path.display()))?;
        
        Ok(())
    }

    /// Get the path to the state file
    fn state_file_path() -> Result<PathBuf> {
        let config_dir = dirs::config_dir()
            .or_else(|| dirs::home_dir().map(|h| h.join(".config")))
            .context("Could not determine config directory")?;
        
        Ok(config_dir.join("cli-notes").join("state.json"))
    }

    /// Toggle expansion state of a folder
    pub fn toggle_folder(&mut self, path: PathBuf) -> bool {
        if self.expanded_folders.contains(&path) {
            self.expanded_folders.remove(&path);
            false // now collapsed
        } else {
            self.expanded_folders.insert(path);
            true // now expanded
        }
    }

    /// Check if a folder is expanded
    pub fn is_expanded(&self, path: &PathBuf) -> bool {
        self.expanded_folders.contains(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_toggle_folder() {
        let mut state = AppState::default();
        let path = PathBuf::from("/test/folder");

        // First toggle should expand
        assert!(state.toggle_folder(path.clone()));
        assert!(state.is_expanded(&path));

        // Second toggle should collapse
        assert!(!state.toggle_folder(path.clone()));
        assert!(!state.is_expanded(&path));
    }

    #[test]
    fn test_serialization() {
        let mut state = AppState::default();
        state.expanded_folders.insert(PathBuf::from("/folder1"));
        state.expanded_folders.insert(PathBuf::from("/folder2"));

        let json = serde_json::to_string(&state).unwrap();
        let deserialized: AppState = serde_json::from_str(&json).unwrap();

        assert_eq!(state.expanded_folders, deserialized.expanded_folders);
    }
}
