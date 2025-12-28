use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap},
    Frame,
};
use crate::app::App;
use termimad::MadSkin;
use ansi_to_tui::IntoText;

pub fn ui(f: &mut Frame, app: &App) {
    // White-Out Theme: White background, Black text
    let size = f.area();
    
    // 1. Background
    let bg_block = Block::default().style(Style::default().bg(Color::White));
    f.render_widget(bg_block, size);

    // 2. Layout
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(6), // Header (ASCII Art)
            Constraint::Min(0),    // Main Content
            Constraint::Length(1), // Status Bar
        ])
        .split(size);

    // 3. Header
    render_header(f, chunks[0]);

    // 4. Main Content (Sidebar + Preview)
    let main_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(30), // Sidebar
            Constraint::Percentage(70), // Preview
        ])
        .split(chunks[1]);

    render_sidebar(f, app, main_chunks[0]);
    render_preview(f, app, main_chunks[1]);

    // 5. Status Bar
    render_status_bar(f, app, chunks[2]);
}

fn render_header(f: &mut Frame, area: Rect) {
    // Use standard font for now as fallback, or try to load the small font if possible.
    // Since we are in UI loop, we shouldn't load file every time. 
    // For now, just a simple text header or pre-rendered ASCII.
    // We'll use a simple block for now.
    
    let title = " NOTES ";
    let block = Block::default()
        .borders(Borders::ALL)
        .style(Style::default().fg(Color::Black).bg(Color::White));
    
    // We can use figlet here if we cache it in App, but for now let's just use a big text
    let paragraph = Paragraph::new(title)
        .block(block)
        .style(Style::default().fg(Color::Black).bg(Color::White).add_modifier(Modifier::BOLD))
        .alignment(ratatui::layout::Alignment::Center);

    f.render_widget(paragraph, area);
}

fn render_sidebar(f: &mut Frame, app: &App, area: Rect) {
    // Search Bar
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Search Input
            Constraint::Min(0),    // List
        ])
        .split(area);

    let search_block = Block::default()
        .borders(Borders::ALL)
        .title(" Search ")
        .style(Style::default().fg(Color::Black).bg(Color::White));
    
    let search_text = app.search_input.value();
    let search_paragraph = Paragraph::new(search_text)
        .block(search_block)
        .style(if app.is_searching { 
            Style::default().fg(Color::Black).bg(Color::White).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::DarkGray).bg(Color::White)
        });
    
    f.render_widget(search_paragraph, chunks[0]);

    // Set cursor if searching
    if app.is_searching {
        f.set_cursor_position(
            (
                chunks[0].x + app.search_input.visual_cursor() as u16 + 1,
                chunks[0].y + 1,
            )
        );
    }

    // List
    let items: Vec<ListItem> = app.filtered_notes
        .iter()
        .filter_map(|&idx| app.notes.get(idx))
        .map(|note| {
            let pin_icon = if note.metadata.pinned { "📌 " } else { "   " };
            let title = format!("{}{}", pin_icon, note.metadata.title);
            ListItem::new(title).style(Style::default().fg(Color::Black).bg(Color::White))
        })
        .collect();

    let list = List::new(items)
        .block(Block::default().borders(Borders::RIGHT).style(Style::default().fg(Color::Black).bg(Color::White)))
        .highlight_style(Style::default().fg(Color::White).bg(Color::Black).add_modifier(Modifier::BOLD))
        .highlight_symbol(">> ");

    let mut state = ListState::default();
    state.select(Some(app.selected_note_index));

    f.render_stateful_widget(list, chunks[1], &mut state);
}

fn render_preview(f: &mut Frame, app: &App, area: Rect) {
    let block = Block::default()
        .borders(Borders::NONE)
        .style(Style::default().fg(Color::Black).bg(Color::White))
        .padding(ratatui::widgets::Padding::new(2, 2, 1, 1)); // Add padding

    f.render_widget(block.clone(), area);
    let inner_area = block.inner(area);

    let note_index = app.filtered_notes.get(app.selected_note_index);

    if let Some(&real_index) = note_index {
        if let Some(note) = app.notes.get(real_index) {
            // 1. Highlight Code Blocks
            let highlighted_content = app.highlighter.highlight_code_blocks(&note.content);

            // 2. Termimad rendering
            let mut skin = MadSkin::default();
            skin.set_headers_fg(termimad::crossterm::style::Color::Black);
            skin.bold.set_fg(termimad::crossterm::style::Color::Black);
            skin.italic.set_fg(termimad::crossterm::style::Color::DarkGrey);
            skin.paragraph.set_fg(termimad::crossterm::style::Color::Black);
            skin.code_block.set_bg(termimad::crossterm::style::Color::White); // Light BG for White-Out
            skin.code_block.set_fg(termimad::crossterm::style::Color::Black); // Default FG
            
            let width = inner_area.width as usize;
            let fmt_text = skin.text(&highlighted_content, Some(width));
            let ansi_string = fmt_text.to_string();
            
            // 3. Convert ANSI string to Ratatui Text
            match ansi_string.into_text() {
                Ok(text) => {
                    let paragraph = Paragraph::new(text)
                        .block(Block::default().borders(Borders::NONE))
                        .wrap(Wrap { trim: false });
                    f.render_widget(paragraph, inner_area);
                },
                Err(_) => {
                    // Fallback
                    let paragraph = Paragraph::new(note.content.as_str())
                        .block(Block::default().borders(Borders::NONE))
                        .wrap(Wrap { trim: false });
                    f.render_widget(paragraph, inner_area);
                }
            }
        }
    }
}

fn render_status_bar(f: &mut Frame, _app: &App, area: Rect) {
    let text = " [q] Quit | [j/k] Nav | [p] Pin | [n] New | [Enter] Edit | [/] Search ";
    let paragraph = Paragraph::new(text)
        .style(Style::default().fg(Color::White).bg(Color::Black));
    f.render_widget(paragraph, area);
}
