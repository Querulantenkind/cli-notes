use std::fs;
use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};
use gray_matter::Matter;
use gray_matter::engine::YAML;
use anyhow::Result;
use chrono::Local;
use directories::UserDirs;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct NoteMetadata {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub created: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Note {
    pub path: PathBuf,
    pub metadata: NoteMetadata,
    pub content: String,
}

pub struct NoteManager {
    pub root_dir: PathBuf,
}

impl NoteManager {
    pub fn new() -> Result<Self> {
        let root_dir = if let Some(user_dirs) = UserDirs::new() {
            match user_dirs.document_dir() {
                Some(path) => path.join("notes"),
                None => dirs::home_dir().unwrap_or_else(|| PathBuf::from(".")).join("documents").join("notes"),
            }
        } else {
            dirs::home_dir().unwrap_or_else(|| PathBuf::from(".")).join("documents").join("notes")
        };

        if !root_dir.exists() {
            fs::create_dir_all(&root_dir)?;
        }

        Ok(Self { root_dir })
    }

    pub fn list_notes(&self) -> Result<Vec<Note>> {
        let mut notes = Vec::new();
        
        if !self.root_dir.exists() {
            return Ok(notes);
        }

        for entry in fs::read_dir(&self.root_dir)? {
            let entry = entry?;
            let path = entry.path();
            
            if path.extension().and_then(|s| s.to_str()) == Some("md") {
                if let Ok(note) = self.load_note(&path) {
                    notes.push(note);
                }
            }
        }

        // Sort: Pinned first, then by title
        notes.sort_by(|a, b| {
            if a.metadata.pinned != b.metadata.pinned {
                b.metadata.pinned.cmp(&a.metadata.pinned)
            } else {
                a.metadata.title.cmp(&b.metadata.title)
            }
        });

        Ok(notes)
    }

    pub fn load_note(&self, path: &Path) -> Result<Note> {
        let content = fs::read_to_string(path)?;
        let matter = Matter::<YAML>::new();
        let result = matter.parse(&content);

        let metadata: NoteMetadata = result.data.map(|d| d.deserialize()).unwrap_or(Ok(NoteMetadata {
            title: path.file_stem().unwrap().to_string_lossy().to_string(),
            tags: vec![],
            pinned: false,
            created: None,
        }))?;

        // If title is empty in metadata, use filename
        let mut final_metadata = metadata;
        if final_metadata.title.is_empty() {
            final_metadata.title = path.file_stem().unwrap().to_string_lossy().to_string();
        }

        Ok(Note {
            path: path.to_path_buf(),
            metadata: final_metadata,
            content: result.content,
        })
    }

    pub fn create_note(&self, filename: &str) -> Result<PathBuf> {
        let path = self.root_dir.join(filename).with_extension("md");
        if path.exists() {
            return Ok(path);
        }

        let metadata = NoteMetadata {
            title: filename.to_string(),
            tags: vec![],
            pinned: false,
            created: Some(Local::now().to_rfc3339()),
        };

        let yaml = serde_yaml::to_string(&metadata)?;
        let content = format!("---\n{}---\n\n# {}", yaml, filename);
        
        fs::write(&path, content)?;
        Ok(path)
    }
    
    pub fn toggle_pin(&self, note: &mut Note) -> Result<()> {
        note.metadata.pinned = !note.metadata.pinned;
        self.save_note(note)
    }

    pub fn save_note(&self, note: &Note) -> Result<()> {
        let yaml = serde_yaml::to_string(&note.metadata)?;
        let content = format!("---\n{}---\n{}", yaml, note.content);
        fs::write(&note.path, content)?;
        Ok(())
    }
}
