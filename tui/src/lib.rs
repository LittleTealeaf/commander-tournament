pub mod models;
pub mod screens;
pub mod services;
pub mod theme;
pub mod widgets;

use std::path::PathBuf;

use commander_tournament_core::tournament::Tournament;
use crossterm::event::{
    KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::{Frame, layout::Rect};

use crate::{
    models::{state::AppState, tournament::TournamentModel},
    screens::{AppView, AppViewOut, ScreenKind},
    services::system::default_browse_dir,
    theme::base_style,
    widgets::{
        ConfirmModal, ConfirmResult, FileBrowserModal, FileBrowserMode, FileBrowserOut, PendingAction,
        modal::{render_error_modal, render_help_modal},
    },
};

#[derive(Debug, Default)]
pub struct TuiApp {
    state: Option<AppState>,
    tourn: TournamentModel,
    view: AppView,
    file_browser: Option<FileBrowserModal>,
    confirm_modal: Option<ConfirmModal>,
    error_dialog: Option<String>,
    help_open: bool,
    help_scroll: u16,
    should_quit: bool,
}

impl TuiApp {
    #[must_use]
    pub fn boot(initial_file: Option<PathBuf>) -> Self {
        let state = AppState::load().ok();
        let mut app = Self {
            state,
            ..Self::default()
        };

        let path_to_open =
            initial_file.or_else(|| app.state.as_ref().and_then(AppState::last_opened).cloned());

        if let Some(path) = path_to_open {
            app.open_path_immediate(path);
        }

        app
    }

    #[must_use]
    pub fn with_tournament(tournament: Tournament) -> Self {
        let mut app = Self {
            state: AppState::load().ok(),
            ..Self::default()
        };
        app.tourn.open_loaded(tournament, None);
        app
    }

    #[must_use]
    pub const fn tourn(&self) -> &TournamentModel {
        &self.tourn
    }

    #[must_use]
    pub const fn view(&self) -> &AppView {
        &self.view
    }

    pub const fn view_mut(&mut self) -> &mut AppView {
        &mut self.view
    }

    #[must_use]
    pub const fn state(&self) -> Option<&AppState> {
        self.state.as_ref()
    }

    #[must_use]
    pub fn error_dialog(&self) -> Option<&str> {
        self.error_dialog.as_deref()
    }

    #[must_use]
    pub const fn should_quit(&self) -> bool {
        self.should_quit
    }

    #[must_use]
    pub const fn has_confirm_modal(&self) -> bool {
        self.confirm_modal.is_some()
    }

    #[must_use]
    pub const fn has_file_browser(&self) -> bool {
        self.file_browser.is_some()
    }

    #[must_use]
    pub const fn is_help_open(&self) -> bool {
        self.help_open
    }

    pub fn dismiss_error(&mut self) {
        self.error_dialog = None;
    }

    pub fn raise_error<S: Into<String>>(&mut self, err: S) {
        let msg = err.into();
        log::error!("Error raised: {msg}");
        self.error_dialog = Some(msg);
    }

    pub fn open_path_immediate(&mut self, path: PathBuf) {
        match self.tourn.open_from_path(path.clone()) {
            Ok(()) => {
                self.view.reset_on_file_change();
                self.record_opened_file(path);
            }
            Err(err) => {
                self.raise_error(format!("File Error: {err}"));
            }
        }
    }

    pub fn save_to_path_immediate(&mut self, path: PathBuf) {
        match self.tourn.save_to_path(path.clone()) {
            Ok(()) => {
                self.record_opened_file(path);
            }
            Err(err) => {
                self.raise_error(format!("File Error: {err}"));
            }
        }
    }

    fn record_opened_file(&mut self, path: PathBuf) {
        if let Some(state) = &mut self.state {
            state.set_last_opened(path);
            if let Err(err) = state.save() {
                log::warn!("Failed to persist app state: {err}");
            }
        }
    }

    pub fn create_new_tournament(&mut self) {
        self.tourn.create_new();
        self.view.reset_on_file_change();
    }

    pub fn request_new(&mut self) {
        if self.tourn.modified() {
            self.confirm_modal = Some(ConfirmModal::unsaved_changes(PendingAction::NewFile));
        } else {
            self.create_new_tournament();
        }
    }

    pub fn request_open(&mut self) {
        if self.tourn.modified() {
            self.confirm_modal = Some(ConfirmModal::unsaved_changes(PendingAction::OpenFile));
        } else {
            self.open_file_browser(FileBrowserMode::Open);
        }
    }

    pub fn request_open_path(&mut self, path: PathBuf) {
        if self.tourn.modified() {
            self.confirm_modal = Some(ConfirmModal::unsaved_changes(PendingAction::OpenPath(path)));
        } else {
            self.open_path_immediate(path);
        }
    }

    pub fn save_current(&mut self) {
        if !self.tourn.is_open() {
            return;
        }
        match self.tourn.save() {
            Ok(Some(path)) => self.record_opened_file(path),
            Ok(None) => self.request_save_as(),
            Err(err) => self.raise_error(format!("File Error: {err}")),
        }
    }

    pub fn request_save_as(&mut self) {
        if !self.tourn.is_open() {
            return;
        }
        self.open_file_browser(FileBrowserMode::SaveAs);
    }

    pub fn request_quit(&mut self) {
        if self.tourn.modified() {
            self.confirm_modal = Some(ConfirmModal::unsaved_changes(PendingAction::Quit));
        } else {
            self.should_quit = true;
        }
    }

    fn open_file_browser(&mut self, mode: FileBrowserMode) {
        let initial_dir = default_browse_dir(self.tourn.save_path());
        let initial_name = if mode == FileBrowserMode::SaveAs {
            self.tourn
                .save_path()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().into_owned())
        } else {
            None
        };
        self.file_browser = Some(FileBrowserModal::new(mode, initial_dir, initial_name));
    }

    fn execute_pending_action(&mut self, action: PendingAction) {
        match action {
            PendingAction::NewFile => self.create_new_tournament(),
            PendingAction::OpenFile => self.open_file_browser(FileBrowserMode::Open),
            PendingAction::OpenPath(path) => self.open_path_immediate(path),
            PendingAction::Quit => self.should_quit = true,
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.kind == KeyEventKind::Release {
            return;
        }

        if self.error_dialog.is_some() {
            if matches!(key.code, KeyCode::Enter | KeyCode::Esc | KeyCode::Char(' ')) {
                self.error_dialog = None;
            }
            return;
        }

        if let Some(mut modal) = self.confirm_modal.take() {
            match modal.handle_key(key) {
                Some(ConfirmResult::Confirmed(action)) => self.execute_pending_action(action),
                Some(ConfirmResult::Cancelled) => {}
                None => self.confirm_modal = Some(modal),
            }
            return;
        }

        if self.help_open {
            match key.code {
                KeyCode::Esc | KeyCode::Char('?' | 'q') => self.help_open = false,
                KeyCode::Down | KeyCode::Char('j') => {
                    self.help_scroll = self.help_scroll.saturating_add(1);
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    self.help_scroll = self.help_scroll.saturating_sub(1);
                }
                KeyCode::PageDown => {
                    self.help_scroll = self.help_scroll.saturating_add(8);
                }
                KeyCode::PageUp => {
                    self.help_scroll = self.help_scroll.saturating_sub(8);
                }
                _ => {}
            }
            return;
        }

        if let Some(mut browser) = self.file_browser.take() {
            let mode = browser.mode();
            match browser.handle_key(key) {
                Some(FileBrowserOut::Selected(path)) => match mode {
                    FileBrowserMode::Open => self.open_path_immediate(path),
                    FileBrowserMode::SaveAs => self.save_to_path_immediate(path),
                    FileBrowserMode::ImportOpen => self.view.import.load_from_path(path),
                },
                Some(FileBrowserOut::Cancelled) => {}
                None => self.file_browser = Some(browser),
            }
            return;
        }

        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        let alt = key.modifiers.contains(KeyModifiers::ALT);

        if ctrl && matches!(key.code, KeyCode::Char('c' | 'q' | 'C' | 'Q')) {
            self.request_quit();
            return;
        }

        let view_busy = self.view.is_capturing_text() || self.view.is_modal_open();

        if !view_busy {
            match key.code {
                KeyCode::F(2) => {
                    self.request_save_as();
                    return;
                }
                KeyCode::Char(c) if ctrl && shift && c.eq_ignore_ascii_case(&'s') => {
                    self.request_save_as();
                    return;
                }
                KeyCode::Char(c) if alt && c.eq_ignore_ascii_case(&'s') => {
                    self.request_save_as();
                    return;
                }
                KeyCode::Char(c) if ctrl && !alt && c.eq_ignore_ascii_case(&'s') => {
                    self.save_current();
                    return;
                }
                KeyCode::Char(c) if ctrl && c.eq_ignore_ascii_case(&'n') => {
                    self.request_new();
                    return;
                }
                KeyCode::Char(c) if ctrl && c.eq_ignore_ascii_case(&'o') => {
                    self.request_open();
                    return;
                }
                KeyCode::Char(c) if ctrl && c.eq_ignore_ascii_case(&'i') => {
                    self.view.open_import();
                    return;
                }
                KeyCode::Char('?') => {
                    self.help_open = true;
                    self.help_scroll = 0;
                    return;
                }
                KeyCode::Char('B') => {
                    self.view.toggle_sidebar();
                    return;
                }
                KeyCode::Char('q') if !ctrl && !alt => {
                    self.request_quit();
                    return;
                }
                KeyCode::Char(c @ '1'..='5') if alt || !self.view.wants_number_keys() => {
                    let screen = match c {
                        '1' => ScreenKind::Overview,
                        '2' => ScreenKind::Play,
                        '3' => ScreenKind::Decks,
                        '4' => ScreenKind::MatchHistory,
                        '5' => ScreenKind::Settings,
                        _ => self.view.screen,
                    };
                    self.view.set_screen(screen);
                    return;
                }
                _ => {}
            }
        }

        let out = self.view.handle_key(key, self.tourn.tournament());
        self.apply_view_out(out);
    }

    fn apply_view_out(&mut self, out: AppViewOut) {
        let res: anyhow::Result<()> = match out {
            AppViewOut::None => Ok(()),
            AppViewOut::OpenImportBrowser => {
                self.open_file_browser(FileBrowserMode::ImportOpen);
                Ok(())
            }
            AppViewOut::ImportGames { source, prepend } => self.tourn.merge_tournament(&source, prepend),
            AppViewOut::RecordGame {
                record,
                generate_next,
            } => {
                let res = self.tourn.record_game(*record);
                if res.is_ok()
                    && generate_next
                    && let Some(t) = self.tourn.tournament()
                {
                    self.view.play.generate_pod(t);
                }
                res
            }
            AppViewOut::RegisterDeck(info) => self.tourn.register_player(info).map(|_| ()),
            AppViewOut::UpdateDeck(id, info) => self.tourn.set_player_info(id, info),
            AppViewOut::DeleteDeck(id) => self.tourn.unregister_player(id),
            AppViewOut::MergeDecks { target, other } => self.tourn.merge_player(target, other),
            AppViewOut::DeleteGame(gid) => self.tourn.delete_game(gid),
            AppViewOut::SaveGameConfig(cfg) => self.tourn.set_game_config(cfg),
            AppViewOut::SaveMatchmakerConfig(cfg) => self.tourn.set_matchmaker_config(cfg),
            AppViewOut::ReloadRatings => self.tourn.reload(),
        };

        if let Err(err) = res {
            self.raise_error(format!("{err:#}"));
        }
    }

    pub fn handle_mouse(&mut self, mouse: MouseEvent) {
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                if self.error_dialog.is_some() {
                    self.error_dialog = None;
                    return;
                }
                if self.help_open
                    || self.confirm_modal.is_some()
                    || self.file_browser.is_some()
                    || self.view.is_modal_open()
                {
                    return;
                }
                let col = mouse.column;
                let row = mouse.row;
                let regions = self.view.regions;
                if contains(regions.sidebar_toggle, col, row) {
                    self.view.toggle_sidebar();
                    return;
                }
                for (screen, rect) in regions.nav_items {
                    if contains(rect, col, row) {
                        self.view.set_screen(screen);
                        return;
                    }
                }
                if contains(regions.btn_new, col, row) {
                    self.request_new();
                } else if contains(regions.btn_open, col, row) {
                    self.request_open();
                } else if contains(regions.btn_save, col, row) {
                    self.save_current();
                } else if contains(regions.btn_save_as, col, row) {
                    self.request_save_as();
                } else if contains(regions.btn_import, col, row) {
                    self.view.open_import();
                }
            }
            MouseEventKind::ScrollDown => {
                if self.help_open {
                    self.help_scroll = self.help_scroll.saturating_add(2);
                } else if self.error_dialog.is_none()
                    && self.confirm_modal.is_none()
                    && self.file_browser.is_none()
                    && !self.view.is_modal_open()
                {
                    self.view.scroll_mouse(true, self.tourn.tournament());
                }
            }
            MouseEventKind::ScrollUp => {
                if self.help_open {
                    self.help_scroll = self.help_scroll.saturating_sub(2);
                } else if self.error_dialog.is_none()
                    && self.confirm_modal.is_none()
                    && self.file_browser.is_none()
                    && !self.view.is_modal_open()
                {
                    self.view.scroll_mouse(false, self.tourn.tournament());
                }
            }
            _ => {}
        }
    }

    pub fn render(&mut self, frame: &mut Frame) {
        let area = frame.area();
        frame.render_widget(ratatui::widgets::Block::default().style(base_style()), area);

        self.view.render(frame, area, &self.tourn);

        if let Some(browser) = &self.file_browser {
            browser.render(frame, area);
        }
        if self.help_open {
            render_help_modal(frame, area, self.help_scroll);
        }
        if let Some(confirm) = &self.confirm_modal {
            confirm.render(frame, area);
        }
        if let Some(err) = &self.error_dialog {
            render_error_modal(frame, area, err);
        }
    }
}

const fn contains(rect: Rect, col: u16, row: u16) -> bool {
    rect.width > 0
        && rect.height > 0
        && col >= rect.x
        && col < rect.x.saturating_add(rect.width)
        && row >= rect.y
        && row < rect.y.saturating_add(rect.height)
}
