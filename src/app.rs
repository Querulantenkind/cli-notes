use std::process::Command;
use std::path::PathBuf;
use anyhow::Result;
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::{
    backend::Backend,
    Terminal,
};
use tui_input::Input;
use tui_input::backend::crossterm::EventHandler;
use fuzzy_matcher::FuzzyMatcher;
use fuzzy_matcher::skim::SkimMatcherV2;
use crate::note::{Note, NoteManager, TreeNode};
use crate::highlighting::SyntaxHighlighter;
use crate::config::AppState;

pub enum CurrentScreen {
    Main,
    Editing,
    Exiting,
    FolderNameInput,
    NoteNameInput,
    Help,
}

/// Flattened view item for rendering
#[derive(Debug, Clone)]
pub struct FlatItem {
    pub node: TreeNode,
    pub depth: usize,
    pub index: usize, // Index in original tree for navigation
}

pub struct App {
    pub manager: NoteManager,
    pub note_tree: Vec<TreeNode>,
    pub flat_view: Vec<FlatItem>, // Flattened tree for rendering
    pub filtered_flat_view: Vec<usize>, // Indices into flat_view when searching
    pub selected_index: usize, // Index into flat_view or filtered_flat_view
    pub current_screen: CurrentScreen,
    pub should_quit: bool,
    pub search_input: Input,
    pub is_searching: bool,
    pub matcher: SkimMatcherV2,
    pub highlighter: SyntaxHighlighter,
    pub state: AppState,
    pub current_folder_path: Option<PathBuf>,
    // Input dialogs
    pub input_buffer: Input,
    // Split view
    pub split_view_enabled: bool,
    pub left_pane_note: Option<Note>,
    pub right_pane_note: Option<Note>,
    pub active_pane: SplitPane,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SplitPane {
    Left,
    Right,
}

impl App {
    pub fn new() -> Result<Self> {
        let manager = NoteManager::new()?;
        let note_tree = manager.build_note_tree()?;
        let state = AppState::load();
        
        let mut app = Self {
            manager,
            note_tree,
            flat_view: Vec::new(),
            filtered_flat_view: Vec::new(),
            selected_index: 0,
            current_screen: CurrentScreen::Main,
            should_quit: false,
            search_input: Input::default(),
            is_searching: false,
            matcher: SkimMatcherV2::default(),
            highlighter: SyntaxHighlighter::new(),
            state,
            current_folder_path: None,
            input_buffer: Input::default(),
            split_view_enabled: false,
            left_pane_note: None,
            right_pane_note: None,
            active_pane: SplitPane::Left,
        };

        app.rebuild_flat_view();
        Ok(app)
    }

    /// Rebuild flat_view from note_tree considering expansion state
    fn rebuild_flat_view(&mut self) {
        self.flat_view.clear();
        self.flatten_tree(&self.note_tree.clone(), 0, &mut 0);
        
        // Initialize filtered view to show all items
        self.filtered_flat_view = (0..self.flat_view.len()).collect();
        
        // Ensure selection is valid
        if self.selected_index >= self.flat_view.len() {
            self.selected_index = self.flat_view.len().saturating_sub(1);
        }
    }

    fn flatten_tree(&mut self, nodes: &[TreeNode], depth: usize, counter: &mut usize) {
        for node in nodes {
            let current_index = *counter;
            *counter += 1;

            self.flat_view.push(FlatItem {
                node: node.clone(),
                depth,
                index: current_index,
            });

            // If it's an expanded folder, recursively add its children
            if let TreeNode::Folder { path, children, .. } = node {
                if self.state.is_expanded(path) {
                    self.flatten_tree(children, depth + 1, counter);
                }
            }
        }
    }

    pub fn run<B: Backend>(&mut self, terminal: &mut Terminal<B>) -> Result<()> {
        loop {
            terminal.draw(|f| crate::ui::ui(f, self))?;

            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    match self.current_screen {
                        CurrentScreen::FolderNameInput => {
                            match key.code {
                                KeyCode::Enter => {
                                    let folder_name = self.input_buffer.value().to_string();
                                    if !folder_name.is_empty() {
                                        let parent = self.current_folder_path.as_ref().map(|p| p.as_path());
                                        if let Ok(_) = self.manager.create_folder(&folder_name, parent) {
                                            self.refresh_tree();
                                        }
                                    }
                                    self.input_buffer.reset();
                                    self.current_screen = CurrentScreen::Main;
                                }
                                KeyCode::Esc => {
                                    self.input_buffer.reset();
                                    self.current_screen = CurrentScreen::Main;
                                }
                                _ => {
                                    self.input_buffer.handle_event(&Event::Key(key));
                                }
                            }
                        }
                        CurrentScreen::NoteNameInput => {
                            match key.code {
                                KeyCode::Enter => {
                                    let note_name = self.input_buffer.value().to_string();
                                    if !note_name.is_empty() {
                                        let parent = self.current_folder_path.as_ref().map(|p| p.as_path());
                                        if let Ok(path) = self.manager.create_note(&note_name, parent) {
                                            self.refresh_tree();
                                            // Optionally open in editor
                                            let _ = self.open_editor(terminal, &path);
                                        }
                                    }
                                    self.input_buffer.reset();
                                    self.current_screen = CurrentScreen::Main;
                                }
                                KeyCode::Esc => {
                                    self.input_buffer.reset();
                                    self.current_screen = CurrentScreen::Main;
                                }
                                _ => {
                                    self.input_buffer.handle_event(&Event::Key(key));
                                }
                            }
                        }
                        CurrentScreen::Help => {
                            // Any key exits help
                            self.current_screen = CurrentScreen::Main;
                        }
                        _ => {
                            if self.is_searching {
                                match key.code {
                                    KeyCode::Enter => {
                                        self.is_searching = false;
                                    }
                                    KeyCode::Esc => {
                                        self.is_searching = false;
                                        self.search_input.reset();
                                        self.update_search();
                                    }
                                    _ => {
                                        self.search_input.handle_event(&Event::Key(key));
                                        self.update_search();
                                    }
                                }
                            } else {
                                match key.code {
                                    KeyCode::Char('q') => {
                                        self.should_quit = true;
                                    }
                                    KeyCode::Char('?') => {
                                        self.current_screen = CurrentScreen::Help;
                                    }
                                    KeyCode::Char('j') | KeyCode::Down => {
                                        self.next_item();
                                    }
                                    KeyCode::Char('k') | KeyCode::Up => {
                                        self.previous_item();
                                    }
                                    KeyCode::Char('p') => {
                                        self.toggle_pin();
                                    }
                                    KeyCode::Char('n') => {
                                        self.current_screen = CurrentScreen::NoteNameInput;
                                        self.input_buffer.reset();
                                    }
                                    KeyCode::Char('N') => {
                                        self.current_screen = CurrentScreen::FolderNameInput;
                                        self.input_buffer.reset();
                                    }
                                    KeyCode::Char('s') => {
                                        self.toggle_split_view();
                                    }
                                    KeyCode::Tab if self.split_view_enabled => {
                                        self.switch_active_pane();
                                    }
                                    KeyCode::Enter => {
                                        self.handle_enter_key(terminal)?;
                                    }
                                    KeyCode::Char('e') => {
                                        self.open_editor_on_selection(terminal)?;
                                    }
                                    KeyCode::Backspace => {
                                        self.go_to_parent_folder();
                                    }
                                    KeyCode::Char('/') => {
                                        self.is_searching = true;
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                }
            }

            if self.should_quit {
                return Ok(());
            }
        }
    }

    fn update_search(&mut self) {
        let query = self.search_input.value();
        
        if query.is_empty() {
            // Show all items in hierarchical view
            self.filtered_flat_view = (0..self.flat_view.len()).collect();
        } else {
            // Flat search: find all matching notes regardless of folder expansion
            let mut all_notes = Vec::new();
            self.collect_all_notes(&self.note_tree, &mut all_notes);

            let mut matches: Vec<(usize, i64)> = all_notes.iter().enumerate()
                .filter_map(|(idx, (note, _relative_path))| {
                    self.matcher.fuzzy_match(&note.metadata.title, query)
                        .map(|score| (idx, score))
                })
                .collect();

            matches.sort_by(|a, b| b.1.cmp(&a.1));
            
            // Rebuild flat_view with only matching notes
            self.flat_view.clear();
            for (idx, _) in matches {
                let (note, relative_path) = &all_notes[idx];
                self.flat_view.push(FlatItem {
                    node: TreeNode::Note {
                        note: note.clone(),
                        relative_path: relative_path.clone(),
                    },
                    depth: 0,
                    index: idx,
                });
            }
            self.filtered_flat_view = (0..self.flat_view.len()).collect();
        }
        
        // Reset selection to top
        self.selected_index = 0;
    }

    fn collect_all_notes(&self, nodes: &[TreeNode], output: &mut Vec<(Note, PathBuf)>) {
        for node in nodes {
            match node {
                TreeNode::Note { note, relative_path } => {
                    output.push((note.clone(), relative_path.clone()));
                }
                TreeNode::Folder { children, .. } => {
                    self.collect_all_notes(children, output);
                }
            }
        }
    }

    fn next_item(&mut self) {
        let len = if self.is_searching {
            self.filtered_flat_view.len()
        } else {
            self.flat_view.len()
        };
        
        if len > 0 {
            self.selected_index = (self.selected_index + 1) % len;
        }
    }

    fn previous_item(&mut self) {
        let len = if self.is_searching {
            self.filtered_flat_view.len()
        } else {
            self.flat_view.len()
        };
        
        if len > 0 {
            if self.selected_index > 0 {
                self.selected_index -= 1;
            } else {
                self.selected_index = len - 1;
            }
        }
    }



    fn get_selected_item(&self) -> Option<&FlatItem> {
        if self.is_searching {
            self.filtered_flat_view.get(self.selected_index)
                .and_then(|&idx| self.flat_view.get(idx))
        } else {
            self.flat_view.get(self.selected_index)
        }
    }

    fn get_selected_note(&self) -> Option<&Note> {
        self.get_selected_item().and_then(|item| {
            match &item.node {
                TreeNode::Note { note, .. } => Some(note),
                _ => None,
            }
        })
    }

    fn toggle_pin(&mut self) {
        if let Some(item) = self.get_selected_item() {
            if let TreeNode::Note { note, .. } = &item.node {
                let mut note_clone = note.clone();
                if let Ok(_) = self.manager.toggle_pin(&mut note_clone) {
                    self.refresh_tree();
                }
            }
        }
    }

    fn refresh_tree(&mut self) {
        if let Ok(tree) = self.manager.build_note_tree() {
            self.note_tree = tree;
            if self.is_searching {
                self.update_search();
            } else {
                self.rebuild_flat_view();
            }
        }
    }

    fn go_to_parent_folder(&mut self) {
        if let Some(current) = &self.current_folder_path {
            self.current_folder_path = current.parent().map(|p| p.to_path_buf());
        }
    }

    fn open_editor_on_selection<B: Backend>(&mut self, terminal: &mut Terminal<B>) -> Result<()> {
        if let Some(note) = self.get_selected_note() {
            let path = note.path.clone();
            self.open_editor(terminal, &path)?;
        }
        Ok(())
    }

    fn open_editor<B: Backend>(&mut self, terminal: &mut Terminal<B>, path: &PathBuf) -> Result<()> {
        // Suspend TUI
        crossterm::terminal::disable_raw_mode()?;
        crossterm::execute!(std::io::stdout(), crossterm::terminal::LeaveAlternateScreen)?;

        // Determine editor
        let editor = if which::which("micro").is_ok() {
            "micro".to_string()
        } else {
            std::env::var("EDITOR").unwrap_or_else(|_| "nano".to_string())
        };
        
        // Run editor
        let mut command = Command::new(&editor);
        command.arg(path);
        let _ = command.status();

        // Restore TUI
        crossterm::terminal::enable_raw_mode()?;
        crossterm::execute!(std::io::stdout(), crossterm::terminal::EnterAlternateScreen)?;
        terminal.clear()?;
        
        // Reload notes
        self.refresh_tree();
        
        Ok(())
    }

    pub fn get_breadcrumbs(&self) -> Vec<String> {
        let mut parts = vec!["📝 Notizen".to_string()];
        
        if let Some(path) = &self.current_folder_path {
            if let Ok(relative) = path.strip_prefix(&self.manager.root_dir) {
                for component in relative.components() {
                    if let Some(name) = component.as_os_str().to_str() {
                        parts.push(name.to_string());
                    }
                }
            }
        }
        
        parts
    }

    fn toggle_split_view(&mut self) {
        if self.split_view_enabled {
            // Disable split view
            self.split_view_enabled = false;
            self.left_pane_note = None;
            self.right_pane_note = None;
        } else {
            // Enable split view and load selected note
            let note_clone = self.get_selected_note().cloned();
            if let Some(note) = note_clone {
                self.split_view_enabled = true;
                self.left_pane_note = Some(note);
                self.active_pane = SplitPane::Left;
            }
        }
    }

    fn switch_active_pane(&mut self) {
        if self.split_view_enabled {
            self.active_pane = match self.active_pane {
                SplitPane::Left => SplitPane::Right,
                SplitPane::Right => SplitPane::Left,
            };
        }
    }

    fn handle_enter_key<B: Backend>(&mut self, terminal: &mut Terminal<B>) -> Result<()> {
        if let Some(item) = self.get_selected_item() {
            match &item.node {
                TreeNode::Folder { path, .. } => {
                    // Toggle folder expansion
                    self.state.toggle_folder(path.clone());
                    let _ = self.state.save();
                    self.rebuild_flat_view();
                }
                TreeNode::Note { note, .. } => {
                    // If split view is enabled, load into active pane
                    if self.split_view_enabled {
                        match self.active_pane {
                            SplitPane::Left => {
                                self.left_pane_note = Some(note.clone());
                            }
                            SplitPane::Right => {
                                self.right_pane_note = Some(note.clone());
                            }
                        }
                    } else {
                        // Open editor
                        self.open_editor_on_selection(terminal)?;
                    }
                }
            }
        }
        Ok(())
    }
}
