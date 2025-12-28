use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap},
    Frame,
};
use crate::app::App;
use crate::note::TreeNode;
use termimad::MadSkin;
use ansi_to_tui::IntoText;

pub fn ui(f: &mut Frame, app: &App) {
    match app.current_screen {
        crate::app::CurrentScreen::Help => {
            render_help_overlay(f, app);
        }
        crate::app::CurrentScreen::FolderNameInput => {
            render_main_ui(f, app);
            render_input_dialog(f, app, "Neuer Ordnername", "Geben Sie den Ordnernamen ein:");
        }
        crate::app::CurrentScreen::NoteNameInput => {
            render_main_ui(f, app);
            render_input_dialog(f, app, "Neue Notiz", "Geben Sie den Notiztitel ein:");
        }
        _ => {
            render_main_ui(f, app);
        }
    }
}

fn render_main_ui(f: &mut Frame, app: &App) {
    // Enhanced Theme: Gradient background, Rounded borders, Shadows
    let size = f.area();
    
    // 1. Gradient Background (subtle light gray to white)
    let bg_block = Block::default().style(Style::default().bg(Color::Rgb(245, 245, 250)));
    f.render_widget(bg_block, size);

    // 2. Layout
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(6), // Header (ASCII Art)
            Constraint::Length(1), // Breadcrumbs
            Constraint::Min(0),    // Main Content
            Constraint::Length(1), // Status Bar
        ])
        .split(size);

    // 3. Header
    render_header(f, chunks[0]);

    // 4. Breadcrumbs
    render_breadcrumbs(f, app, chunks[1]);

    // 5. Main Content (Sidebar + Preview or Split View)
    if app.split_view_enabled {
        let main_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(25), // Sidebar
                Constraint::Percentage(37), // Left Pane
                Constraint::Percentage(38), // Right Pane
            ])
            .split(chunks[2]);

        render_sidebar(f, app, main_chunks[0]);
        render_split_pane(f, app, main_chunks[1], crate::app::SplitPane::Left);
        render_split_pane(f, app, main_chunks[2], crate::app::SplitPane::Right);
    } else {
        let main_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(30), // Sidebar
                Constraint::Percentage(70), // Preview
            ])
            .split(chunks[2]);

        render_sidebar(f, app, main_chunks[0]);
        render_preview(f, app, main_chunks[1]);
    }

    // 6. Status Bar
    render_status_bar(f, app, chunks[3]);
}

fn render_header(f: &mut Frame, area: Rect) {
    // Shadow effect: render a dark block slightly offset
    if area.width > 2 && area.height > 1 {
        let shadow_area = Rect {
            x: area.x + 1,
            y: area.y + 1,
            width: area.width.saturating_sub(1),
            height: area.height.saturating_sub(1),
        };
        let shadow = Block::default()
            .style(Style::default().bg(Color::Rgb(200, 200, 205)));
        f.render_widget(shadow, shadow_area);
    }
    
    let title = "✨ 📝  N O T E S  📋 ✨";
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .style(Style::default()
            .fg(Color::Rgb(70, 70, 80))
            .bg(Color::Rgb(255, 255, 255)));
    
    let paragraph = Paragraph::new(title)
        .block(block)
        .style(Style::default()
            .fg(Color::Rgb(50, 50, 150))
            .bg(Color::Rgb(255, 255, 255))
            .add_modifier(Modifier::BOLD))
        .alignment(ratatui::layout::Alignment::Center);

    f.render_widget(paragraph, area);
}

fn render_breadcrumbs(f: &mut Frame, app: &App, area: Rect) {
    let breadcrumbs = app.get_breadcrumbs();
    let breadcrumb_text = format!("⚡ {} ⚡", breadcrumbs.join(" ➤ "));
    
    let paragraph = Paragraph::new(breadcrumb_text)
        .style(Style::default()
            .fg(Color::Rgb(100, 100, 150))
            .bg(Color::Rgb(245, 245, 250))
            .add_modifier(Modifier::ITALIC));
    
    f.render_widget(paragraph, area);
}

fn render_sidebar(f: &mut Frame, app: &App, area: Rect) {
    // Shadow effect for sidebar
    if area.width > 2 && area.height > 1 {
        let shadow_area = Rect {
            x: area.x + 1,
            y: area.y + 1,
            width: area.width.saturating_sub(1),
            height: area.height.saturating_sub(1),
        };
        let shadow = Block::default()
            .style(Style::default().bg(Color::Rgb(220, 220, 225)));
        f.render_widget(shadow, shadow_area);
    }
    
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
        .border_type(ratatui::widgets::BorderType::Rounded)
        .title(" 🔍 Search ")
        .style(Style::default()
            .fg(Color::Rgb(70, 70, 80))
            .bg(Color::Rgb(255, 255, 255)));
    
    let search_text = app.search_input.value();
    let search_paragraph = Paragraph::new(search_text)
        .block(search_block)
        .style(if app.is_searching { 
            Style::default()
                .fg(Color::Rgb(0, 0, 0))
                .bg(Color::Rgb(255, 255, 255))
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
                .fg(Color::Rgb(150, 150, 160))
                .bg(Color::Rgb(255, 255, 255))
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

    // Hierarchical List
    let view_items = if app.is_searching {
        &app.filtered_flat_view
    } else {
        &(0..app.flat_view.len()).collect::<Vec<_>>()
    };

    let items: Vec<ListItem> = view_items
        .iter()
        .enumerate()
        .filter_map(|(list_idx, &idx)| {
            if app.is_searching {
                app.flat_view.get(idx)
            } else {
                app.flat_view.get(idx)
            }.map(|item| (list_idx, item))
        })
        .map(|(list_idx, item)| {
            let indent = "  ".repeat(item.depth);
            let content = match &item.node {
                TreeNode::Folder { name, path, .. } => {
                    let icon = if app.state.is_expanded(path) {
                        "📂"
                    } else {
                        "📁"
                    };
                    format!("{}{} {}", indent, icon, name)
                }
                TreeNode::Note { note, relative_path } => {
                    let pin_icon = if note.metadata.pinned { "📌" } else { "📝" };
                    
                    // Show relative path if in subdirectory or searching
                    let path_info = if app.is_searching || relative_path.parent().is_some_and(|p| p.as_os_str() != "") {
                        let path_str = relative_path.to_string_lossy();
                        format!(" 📍{}", path_str)
                    } else {
                        String::new()
                    };
                    
                    format!("{}{} {}{}", indent, pin_icon, note.metadata.title, 
                        if path_info.is_empty() { String::new() } else { path_info })
                }
            };
            
            // Alternating row colors for better readability
            let bg_color = if list_idx % 2 == 0 {
                Color::Rgb(255, 255, 255)
            } else {
                Color::Rgb(248, 248, 252)
            };
            
            ListItem::new(content).style(Style::default()
                .fg(Color::Rgb(40, 40, 50))
                .bg(bg_color))
        })
        .collect();

    let list = List::new(items)
        .block(Block::default()
            .borders(Borders::ALL)
            .border_type(ratatui::widgets::BorderType::Rounded)
            .title(" 📚 Notes ")
            .style(Style::default()
                .fg(Color::Rgb(70, 70, 80))
                .bg(Color::Rgb(255, 255, 255))))
        .highlight_style(Style::default()
            .fg(Color::Rgb(255, 255, 255))
            .bg(Color::Rgb(80, 100, 180))
            .add_modifier(Modifier::BOLD))
        .highlight_symbol("▶ ");

    let mut state = ListState::default();
    state.select(Some(app.selected_index));

    f.render_stateful_widget(list, chunks[1], &mut state);
}

fn render_preview(f: &mut Frame, app: &App, area: Rect) {
    // Shadow effect
    if area.width > 2 && area.height > 1 {
        let shadow_area = Rect {
            x: area.x + 1,
            y: area.y + 1,
            width: area.width.saturating_sub(1),
            height: area.height.saturating_sub(1),
        };
        let shadow = Block::default()
            .style(Style::default().bg(Color::Rgb(220, 220, 225)));
        f.render_widget(shadow, shadow_area);
    }
    
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .title(" 📖 Preview ")
        .style(Style::default()
            .fg(Color::Rgb(70, 70, 80))
            .bg(Color::Rgb(255, 255, 255)))
        .padding(ratatui::widgets::Padding::new(2, 2, 1, 1));

    f.render_widget(block.clone(), area);
    let inner_area = block.inner(area);

    let selected_item = if app.is_searching {
        app.filtered_flat_view.get(app.selected_index)
            .and_then(|&idx| app.flat_view.get(idx))
    } else {
        app.flat_view.get(app.selected_index)
    };

    if let Some(item) = selected_item {
        match &item.node {
            TreeNode::Note { note, .. } => {
                // 1. Highlight Code Blocks
                let highlighted_content = app.highlighter.highlight_code_blocks(&note.content);

                // 2. Termimad rendering
                let mut skin = MadSkin::default();
                skin.set_headers_fg(termimad::crossterm::style::Color::Black);
                skin.bold.set_fg(termimad::crossterm::style::Color::Black);
                skin.italic.set_fg(termimad::crossterm::style::Color::DarkGrey);
                skin.paragraph.set_fg(termimad::crossterm::style::Color::Black);
                skin.code_block.set_bg(termimad::crossterm::style::Color::White);
                skin.code_block.set_fg(termimad::crossterm::style::Color::Black);
                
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
                        let paragraph = Paragraph::new(note.content.as_str())
                            .block(Block::default().borders(Borders::NONE))
                            .wrap(Wrap { trim: false });
                        f.render_widget(paragraph, inner_area);
                    }
                }
            }
            TreeNode::Folder { name, children, .. } => {
                // Show folder info
                let items_text = if children.len() == 1 { "item" } else { "items" };
                let folder_info = format!(
                    "📁 Folder: {}\n\n✨ Contains {} {}\n\n💡 Press Enter to expand/collapse",
                    name,
                    children.len(),
                    items_text
                );
                let paragraph = Paragraph::new(folder_info)
                    .block(Block::default().borders(Borders::NONE))
                    .style(Style::default().fg(Color::DarkGray))
                    .wrap(Wrap { trim: false });
                f.render_widget(paragraph, inner_area);
            }
        }
    }
}

fn render_status_bar(f: &mut Frame, app: &App, area: Rect) {
    let text = if app.split_view_enabled {
        " ⚡ [q] Quit │ [j/k] Nav │ [s] Split Off │ [Tab] Switch Pane │ [Enter] Load │ [?] Help "
    } else {
        " ⚡ [q] Quit │ [j/k] Nav │ [p] 📌 Pin │ [n] 📝 New Note │ [N] 📁 New Folder │ [s] Split View │ [/] 🔍 Search │ [?] Help "
    };
    let paragraph = Paragraph::new(text)
        .style(Style::default()
            .fg(Color::Rgb(255, 255, 255))
            .bg(Color::Rgb(60, 70, 120))
            .add_modifier(Modifier::BOLD));
    f.render_widget(paragraph, area);
}

fn render_input_dialog(f: &mut Frame, app: &App, title: &str, prompt: &str) {
    let area = f.area();
    
    // Center the dialog
    let dialog_width = 60;
    let dialog_height = 7;
    let dialog_area = Rect {
        x: (area.width.saturating_sub(dialog_width)) / 2,
        y: (area.height.saturating_sub(dialog_height)) / 2,
        width: dialog_width.min(area.width),
        height: dialog_height.min(area.height),
    };
    
    // Semi-transparent background (simulate with dark overlay)
    let overlay = Block::default()
        .style(Style::default().bg(Color::Rgb(50, 50, 50)));
    f.render_widget(overlay, area);
    
    // Dialog box
    let dialog_block = Block::default()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .title(format!(" {} ", title))
        .style(Style::default()
            .fg(Color::Rgb(70, 70, 80))
            .bg(Color::Rgb(255, 255, 255)));
    
    let inner = dialog_block.inner(dialog_area);
    f.render_widget(dialog_block, dialog_area);
    
    // Layout for prompt and input
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // Prompt
            Constraint::Length(1), // Spacing
            Constraint::Length(1), // Input
        ])
        .split(inner);
    
    // Prompt text
    let prompt_widget = Paragraph::new(prompt)
        .style(Style::default()
            .fg(Color::Rgb(80, 80, 90))
            .bg(Color::Rgb(255, 255, 255)));
    f.render_widget(prompt_widget, chunks[0]);
    
    // Input field
    let input_text = app.input_buffer.value();
    let input_widget = Paragraph::new(input_text)
        .style(Style::default()
            .fg(Color::Rgb(0, 0, 0))
            .bg(Color::Rgb(240, 240, 245))
            .add_modifier(Modifier::BOLD));
    f.render_widget(input_widget, chunks[2]);
    
    // Set cursor
    f.set_cursor_position((
        chunks[2].x + app.input_buffer.visual_cursor() as u16,
        chunks[2].y,
    ));
}

fn render_help_overlay(f: &mut Frame, _app: &App) {
    let area = f.area();
    
    // Semi-transparent background
    let overlay = Block::default()
        .style(Style::default().bg(Color::Rgb(30, 30, 40)));
    f.render_widget(overlay, area);
    
    // Help box (centered)
    let help_width = 70;
    let help_height = 25;
    let help_area = Rect {
        x: (area.width.saturating_sub(help_width)) / 2,
        y: (area.height.saturating_sub(help_height)) / 2,
        width: help_width.min(area.width),
        height: help_height.min(area.height),
    };
    
    let help_block = Block::default()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Double)
        .title(" ⌨️  Keyboard Shortcuts ⌨️  ")
        .style(Style::default()
            .fg(Color::Rgb(80, 100, 180))
            .bg(Color::Rgb(255, 255, 255)));
    
    let inner = help_block.inner(help_area);
    f.render_widget(help_block, help_area);
    
    let help_text = vec![
        "",
        "  📋 NAVIGATION",
        "  ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━",
        "  j / ↓           Navigate down",
        "  k / ↑           Navigate up",
        "  Enter           Open note / Toggle folder",
        "  Backspace       Go to parent folder",
        "",
        "  📝 NOTIZEN & ORDNER",
        "  ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━",
        "  n               Create new note (with dialog)",
        "  N               Create new folder (with dialog)",
        "  e               Edit selected note in editor",
        "  p               Toggle pin on selected note",
        "",
        "  🔍 SUCHE & ANSICHT",
        "  ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━",
        "  /               Start search (fuzzy)",
        "  s               Toggle split view mode",
        "  Tab             Switch between panes (in split view)",
        "",
        "  q               Quit application",
        "  ?               Show this help",
        "",
        "  Press any key to close...",
    ];
    
    let help_content = help_text.join("\n");
    let help_paragraph = Paragraph::new(help_content)
        .style(Style::default()
            .fg(Color::Rgb(40, 40, 50))
            .bg(Color::Rgb(255, 255, 255)))
        .wrap(Wrap { trim: false });
    
    f.render_widget(help_paragraph, inner);
}

fn render_split_pane(f: &mut Frame, app: &App, area: Rect, pane: crate::app::SplitPane) {
    let is_active = app.active_pane == pane;
    
    // Border style based on active state
    let border_style = if is_active {
        Style::default()
            .fg(Color::Rgb(80, 100, 180))
            .bg(Color::Rgb(255, 255, 255))
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default()
            .fg(Color::Rgb(150, 150, 160))
            .bg(Color::Rgb(255, 255, 255))
    };
    
    let title = match pane {
        crate::app::SplitPane::Left => {
            if is_active { " 📖 Left Pane ◀ " } else { " 📖 Left Pane " }
        }
        crate::app::SplitPane::Right => {
            if is_active { " 📖 Right Pane ▶ " } else { " 📖 Right Pane " }
        }
    };
    
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .title(title)
        .style(border_style)
        .padding(ratatui::widgets::Padding::new(2, 2, 1, 1));
    
    f.render_widget(block.clone(), area);
    let inner_area = block.inner(area);
    
    // Get note for this pane
    let note = match pane {
        crate::app::SplitPane::Left => &app.left_pane_note,
        crate::app::SplitPane::Right => &app.right_pane_note,
    };
    
    if let Some(note) = note {
        // Highlight Code Blocks
        let highlighted_content = app.highlighter.highlight_code_blocks(&note.content);
        
        // Termimad rendering
        let mut skin = MadSkin::default();
        skin.set_headers_fg(termimad::crossterm::style::Color::Black);
        skin.bold.set_fg(termimad::crossterm::style::Color::Black);
        skin.italic.set_fg(termimad::crossterm::style::Color::DarkGrey);
        skin.paragraph.set_fg(termimad::crossterm::style::Color::Black);
        skin.code_block.set_bg(termimad::crossterm::style::Color::White);
        skin.code_block.set_fg(termimad::crossterm::style::Color::Black);
        
        let width = inner_area.width as usize;
        let fmt_text = skin.text(&highlighted_content, Some(width));
        let ansi_string = fmt_text.to_string();
        
        // Convert ANSI string to Ratatui Text
        match ansi_string.into_text() {
            Ok(text) => {
                let paragraph = Paragraph::new(text)
                    .block(Block::default().borders(Borders::NONE))
                    .wrap(Wrap { trim: false });
                f.render_widget(paragraph, inner_area);
            },
            Err(_) => {
                let paragraph = Paragraph::new(note.content.as_str())
                    .block(Block::default().borders(Borders::NONE))
                    .wrap(Wrap { trim: false });
                f.render_widget(paragraph, inner_area);
            }
        }
    } else {
        // Empty pane message
        let msg = "Press Enter on a note to load it here";
        let paragraph = Paragraph::new(msg)
            .block(Block::default().borders(Borders::NONE))
            .style(Style::default().fg(Color::DarkGray))
            .alignment(ratatui::layout::Alignment::Center)
            .wrap(Wrap { trim: false });
        f.render_widget(paragraph, inner_area);
    }
}
