use std::{
    fs,
    path::{Path, PathBuf},
};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Clear, List, ListItem, ListState, Paragraph},
};

use crate::{
    services::system::{accepted_file_types, is_accepted_extension},
    theme::{COLORS, card_block, color, selected_row_style, surface_style},
    widgets::{TextInput, fixed_centered_rect},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileBrowserMode {
    Open,
    SaveAs,
    ImportOpen,
}

impl FileBrowserMode {
    const fn title(self) -> &'static str {
        match self {
            Self::Open => "Open Tournament File",
            Self::SaveAs => "Save Tournament File As",
            Self::ImportOpen => "Select Tournament File to Import",
        }
    }
}

#[derive(Debug, Clone)]
struct FileEntry {
    name: String,
    path: PathBuf,
    is_dir: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileBrowserOut {
    Selected(PathBuf),
    Cancelled,
}

#[derive(Debug, Clone)]
pub struct FileBrowserModal {
    mode: FileBrowserMode,
    dir: PathBuf,
    entries: Vec<FileEntry>,
    cursor: usize,
    filename_input: TextInput,
    focus_input: bool,
    show_all_files: bool,
    show_hidden: bool,
    error: Option<String>,
}

impl FileBrowserModal {
    #[must_use]
    pub fn new(mode: FileBrowserMode, initial_dir: PathBuf, initial_filename: Option<String>) -> Self {
        let dir = if initial_dir.is_dir() {
            initial_dir
        } else {
            PathBuf::from(".")
        };
        let filename_input = initial_filename.map_or_else(TextInput::new, TextInput::with_value);
        let focus_input = mode == FileBrowserMode::SaveAs;
        let mut browser = Self {
            mode,
            dir,
            entries: Vec::new(),
            cursor: 0,
            filename_input,
            focus_input,
            show_all_files: false,
            show_hidden: false,
            error: None,
        };
        browser.refresh_entries();
        browser
    }

    #[must_use]
    pub const fn mode(&self) -> FileBrowserMode {
        self.mode
    }

    #[must_use]
    pub fn current_dir(&self) -> &Path {
        &self.dir
    }

    pub fn refresh_entries(&mut self) {
        self.entries.clear();
        self.error = None;

        if let Some(parent) = self.dir.parent() {
            self.entries.push(FileEntry {
                name: "..".to_owned(),
                path: parent.to_path_buf(),
                is_dir: true,
            });
        }

        let read_dir = match fs::read_dir(&self.dir) {
            Ok(rd) => rd,
            Err(err) => {
                self.error = Some(format!("Cannot read directory: {err}"));
                self.cursor = 0;
                return;
            }
        };

        let mut dirs = Vec::new();
        let mut files = Vec::new();

        for entry in read_dir.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if !self.show_hidden && name.starts_with('.') {
                continue;
            }
            let is_dir = path.is_dir();
            if is_dir {
                dirs.push(FileEntry {
                    name,
                    path,
                    is_dir: true,
                });
            } else if self.show_all_files
                || path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(is_accepted_extension)
            {
                files.push(FileEntry {
                    name,
                    path,
                    is_dir: false,
                });
            }
        }

        dirs.sort_by_key(|e| e.name.to_lowercase());
        files.sort_by_key(|e| e.name.to_lowercase());
        self.entries.extend(dirs);
        self.entries.extend(files);
        self.cursor = self.cursor.min(self.entries.len().saturating_sub(1));
    }

    fn enter_dir(&mut self, dir: PathBuf) {
        self.dir = dir;
        self.cursor = 0;
        if self.mode != FileBrowserMode::SaveAs {
            self.filename_input.clear();
        }
        self.refresh_entries();
    }

    fn resolve_input_path(&self, raw: &str) -> PathBuf {
        let candidate = PathBuf::from(raw);
        if candidate.is_absolute() {
            candidate
        } else {
            self.dir.join(candidate)
        }
    }

    fn submit_input(&mut self) -> Option<FileBrowserOut> {
        let raw = self.filename_input.value().trim().to_owned();
        if raw.is_empty() {
            return self.activate_selected_entry();
        }

        let mut resolved = self.resolve_input_path(&raw);
        if resolved.is_dir() {
            self.enter_dir(resolved);
            return None;
        }

        if self.mode == FileBrowserMode::SaveAs {
            if resolved.extension().is_none() {
                resolved.set_extension("ron");
            }
            if let Some(ext) = resolved.extension().and_then(|e| e.to_str())
                && !is_accepted_extension(ext)
            {
                self.error = Some(format!(
                    "Unsupported file extension '.{ext}'. Accepted: {}",
                    accepted_file_types().join(", ")
                ));
                return None;
            }
        }

        Some(FileBrowserOut::Selected(resolved))
    }

    fn activate_selected_entry(&mut self) -> Option<FileBrowserOut> {
        let entry = self.entries.get(self.cursor)?.clone();
        if entry.is_dir {
            self.enter_dir(entry.path);
            return None;
        }

        if self.mode == FileBrowserMode::SaveAs {
            if self.filename_input.value().trim() == entry.name {
                return Some(FileBrowserOut::Selected(entry.path));
            }
            self.filename_input.set_value(entry.name);
            self.focus_input = true;
            return None;
        }

        Some(FileBrowserOut::Selected(entry.path))
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> Option<FileBrowserOut> {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);

        match key.code {
            KeyCode::Esc => return Some(FileBrowserOut::Cancelled),
            KeyCode::Tab | KeyCode::BackTab => {
                self.focus_input = !self.focus_input;
                return None;
            }
            KeyCode::Up => {
                if self.cursor > 0 {
                    self.cursor -= 1;
                }
                return None;
            }
            KeyCode::Down => {
                if self.cursor + 1 < self.entries.len() {
                    self.cursor += 1;
                }
                return None;
            }
            KeyCode::PageUp => {
                self.cursor = self.cursor.saturating_sub(10);
                return None;
            }
            KeyCode::PageDown => {
                if !self.entries.is_empty() {
                    self.cursor = (self.cursor + 10).min(self.entries.len() - 1);
                }
                return None;
            }
            KeyCode::Enter => {
                return if self.focus_input {
                    self.submit_input()
                } else {
                    self.activate_selected_entry()
                };
            }
            KeyCode::Char('h') if ctrl => {
                self.show_hidden = !self.show_hidden;
                self.refresh_entries();
                return None;
            }
            KeyCode::Char('a') if ctrl && !self.focus_input => {
                self.show_all_files = !self.show_all_files;
                self.refresh_entries();
                return None;
            }
            _ => {}
        }

        if self.focus_input {
            self.error = None;
            let _ = self.filename_input.handle_key(key);
            return None;
        }

        match key.code {
            KeyCode::Char('k') => {
                if self.cursor > 0 {
                    self.cursor -= 1;
                }
            }
            KeyCode::Char('j') => {
                if self.cursor + 1 < self.entries.len() {
                    self.cursor += 1;
                }
            }
            KeyCode::Backspace => {
                if let Some(parent) = self.dir.parent() {
                    self.enter_dir(parent.to_path_buf());
                }
            }
            KeyCode::Char('.') => {
                self.show_hidden = !self.show_hidden;
                self.refresh_entries();
            }
            KeyCode::Char('a') => {
                self.show_all_files = !self.show_all_files;
                self.refresh_entries();
            }
            KeyCode::Char('/') => {
                self.focus_input = true;
            }
            _ => {}
        }

        None
    }

    pub fn render(&self, frame: &mut Frame, area: Rect) {
        let popup = fixed_centered_rect(82, 26, area);
        frame.render_widget(Clear, popup);

        let outer = card_block(self.mode.title(), true);
        let inner = outer.inner(popup);
        frame.render_widget(outer, popup);

        if inner.height < 6 || inner.width < 16 {
            return;
        }

        let err_height = u16::from(self.error.is_some());
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1),
                Constraint::Length(3),
                Constraint::Min(1),
                Constraint::Length(err_height),
                Constraint::Length(1),
            ])
            .split(inner);

        if let Some(&dir_rect) = chunks.first() {
            let formats = accepted_file_types().join(", ");
            let filter_label = if self.show_all_files {
                "all files".to_owned()
            } else {
                formats
            };
            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled("Dir: ", Style::new().fg(color(COLORS.subtext0))),
                    Span::styled(
                        self.dir.display().to_string(),
                        Style::new().fg(color(COLORS.blue)).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!("   [{filter_label}]"),
                        Style::new().fg(color(COLORS.overlay1)),
                    ),
                ]))
                .style(surface_style()),
                dir_rect,
            );
        }

        if let Some(&input_rect) = chunks.get(1) {
            let input_title = match self.mode {
                FileBrowserMode::SaveAs => "Filename or Path (.ron / .json / .toml)",
                FileBrowserMode::Open | FileBrowserMode::ImportOpen => "Path / Filter (optional)",
            };
            let block = card_block(input_title, self.focus_input);
            let input_inner = block.inner(input_rect);
            frame.render_widget(block, input_rect);
            frame.render_widget(
                Paragraph::new(
                    self.filename_input
                        .render_line("Enter path or filename...", self.focus_input),
                )
                .style(surface_style()),
                input_inner,
            );
        }

        if let Some(&list_rect) = chunks.get(2) {
            let items: Vec<ListItem<'static>> = self
                .entries
                .iter()
                .enumerate()
                .map(|(idx, entry)| {
                    let marker = if idx == self.cursor { "▶ " } else { "  " };
                    if entry.is_dir {
                        ListItem::new(Line::from(vec![
                            Span::styled(marker, Style::new().fg(color(COLORS.blue))),
                            Span::styled(
                                format!("[DIR] {}", entry.name),
                                Style::new()
                                    .fg(color(COLORS.sapphire))
                                    .add_modifier(Modifier::BOLD),
                            ),
                        ]))
                    } else {
                        ListItem::new(Line::from(vec![
                            Span::styled(marker, Style::new().fg(color(COLORS.blue))),
                            Span::styled(entry.name.clone(), Style::new().fg(color(COLORS.text))),
                        ]))
                    }
                })
                .collect();
            let mut state = ListState::default().with_selected(Some(self.cursor));
            frame.render_stateful_widget(
                List::new(items)
                    .style(surface_style())
                    .highlight_style(selected_row_style()),
                list_rect,
                &mut state,
            );
        }

        if let (Some(err), Some(&err_rect)) = (&self.error, chunks.get(3)) {
            frame.render_widget(
                Paragraph::new(Span::styled(err.clone(), Style::new().fg(color(COLORS.red))))
                    .style(surface_style()),
                err_rect,
            );
        }

        if let Some(&hint_rect) = chunks.get(4) {
            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled(
                        "Tab",
                        Style::new().fg(color(COLORS.blue)).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(" Switch Input/List  ", Style::new().fg(color(COLORS.subtext0))),
                    Span::styled(
                        "Enter",
                        Style::new().fg(color(COLORS.green)).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(" Open/Select  ", Style::new().fg(color(COLORS.subtext0))),
                    Span::styled(
                        ".",
                        Style::new().fg(color(COLORS.yellow)).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(" Hidden  ", Style::new().fg(color(COLORS.subtext0))),
                    Span::styled(
                        "a",
                        Style::new().fg(color(COLORS.yellow)).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(" All files  ", Style::new().fg(color(COLORS.subtext0))),
                    Span::styled(
                        "Esc",
                        Style::new().fg(color(COLORS.red)).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(" Cancel", Style::new().fg(color(COLORS.subtext0))),
                ]))
                .style(surface_style()),
                hint_rect,
            );
        }
    }
}
