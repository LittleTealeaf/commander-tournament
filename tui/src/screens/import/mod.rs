pub mod view;

use std::path::PathBuf;

use commander_tournament_core::tournament::Tournament;
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{Frame, layout::Rect};

use crate::{services::system::load_from_file_sync, widgets::Paginator};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, strum::VariantArray, derive_more::Display)]
pub enum ImportOrder {
    #[default]
    #[display("Append After Existing Games")]
    Append,
    #[display("Prepend Before Existing Games")]
    Prepend,
}

#[derive(Debug, Clone)]
pub enum ImportOut {
    None,
    OpenFileBrowser,
    Apply { source: Box<Tournament>, prepend: bool },
    Close,
}

#[derive(Debug, Default)]
pub struct ImportState {
    pub source: Option<(Tournament, PathBuf)>,
    pub order: ImportOrder,
    pub paginator: Paginator,
    pub error: Option<String>,
}

impl ImportState {
    pub fn reset_on_file_change(&mut self) {
        self.clear_file();
    }

    pub fn load_from_path(&mut self, path: PathBuf) {
        self.error = None;
        self.paginator.reset();
        match load_from_file_sync::<Tournament>(&path) {
            Ok(data) => {
                self.source = Some((data, path));
            }
            Err(err) => {
                self.error = Some(err.to_string());
            }
        }
    }

    pub fn set_loaded_source(&mut self, data: Tournament, path: PathBuf) {
        self.error = None;
        self.paginator.reset();
        self.source = Some((data, path));
    }

    pub fn clear_file(&mut self) {
        self.source = None;
        self.error = None;
        self.paginator.reset();
    }

    pub const fn set_order(&mut self, order: ImportOrder) {
        self.order = order;
    }

    pub fn apply(&mut self) -> ImportOut {
        let Some((imported, _)) = self.source.take() else {
            return ImportOut::None;
        };
        if imported.games().is_empty() && imported.players().is_empty() {
            return ImportOut::None;
        }
        let prepend = self.order == ImportOrder::Prepend;
        self.paginator.reset();
        self.error = None;
        ImportOut::Apply {
            source: Box::new(imported),
            prepend,
        }
    }

    pub fn cancel(&mut self) -> ImportOut {
        self.clear_file();
        ImportOut::Close
    }

    pub fn handle_key(&mut self, key: KeyEvent, current: Option<&Tournament>) -> ImportOut {
        let Some(_) = current else {
            if matches!(key.code, KeyCode::Esc) {
                return self.cancel();
            }
            return ImportOut::None;
        };

        if matches!(key.code, KeyCode::Esc) {
            return self.cancel();
        }

        if let Some((imported, _)) = &self.source {
            let total = imported.games().len();
            if self.paginator.handle_key(key, total) {
                return ImportOut::None;
            }
        }

        match key.code {
            KeyCode::Char('o') => ImportOut::OpenFileBrowser,
            KeyCode::Char('x') if self.source.is_some() => {
                self.clear_file();
                ImportOut::None
            }
            KeyCode::Char('a') if self.source.is_some() => {
                self.order = ImportOrder::Append;
                ImportOut::None
            }
            KeyCode::Char('p') if self.source.is_some() => {
                self.order = ImportOrder::Prepend;
                ImportOut::None
            }
            KeyCode::Tab | KeyCode::BackTab | KeyCode::Left | KeyCode::Right if self.source.is_some() => {
                self.order = match self.order {
                    ImportOrder::Append => ImportOrder::Prepend,
                    ImportOrder::Prepend => ImportOrder::Append,
                };
                ImportOut::None
            }
            KeyCode::Enter => {
                if self.source.is_some() {
                    self.apply()
                } else {
                    ImportOut::OpenFileBrowser
                }
            }
            _ => ImportOut::None,
        }
    }

    pub fn render(&self, frame: &mut Frame, area: Rect, current: Option<&Tournament>) {
        view::render_import(frame, area, self, current);
    }
}
