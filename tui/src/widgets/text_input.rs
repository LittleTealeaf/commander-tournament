use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};

use crate::theme::{COLORS, color};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextInput {
    value: String,
    cursor: usize,
}

impl TextInput {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            value: String::new(),
            cursor: 0,
        }
    }

    #[must_use]
    pub fn with_value<S: Into<String>>(value: S) -> Self {
        let value = value.into();
        let cursor = value.chars().count();
        Self { value, cursor }
    }

    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.value.is_empty()
    }

    #[must_use]
    pub const fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn set_value<S: Into<String>>(&mut self, value: S) {
        self.value = value.into();
        self.cursor = self.value.chars().count();
    }

    pub fn clear(&mut self) {
        self.value.clear();
        self.cursor = 0;
    }

    fn byte_index_at(&self, char_idx: usize) -> usize {
        self.value
            .char_indices()
            .nth(char_idx)
            .map_or(self.value.len(), |(idx, _)| idx)
    }

    pub fn insert_char(&mut self, ch: char) {
        let byte_idx = self.byte_index_at(self.cursor);
        self.value.insert(byte_idx, ch);
        self.cursor += 1;
    }

    pub fn backspace(&mut self) {
        if self.cursor == 0 {
            return;
        }
        let end = self.byte_index_at(self.cursor);
        let start = self.byte_index_at(self.cursor - 1);
        self.value.replace_range(start..end, "");
        self.cursor -= 1;
    }

    pub fn delete(&mut self) {
        let len_chars = self.value.chars().count();
        if self.cursor >= len_chars {
            return;
        }
        let start = self.byte_index_at(self.cursor);
        let end = self.byte_index_at(self.cursor + 1);
        self.value.replace_range(start..end, "");
    }

    pub const fn move_left(&mut self) {
        if self.cursor > 0 {
            self.cursor -= 1;
        }
    }

    pub fn move_right(&mut self) {
        let len_chars = self.value.chars().count();
        if self.cursor < len_chars {
            self.cursor += 1;
        }
    }

    pub const fn move_home(&mut self) {
        self.cursor = 0;
    }

    pub fn move_end(&mut self) {
        self.cursor = self.value.chars().count();
    }

    pub fn delete_word_backward(&mut self) {
        if self.cursor == 0 {
            return;
        }
        let chars: Vec<char> = self.value.chars().collect();
        let mut new_cursor = self.cursor;
        while new_cursor > 0 && chars.get(new_cursor - 1).is_some_and(|c| c.is_whitespace()) {
            new_cursor -= 1;
        }
        while new_cursor > 0 && chars.get(new_cursor - 1).is_some_and(|c| !c.is_whitespace()) {
            new_cursor -= 1;
        }
        let start = self.byte_index_at(new_cursor);
        let end = self.byte_index_at(self.cursor);
        self.value.replace_range(start..end, "");
        self.cursor = new_cursor;
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> bool {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);

        match key.code {
            KeyCode::Char('a') if ctrl => {
                self.move_home();
                true
            }
            KeyCode::Char('e') if ctrl => {
                self.move_end();
                true
            }
            KeyCode::Char('u') if ctrl => {
                self.clear();
                true
            }
            KeyCode::Char('w') if ctrl => {
                self.delete_word_backward();
                true
            }
            KeyCode::Char('k') if ctrl => {
                let idx = self.byte_index_at(self.cursor);
                self.value.truncate(idx);
                true
            }
            KeyCode::Char(ch) if !ctrl && !alt => {
                self.insert_char(ch);
                true
            }
            KeyCode::Backspace => {
                if ctrl || alt {
                    self.delete_word_backward();
                } else {
                    self.backspace();
                }
                true
            }
            KeyCode::Delete => {
                self.delete();
                true
            }
            KeyCode::Left => {
                self.move_left();
                true
            }
            KeyCode::Right => {
                self.move_right();
                true
            }
            KeyCode::Home => {
                self.move_home();
                true
            }
            KeyCode::End => {
                self.move_end();
                true
            }
            _ => false,
        }
    }

    #[must_use]
    pub fn render_line(&self, placeholder: &str, focused: bool) -> Line<'static> {
        if self.value.is_empty() {
            return if focused {
                Line::from(vec![
                    Span::styled(" ", Style::new().bg(color(COLORS.blue)).fg(color(COLORS.crust))),
                    Span::styled(placeholder.to_owned(), Style::new().fg(color(COLORS.overlay0))),
                ])
            } else {
                Line::from(Span::styled(
                    placeholder.to_owned(),
                    Style::new().fg(color(COLORS.overlay0)),
                ))
            };
        }

        if !focused {
            return Line::from(Span::styled(
                self.value.clone(),
                Style::new().fg(color(COLORS.text)),
            ));
        }

        let byte_idx = self.byte_index_at(self.cursor);
        let before = self.value.get(..byte_idx).unwrap_or("");
        let rest = self.value.get(byte_idx..).unwrap_or("");

        let mut spans = Vec::new();
        if !before.is_empty() {
            spans.push(Span::styled(
                before.to_owned(),
                Style::new().fg(color(COLORS.text)),
            ));
        }

        let mut rest_chars = rest.chars();
        if let Some(cursor_ch) = rest_chars.next() {
            let after = rest_chars.as_str();
            spans.push(Span::styled(
                cursor_ch.to_string(),
                Style::new()
                    .bg(color(COLORS.blue))
                    .fg(color(COLORS.crust))
                    .add_modifier(Modifier::BOLD),
            ));
            if !after.is_empty() {
                spans.push(Span::styled(
                    after.to_owned(),
                    Style::new().fg(color(COLORS.text)),
                ));
            }
        } else {
            spans.push(Span::styled(
                " ",
                Style::new().bg(color(COLORS.blue)).fg(color(COLORS.crust)),
            ));
        }

        Line::from(spans)
    }
}
