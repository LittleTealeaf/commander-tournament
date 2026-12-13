use core::fmt;

use commander_tournament_core::{player::PlayerId, tournament::Tournament};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Clear, List, ListItem, ListState, Paragraph},
};

use crate::{
    theme::{COLORS, card_block, color, selected_row_style, surface_style},
    widgets::{TextInput, fixed_centered_rect},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeckOption {
    pub id: PlayerId,
    pub label: String,
}

impl fmt::Display for DeckOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}

#[derive(Debug)]
pub struct DeckPicker {
    selected: Option<PlayerId>,
    include_archived: bool,
    clearable: bool,
    placeholder: &'static str,
}

impl Default for DeckPicker {
    fn default() -> Self {
        Self::active_only("Search deck...")
    }
}

impl DeckPicker {
    #[must_use]
    pub const fn active_only(placeholder: &'static str) -> Self {
        Self {
            selected: None,
            include_archived: false,
            clearable: false,
            placeholder,
        }
    }

    #[must_use]
    pub const fn all_decks(placeholder: &'static str) -> Self {
        Self {
            include_archived: true,
            ..Self::active_only(placeholder)
        }
    }

    #[must_use]
    pub const fn with_clearable(mut self, clearable: bool) -> Self {
        self.clearable = clearable;
        self
    }

    #[must_use]
    pub const fn selected(&self) -> Option<PlayerId> {
        self.selected
    }

    pub const fn set_selected(&mut self, selected: Option<PlayerId>) {
        self.selected = selected;
    }

    pub const fn clear(&mut self) {
        self.selected = None;
    }

    #[must_use]
    pub const fn is_clearable(&self) -> bool {
        self.clearable
    }

    #[must_use]
    pub const fn placeholder(&self) -> &'static str {
        self.placeholder
    }

    #[must_use]
    pub fn display_label(&self, tournament: &Tournament) -> String {
        self.selected
            .and_then(|id| tournament.get_player_display_name(&id))
            .unwrap_or_else(|| self.placeholder.to_owned())
    }

    #[must_use]
    pub fn options(&self, tournament: &Tournament) -> Vec<DeckOption> {
        let mut options: Vec<DeckOption> = tournament
            .players()
            .iter()
            .filter(|(_, info)| self.include_archived || !info.is_archived())
            .map(|(id, info)| DeckOption {
                id: *id,
                label: info.display_name(),
            })
            .collect();
        options.sort_by_key(|o| o.label.to_lowercase());
        options
    }

    #[must_use]
    pub fn open_modal<S: Into<String>>(&self, title: S, tournament: &Tournament) -> DeckPickerModal {
        let options = self.options(tournament);
        let cursor = self
            .selected
            .and_then(|id| options.iter().position(|opt| opt.id == id))
            .unwrap_or(0);
        DeckPickerModal {
            title: title.into(),
            search: TextInput::new(),
            options,
            cursor,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeckPickerOut {
    Selected(PlayerId),
    Cancelled,
}

#[derive(Debug, Clone)]
pub struct DeckPickerModal {
    title: String,
    search: TextInput,
    options: Vec<DeckOption>,
    cursor: usize,
}

impl DeckPickerModal {
    #[must_use]
    pub fn filtered(&self) -> Vec<&DeckOption> {
        let query = self.search.value().trim().to_lowercase();
        self.options
            .iter()
            .filter(|opt| query.is_empty() || opt.label.to_lowercase().contains(&query))
            .collect()
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> Option<DeckPickerOut> {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let filtered_len = self.filtered().len();

        match key.code {
            KeyCode::Esc => return Some(DeckPickerOut::Cancelled),
            KeyCode::Enter => {
                if let Some(opt) = self.filtered().get(self.cursor).copied() {
                    return Some(DeckPickerOut::Selected(opt.id));
                }
                return None;
            }
            KeyCode::Up | KeyCode::BackTab => {
                if self.cursor > 0 {
                    self.cursor -= 1;
                }
            }
            KeyCode::Down | KeyCode::Tab => {
                if self.cursor + 1 < filtered_len {
                    self.cursor += 1;
                }
            }
            KeyCode::Char('p') if ctrl => {
                if self.cursor > 0 {
                    self.cursor -= 1;
                }
            }
            KeyCode::Char('n') if ctrl => {
                if self.cursor + 1 < filtered_len {
                    self.cursor += 1;
                }
            }
            KeyCode::PageUp => {
                self.cursor = self.cursor.saturating_sub(10);
            }
            KeyCode::PageDown => {
                if filtered_len > 0 {
                    self.cursor = (self.cursor + 10).min(filtered_len - 1);
                }
            }
            _ => {
                if self.search.handle_key(key) {
                    self.cursor = 0;
                }
            }
        }
        None
    }

    pub fn render(&self, frame: &mut Frame, area: Rect) {
        let popup = fixed_centered_rect(64, 22, area);
        frame.render_widget(Clear, popup);

        let outer = card_block(&self.title, true);
        let inner = outer.inner(popup);
        frame.render_widget(outer, popup);

        if inner.height < 4 || inner.width < 10 {
            return;
        }

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(3), Constraint::Min(1), Constraint::Length(1)])
            .split(inner);

        let search_block = card_block("Search", true);
        let Some(&search_rect) = chunks.first() else {
            return;
        };
        let search_inner = search_block.inner(search_rect);
        frame.render_widget(search_block, search_rect);
        frame.render_widget(
            Paragraph::new(self.search.render_line("Type deck name...", true)).style(surface_style()),
            search_inner,
        );

        let filtered = self.filtered();
        let clamped_cursor = self.cursor.min(filtered.len().saturating_sub(1));

        let Some(&list_rect) = chunks.get(1) else {
            return;
        };
        if filtered.is_empty() {
            frame.render_widget(
                Paragraph::new("No matching decks.")
                    .style(Style::new().fg(color(COLORS.subtext0)).bg(color(COLORS.surface0))),
                list_rect,
            );
        } else {
            let items: Vec<ListItem<'static>> = filtered
                .iter()
                .enumerate()
                .map(|(idx, opt)| {
                    let prefix = if idx == clamped_cursor { "▶ " } else { "  " };
                    ListItem::new(Line::from(vec![
                        Span::styled(prefix, Style::new().fg(color(COLORS.blue))),
                        Span::raw(opt.label.clone()),
                    ]))
                })
                .collect();
            let mut list_state = ListState::default().with_selected(Some(clamped_cursor));
            frame.render_stateful_widget(
                List::new(items)
                    .style(surface_style())
                    .highlight_style(selected_row_style()),
                list_rect,
                &mut list_state,
            );
        }

        if let Some(&hint_rect) = chunks.get(2) {
            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled(
                        "↑/↓",
                        Style::new().fg(color(COLORS.blue)).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(" Move  ", Style::new().fg(color(COLORS.subtext0))),
                    Span::styled(
                        "Enter",
                        Style::new().fg(color(COLORS.green)).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(" Select  ", Style::new().fg(color(COLORS.subtext0))),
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
