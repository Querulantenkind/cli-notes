use std::process::Command;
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
use crate::note::{Note, NoteManager};
use crate::highlighting::SyntaxHighlighter;

pub enum CurrentScreen {
    Main,
    Editing,
    Exiting,
}

pub struct App {
    pub manager: NoteManager,
    pub notes: Vec<Note>,
    pub filtered_notes: Vec<usize>, // Indices into self.notes
    pub selected_note_index: usize, // Index into filtered_notes
    pub current_screen: CurrentScreen,
    pub should_quit: bool,
    pub search_input: Input,
    pub is_searching: bool,
    pub matcher: SkimMatcherV2,
    pub highlighter: SyntaxHighlighter,
}

impl App {
    pub fn new() -> Result<Self> {
        let manager = NoteManager::new()?;
        let notes = manager.list_notes()?;
        let filtered_notes = (0..notes.len()).collect();
        
        Ok(Self {
            manager,
            notes,
            filtered_notes,
            selected_note_index: 0,
            current_screen: CurrentScreen::Main,
            should_quit: false,
            search_input: Input::default(),
            is_searching: false,
            matcher: SkimMatcherV2::default(),
            highlighter: SyntaxHighlighter::new(),
        })
    }

    pub fn run<B: Backend>(&mut self, terminal: &mut Terminal<B>) -> Result<()> {
        loop {
            terminal.draw(|f| crate::ui::ui(f, self))?;

            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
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
                            KeyCode::Char('j') | KeyCode::Down => {
                                self.next_note();
                            }
                            KeyCode::Char('k') | KeyCode::Up => {
                                self.previous_note();
                            }
                            KeyCode::Char('p') => {
                                self.toggle_pin();
                            }
                            KeyCode::Char('n') => {
                                // TODO: New note dialog
                                // For now just create a new note with timestamp
                                let name = format!("Note_{}", chrono::Local::now().format("%Y%m%d_%H%M%S"));
                                if let Ok(_) = self.manager.create_note(&name) {
                                    self.refresh_notes();
                                }
                            }
                            KeyCode::Enter | KeyCode::Char('e') => {
                                self.open_editor(terminal)?;
                            }
                            KeyCode::Char('/') => {
                                self.is_searching = true;
                            }
                            _ => {}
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
            self.filtered_notes = (0..self.notes.len()).collect();
        } else {
            let mut matches: Vec<(usize, i64)> = self.notes.iter().enumerate()
                .filter_map(|(idx, note)| {
                    self.matcher.fuzzy_match(&note.metadata.title, query)
                        .map(|score| (idx, score))
                })
                .collect();

            matches.sort_by(|a, b| b.1.cmp(&a.1));
            self.filtered_notes = matches.into_iter().map(|(idx, _)| idx).collect();
        }
        
        // Reset selection to top
        self.selected_note_index = 0;
    }

    fn next_note(&mut self) {
        if !self.filtered_notes.is_empty() {
            self.selected_note_index = (self.selected_note_index + 1) % self.filtered_notes.len();
        }
    }

    fn previous_note(&mut self) {
        if !self.filtered_notes.is_empty() {
            if self.selected_note_index > 0 {
                self.selected_note_index -= 1;
            } else {
                self.selected_note_index = self.filtered_notes.len() - 1;
            }
        }
    }

    fn toggle_pin(&mut self) {
        if let Some(&real_index) = self.filtered_notes.get(self.selected_note_index) {
            if let Some(note) = self.notes.get_mut(real_index) {
                if let Ok(_) = self.manager.toggle_pin(note) {
                    self.refresh_notes();
                }
            }
        }
    }

    fn refresh_notes(&mut self) {
        if let Ok(notes) = self.manager.list_notes() {
            self.notes = notes;
            // Re-apply search
            self.update_search();
        }
    }

    fn open_editor<B: Backend>(&mut self, terminal: &mut Terminal<B>) -> Result<()> {
        if let Some(&real_index) = self.filtered_notes.get(self.selected_note_index) {
            if let Some(note) = self.notes.get(real_index) {
                let path = &note.path;
            
            // Suspend TUI
            // We don't need to explicitly suspend if we just run command, 
            // but for proper terminal handling we should leave alternate screen.
            // However, crossterm/ratatui usually handles this if we just run command 
            // but it might mess up if we don't restore properly.
            // Best practice:
            // 1. Leave alternate screen? No, just clear or let editor take over.
            // Actually, editors like vim/micro switch to alternate screen themselves.
            // But we are already in alternate screen.
            // So we might need to temporarily leave raw mode.
            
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
            if editor == "micro" {
                // command.arg("+10"); // Example line
            }
            command.arg(path);
            
            let _ = command.status();

            // Restore TUI
            crossterm::terminal::enable_raw_mode()?;
            crossterm::execute!(std::io::stdout(), crossterm::terminal::EnterAlternateScreen)?;
            terminal.clear()?;
            
            // Reload note content
            self.refresh_notes();
            }
        }
        Ok(())
    }
}
