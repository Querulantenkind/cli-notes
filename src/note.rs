use std::fs;
use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};
use gray_matter::Matter;
use gray_matter::engine::YAML;
use anyhow::{Context, Result};
use chrono::Local;
use directories::UserDirs;

/// Represents a node in the hierarchical note tree
#[derive(Debug, Clone)]
pub enum TreeNode {
    Folder {
        path: PathBuf,
        name: String,
        children: Vec<TreeNode>,
    },
    Note {
        note: Note,
        relative_path: PathBuf,
    },
}

impl TreeNode {
    pub fn name(&self) -> String {
        match self {
            TreeNode::Folder { name, .. } => name.clone(),
            TreeNode::Note { note, .. } => note.metadata.title.clone(),
        }
    }

    pub fn is_folder(&self) -> bool {
        matches!(self, TreeNode::Folder { .. })
    }

    pub fn is_pinned(&self) -> bool {
        match self {
            TreeNode::Folder { .. } => false,
            TreeNode::Note { note, .. } => note.metadata.pinned,
        }
    }

    pub fn path(&self) -> &PathBuf {
        match self {
            TreeNode::Folder { path, .. } => path,
            TreeNode::Note { note, .. } => &note.path,
        }
    }

    pub fn relative_path(&self) -> Option<&PathBuf> {
        match self {
            TreeNode::Note { relative_path, .. } => Some(relative_path),
            _ => None,
        }
    }

    pub fn children(&self) -> Option<&Vec<TreeNode>> {
        match self {
            TreeNode::Folder { children, .. } => Some(children),
            _ => None,
        }
    }

    pub fn children_mut(&mut self) -> Option<&mut Vec<TreeNode>> {
        match self {
            TreeNode::Folder { children, .. } => Some(children),
            _ => None,
        }
    }
}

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

    /// Build a hierarchical tree of folders and notes
    pub fn build_note_tree(&self) -> Result<Vec<TreeNode>> {
        if !self.root_dir.exists() {
            return Ok(Vec::new());
        }

        self.build_tree_recursive(&self.root_dir, &self.root_dir)
    }

    fn build_tree_recursive(&self, dir: &Path, root: &Path) -> Result<Vec<TreeNode>> {
        let mut nodes = Vec::new();
        let mut folders = Vec::new();
        let mut notes = Vec::new();

        for entry in fs::read_dir(dir)
            .with_context(|| format!("Failed to read directory: {}", dir.display()))? 
        {
            let entry = entry?;
            let path = entry.path();
            let metadata = fs::metadata(&path)?;

            if metadata.is_dir() {
                // Recursively process subdirectories
                let name = path.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("Unknown")
                    .to_string();
                
                let children = self.build_tree_recursive(&path, root)?;
                
                folders.push(TreeNode::Folder {
                    path: path.clone(),
                    name,
                    children,
                });
            } else if path.extension().and_then(|s| s.to_str()) == Some("md") {
                // Load note
                if let Ok(note) = self.load_note(&path) {
                    let relative_path = path.strip_prefix(root)
                        .unwrap_or(&path)
                        .to_path_buf();
                    
                    notes.push(TreeNode::Note {
                        note,
                        relative_path,
                    });
                }
            }
        }

        // Sort folders alphabetically
        folders.sort_by(|a, b| a.name().cmp(&b.name()));

        // Sort notes: pinned first, then alphabetically
        notes.sort_by(|a, b| {
            if a.is_pinned() != b.is_pinned() {
                b.is_pinned().cmp(&a.is_pinned())
            } else {
                a.name().cmp(&b.name())
            }
        });

        // Combine: folders first, then notes
        nodes.extend(folders);
        nodes.extend(notes);

        Ok(nodes)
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

    pub fn create_note(&self, filename: &str, parent_path: Option<&Path>) -> Result<PathBuf> {
        let base_dir = parent_path.unwrap_or(&self.root_dir);
        let path = base_dir.join(filename).with_extension("md");
        
        if path.exists() {
            return Ok(path);
        }

        // Ensure parent directory exists
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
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

    pub fn create_folder(&self, name: &str, parent_path: Option<&Path>) -> Result<PathBuf> {
        let base_dir = parent_path.unwrap_or(&self.root_dir);
        let path = base_dir.join(name);
        
        if !path.exists() {
            fs::create_dir_all(&path)
                .with_context(|| format!("Failed to create folder: {}", path.display()))?;
        }
        
        Ok(path)
    }

    pub fn move_note(&self, note_path: &Path, target_folder: &Path) -> Result<PathBuf> {
        if !target_folder.is_dir() {
            anyhow::bail!("Target must be a directory");
        }

        let filename = note_path.file_name()
            .context("Invalid note path")?;
        
        let new_path = target_folder.join(filename);
        
        fs::rename(note_path, &new_path)
            .with_context(|| format!("Failed to move note to {}", new_path.display()))?;
        
        Ok(new_path)
    }

    pub fn delete_folder(&self, path: &Path) -> Result<()> {
        if !path.is_dir() {
            anyhow::bail!("Path is not a directory");
        }

        // Check if folder is empty
        let is_empty = fs::read_dir(path)?.next().is_none();
        
        if !is_empty {
            anyhow::bail!("Cannot delete non-empty folder");
        }

        fs::remove_dir(path)
            .with_context(|| format!("Failed to delete folder: {}", path.display()))?;
        
        Ok(())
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
