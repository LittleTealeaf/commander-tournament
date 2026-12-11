use std::collections::BTreeSet;

use commander_tournament_core::tournament::Tournament;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::{
    theme::{COLORS, color, surface_style, tag_span},
    widgets::TextInput,
};

#[derive(Debug, Clone, Default)]
pub struct TagEditor {
    tags: BTreeSet<String>,
    input: TextInput,
    selected_suggestion: usize,
    suggestion_active: bool,
}

impl TagEditor {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            tags: BTreeSet::new(),
            input: TextInput::new(),
            selected_suggestion: 0,
            suggestion_active: false,
        }
    }

    #[must_use]
    pub const fn from_tags(tags: BTreeSet<String>) -> Self {
        Self {
            tags,
            input: TextInput::new(),
            selected_suggestion: 0,
            suggestion_active: false,
        }
    }

    #[must_use]
    pub const fn tags(&self) -> &BTreeSet<String> {
        &self.tags
    }

    #[must_use]
    pub fn input_value(&self) -> &str {
        self.input.value()
    }

    pub fn set_input<S: Into<String>>(&mut self, value: S) {
        self.input.set_value(value);
        self.selected_suggestion = 0;
        self.suggestion_active = false;
    }

    #[must_use]
    pub fn has_tag_ignore_case(&self, tag: &str) -> bool {
        self.tags
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(tag))
    }

    pub fn commit_pending(&mut self, tournament: &Tournament) {
        let trimmed = self.input.value().trim();
        if !trimmed.is_empty() && !self.has_tag_ignore_case(trimmed) {
            let canonical = tournament
                .all_tags()
                .into_iter()
                .find(|existing| existing.eq_ignore_ascii_case(trimmed))
                .unwrap_or_else(|| trimmed.to_owned());
            self.tags.insert(canonical);
        }
        self.input.clear();
        self.selected_suggestion = 0;
        self.suggestion_active = false;
    }

    pub fn add_from_input(&mut self, tournament: &Tournament) {
        self.commit_pending(tournament);
    }

    pub fn select_suggestion(&mut self, tag: &str) {
        let trimmed = tag.trim();
        if !trimmed.is_empty() && !self.has_tag_ignore_case(trimmed) {
            self.tags.insert(trimmed.to_owned());
        }
        self.input.clear();
        self.selected_suggestion = 0;
        self.suggestion_active = false;
    }

    pub fn remove_tag(&mut self, tag: &str) {
        self.tags.remove(tag);
    }

    #[must_use]
    pub fn suggestions(&self, tournament: &Tournament) -> Vec<String> {
        let unused = tournament
            .all_tags()
            .into_iter()
            .filter(|tag| !self.has_tag_ignore_case(tag));

        let query = self.input.value().trim();
        if query.is_empty() {
            return unused.take(10).collect();
        }

        let query_lower = query.to_lowercase();
        let mut matches: Vec<String> = unused
            .filter(|tag| tag.to_lowercase().contains(&query_lower))
            .collect();
        matches.sort_by(|a, b| {
            let a_prefix = a.to_lowercase().starts_with(&query_lower);
            let b_prefix = b.to_lowercase().starts_with(&query_lower);
            b_prefix.cmp(&a_prefix).then_with(|| a.cmp(b))
        });
        matches.truncate(8);
        matches
    }

    pub fn handle_key(&mut self, key: KeyEvent, tournament: &Tournament) -> bool {
        let suggestions = self.suggestions(tournament);
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);

        match key.code {
            KeyCode::Enter => {
                if self.suggestion_active
                    && let Some(tag) = suggestions.get(self.selected_suggestion)
                {
                    self.select_suggestion(tag);
                } else {
                    self.commit_pending(tournament);
                }
                true
            }
            KeyCode::Down if !suggestions.is_empty() => {
                if !self.suggestion_active {
                    self.suggestion_active = true;
                    self.selected_suggestion = 0;
                } else if self.selected_suggestion + 1 < suggestions.len() {
                    self.selected_suggestion += 1;
                }
                true
            }
            KeyCode::Char('n') if ctrl && !suggestions.is_empty() => {
                if !self.suggestion_active {
                    self.suggestion_active = true;
                    self.selected_suggestion = 0;
                } else if self.selected_suggestion + 1 < suggestions.len() {
                    self.selected_suggestion += 1;
                }
                true
            }
            KeyCode::Up if self.suggestion_active => {
                if self.selected_suggestion == 0 {
                    self.suggestion_active = false;
                } else {
                    self.selected_suggestion -= 1;
                }
                true
            }
            KeyCode::Char('p') if ctrl && self.suggestion_active => {
                if self.selected_suggestion == 0 {
                    self.suggestion_active = false;
                } else {
                    self.selected_suggestion -= 1;
                }
                true
            }
            KeyCode::Backspace if self.input.is_empty() => {
                if let Some(last) = self.tags.iter().next_back().cloned() {
                    self.tags.remove(&last);
                }
                true
            }
            _ => {
                if self.input.handle_key(key) {
                    self.suggestion_active = false;
                    self.selected_suggestion = 0;
                    true
                } else {
                    false
                }
            }
        }
    }

    pub fn render(&self, frame: &mut Frame, area: Rect, tournament: &Tournament, focused: bool) {
        if area.height == 0 || area.width == 0 {
            return;
        }

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Length(1), Constraint::Min(1)])
            .split(area);

        if let Some(&tags_rect) = chunks.first() {
            let mut spans = vec![Span::styled(
                "Tags: ",
                Style::new().fg(if focused {
                    color(COLORS.blue)
                } else {
                    color(COLORS.subtext1)
                }),
            )];
            if self.tags.is_empty() {
                spans.push(Span::styled("(none)", Style::new().fg(color(COLORS.overlay0))));
            } else {
                for tag in &self.tags {
                    spans.push(tag_span(tag));
                    spans.push(Span::raw(" "));
                }
            }
            frame.render_widget(
                Paragraph::new(Line::from(spans)).style(surface_style()),
                tags_rect,
            );
        }

        if let Some(&input_rect) = chunks.get(1) {
            let mut line = self.input.render_line(
                "Add tag (Enter to add, ↑/↓ suggestions, Bksp removes last)...",
                focused,
            );
            line.spans.insert(
                0,
                Span::styled(
                    "  > ",
                    Style::new().fg(if focused {
                        color(COLORS.blue)
                    } else {
                        color(COLORS.overlay0)
                    }),
                ),
            );
            frame.render_widget(Paragraph::new(line).style(surface_style()), input_rect);
        }

        if let Some(&sugg_rect) = chunks.get(2) {
            let suggestions = self.suggestions(tournament);
            if !suggestions.is_empty() {
                let mut spans = vec![Span::styled(
                    if self.input.value().trim().is_empty() {
                        "  Existing: "
                    } else {
                        "  Matches: "
                    },
                    Style::new().fg(color(COLORS.subtext0)),
                )];
                for (idx, tag) in suggestions.iter().enumerate() {
                    let is_sel = self.suggestion_active && idx == self.selected_suggestion;
                    let style = if is_sel {
                        Style::new()
                            .fg(color(COLORS.crust))
                            .bg(color(COLORS.lavender))
                            .add_modifier(Modifier::BOLD)
                    } else {
                        Style::new().fg(color(COLORS.lavender)).bg(color(COLORS.surface1))
                    };
                    spans.push(Span::styled(format!(" {tag} "), style));
                    spans.push(Span::raw(" "));
                }
                frame.render_widget(
                    Paragraph::new(Line::from(spans)).style(surface_style()),
                    sugg_rect,
                );
            }
        }
    }
}
