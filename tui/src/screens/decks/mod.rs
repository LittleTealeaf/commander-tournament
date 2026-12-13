pub mod detail;
pub mod editor;
pub mod list;

use commander_tournament_core::{
    player::{
        PlayerId,
        bracket::Bracket,
        color::{ColorIdentity, MtgColor},
        info::PlayerInfo,
    },
    tournament::Tournament,
};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{Frame, layout::Rect};
use strum::VariantArray;

use crate::{
    services::system::open_link,
    widgets::{Paginator, TextInput},
};

pub use self::editor::{DeckEditor, DeckEditorOut};
use super::overview::render_empty_box;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColorFilterMode {
    #[default]
    Includes,
    Exact,
    ColorlessOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, strum::VariantArray, derive_more::Display)]
pub enum DetailTab {
    #[default]
    Overview,
    #[display("vs. Decks")]
    VsDecks,
    #[display("vs. Identities")]
    VsIdentities,
    #[display("Match History")]
    Matches,
}

impl DetailTab {
    #[must_use]
    pub fn next(self) -> Self {
        let idx = Self::VARIANTS.iter().position(|&t| t == self).unwrap_or(0);
        Self::VARIANTS
            .get((idx + 1) % Self::VARIANTS.len())
            .copied()
            .unwrap_or(Self::Overview)
    }

    #[must_use]
    pub fn prev(self) -> Self {
        let idx = Self::VARIANTS.iter().position(|&t| t == self).unwrap_or(0);
        let prev_idx = if idx == 0 {
            Self::VARIANTS.len() - 1
        } else {
            idx - 1
        };
        Self::VARIANTS.get(prev_idx).copied().unwrap_or(Self::Overview)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, derive_more::Display)]
pub enum BracketFilter {
    #[default]
    #[display("All Brackets")]
    All,
    #[display("No Bracket")]
    Unassigned,
    #[display("{}", _0.short_label())]
    Bracket(Bracket),
}

impl BracketFilter {
    #[must_use]
    pub fn all_options() -> Vec<Self> {
        let mut opts = Vec::with_capacity(Bracket::VARIANTS.len() + 2);
        opts.push(Self::All);
        opts.push(Self::Unassigned);
        opts.extend(Bracket::VARIANTS.iter().copied().map(Self::Bracket));
        opts
    }

    #[must_use]
    pub fn next(self) -> Self {
        let opts = Self::all_options();
        let idx = opts.iter().position(|&o| o == self).unwrap_or(0);
        opts.get((idx + 1) % opts.len()).copied().unwrap_or(Self::All)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, derive_more::Display)]
pub enum TagFilter {
    #[default]
    #[display("All Tags")]
    All,
    #[display("{_0}")]
    Tag(String),
}

impl TagFilter {
    #[must_use]
    pub fn options(tournament: &Tournament) -> Vec<Self> {
        let tags = tournament.all_tags();
        let mut opts = Vec::with_capacity(tags.len() + 1);
        opts.push(Self::All);
        opts.extend(tags.into_iter().map(Self::Tag));
        opts
    }

    #[must_use]
    pub fn next(&self, tournament: &Tournament) -> Self {
        let opts = Self::options(tournament);
        let idx = opts.iter().position(|o| o == self).unwrap_or(0);
        opts.get((idx + 1) % opts.len()).cloned().unwrap_or(Self::All)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, strum::VariantArray, derive_more::Display)]
pub enum DeckSortField {
    #[display("Sort: Name")]
    Name,
    #[default]
    #[display("Sort: Elo")]
    Elo,
    #[display("Sort: Win Rate")]
    WinRate,
    #[display("Sort: Games")]
    Games,
    #[display("Sort: Bracket")]
    Bracket,
}

impl DeckSortField {
    #[must_use]
    pub fn next(self) -> Self {
        let idx = Self::VARIANTS.iter().position(|&f| f == self).unwrap_or(0);
        Self::VARIANTS
            .get((idx + 1) % Self::VARIANTS.len())
            .copied()
            .unwrap_or(Self::Elo)
    }
}

#[derive(Debug, Clone)]
pub enum DecksOut {
    None,
    RegisterDeck(PlayerInfo),
    UpdateDeck(PlayerId, PlayerInfo),
    DeleteDeck(PlayerId),
    MergeDecks { target: PlayerId, other: PlayerId },
    PracticeDeck(PlayerId),
}

#[derive(Debug)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent deck list filter and sort direction flags"
)]
pub struct DecksState {
    pub search: TextInput,
    pub search_focused: bool,
    pub color_filter: ColorIdentity,
    pub color_mode: ColorFilterMode,
    pub bracket_filter: BracketFilter,
    pub tag_filter: TagFilter,
    pub show_archived: bool,
    pub precons_only: bool,
    pub sort_by: DeckSortField,
    pub sort_asc: bool,
    pub paginator: Paginator,
    pub selected_row: usize,
    pub editor: Option<DeckEditor>,
    pub selected_deck: Option<PlayerId>,
    pub detail_tab: DetailTab,
    pub detail_paginator: Paginator,
    pub detail_cursor: usize,
    pub detail_scroll: u16,
}

impl Default for DecksState {
    fn default() -> Self {
        Self {
            search: TextInput::new(),
            search_focused: false,
            color_filter: ColorIdentity::COLORLESS,
            color_mode: ColorFilterMode::Includes,
            bracket_filter: BracketFilter::All,
            tag_filter: TagFilter::All,
            show_archived: false,
            precons_only: false,
            sort_by: DeckSortField::Elo,
            sort_asc: false,
            paginator: Paginator::default(),
            selected_row: 0,
            editor: None,
            selected_deck: None,
            detail_tab: DetailTab::Overview,
            detail_paginator: Paginator::compact(),
            detail_cursor: 0,
            detail_scroll: 0,
        }
    }
}

impl DecksState {
    pub fn reset_on_file_change(&mut self) {
        self.editor = None;
        self.selected_deck = None;
        self.detail_tab = DetailTab::Overview;
        self.detail_paginator.reset();
        self.detail_cursor = 0;
        self.detail_scroll = 0;
        self.paginator.reset();
        self.selected_row = 0;
        self.search_focused = false;
    }

    #[must_use]
    pub const fn is_capturing_text(&self) -> bool {
        self.search_focused || self.editor.is_some()
    }

    #[must_use]
    pub const fn is_modal_open(&self) -> bool {
        self.editor.is_some()
    }

    pub fn set_search<S: Into<String>>(&mut self, query: S) {
        self.search.set_value(query);
        self.paginator.reset();
        self.selected_row = 0;
    }

    pub fn set_tag_filter(&mut self, filter: TagFilter) {
        self.tag_filter = filter;
        self.paginator.reset();
        self.selected_row = 0;
    }

    pub const fn set_bracket_filter(&mut self, filter: BracketFilter) {
        self.bracket_filter = filter;
        self.paginator.reset();
        self.selected_row = 0;
    }

    pub const fn toggle_color_filter(&mut self, mtg_color: MtgColor) {
        if matches!(self.color_mode, ColorFilterMode::ColorlessOnly) {
            self.color_mode = ColorFilterMode::Includes;
        }
        if self.color_filter.has_color(mtg_color) {
            self.color_filter.remove_color(mtg_color);
        } else {
            self.color_filter.add_color(mtg_color);
        }
        self.paginator.reset();
        self.selected_row = 0;
    }

    pub const fn toggle_colorless_filter(&mut self) {
        if matches!(self.color_mode, ColorFilterMode::ColorlessOnly) {
            self.color_mode = ColorFilterMode::Includes;
        } else {
            self.color_mode = ColorFilterMode::ColorlessOnly;
            self.color_filter = ColorIdentity::COLORLESS;
        }
        self.paginator.reset();
        self.selected_row = 0;
    }

    pub const fn toggle_exact_color_match(&mut self) {
        self.color_mode = match self.color_mode {
            ColorFilterMode::Exact => ColorFilterMode::Includes,
            ColorFilterMode::Includes | ColorFilterMode::ColorlessOnly => ColorFilterMode::Exact,
        };
        self.paginator.reset();
        self.selected_row = 0;
    }

    pub fn set_sort_field(&mut self, field: DeckSortField) {
        if self.sort_by != field {
            self.sort_by = field;
            self.sort_asc = matches!(field, DeckSortField::Name);
        }
        self.paginator.reset();
        self.selected_row = 0;
    }

    pub const fn toggle_sort_direction(&mut self) {
        self.sort_asc = !self.sort_asc;
        self.paginator.reset();
        self.selected_row = 0;
    }

    pub fn clear_filters(&mut self) {
        self.search.clear();
        self.color_filter = ColorIdentity::COLORLESS;
        self.color_mode = ColorFilterMode::Includes;
        self.bracket_filter = BracketFilter::All;
        self.tag_filter = TagFilter::All;
        self.show_archived = false;
        self.precons_only = false;
        self.paginator.reset();
        self.selected_row = 0;
        self.search_focused = false;
    }

    pub fn open_detail(&mut self, id: PlayerId) {
        self.selected_deck = Some(id);
        self.detail_tab = DetailTab::Overview;
        self.detail_paginator.reset();
        self.detail_cursor = 0;
        self.detail_scroll = 0;
        self.editor = None;
    }

    pub fn close_detail(&mut self) {
        self.selected_deck = None;
        self.editor = None;
    }

    pub fn open_add_deck(&mut self) {
        self.editor = Some(DeckEditor::new_deck());
    }

    pub fn open_edit_deck(&mut self, id: PlayerId, tournament: &Tournament) {
        if let Some(info) = tournament.get_player_info(&id) {
            self.editor = Some(DeckEditor::from_existing(id, info));
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent, tournament: Option<&Tournament>) -> DecksOut {
        let Some(tournament) = tournament else {
            return DecksOut::None;
        };

        if let Some(editor) = &mut self.editor {
            match editor.handle_key(key, tournament) {
                DeckEditorOut::None => return DecksOut::None,
                DeckEditorOut::Close => {
                    self.editor = None;
                    return DecksOut::None;
                }
                DeckEditorOut::Save { editing_id, info } => {
                    self.editor = None;
                    return match editing_id {
                        Some(id) => DecksOut::UpdateDeck(id, info),
                        None => DecksOut::RegisterDeck(info),
                    };
                }
                DeckEditorOut::Merge { target, other } => {
                    self.editor = None;
                    return DecksOut::MergeDecks { target, other };
                }
                DeckEditorOut::Delete(id) => {
                    self.editor = None;
                    self.selected_deck = None;
                    return DecksOut::DeleteDeck(id);
                }
            }
        }

        if let Some(deck_id) = self.selected_deck
            && let Some(player) = tournament.get_registered_player(deck_id)
        {
            return self.handle_detail_key(key, tournament, player.id());
        }

        self.handle_list_key(key, tournament)
    }

    fn handle_detail_key(&mut self, key: KeyEvent, tournament: &Tournament, id: PlayerId) -> DecksOut {
        match key.code {
            KeyCode::Esc | KeyCode::Backspace => {
                self.close_detail();
                return DecksOut::None;
            }
            KeyCode::Tab => {
                self.detail_tab = self.detail_tab.next();
                self.detail_paginator.reset();
                self.detail_cursor = 0;
                self.detail_scroll = 0;
                return DecksOut::None;
            }
            KeyCode::BackTab => {
                self.detail_tab = self.detail_tab.prev();
                self.detail_paginator.reset();
                self.detail_cursor = 0;
                self.detail_scroll = 0;
                return DecksOut::None;
            }
            KeyCode::Char('e') => {
                self.open_edit_deck(id, tournament);
                return DecksOut::None;
            }
            KeyCode::Char('p') => {
                return DecksOut::PracticeDeck(id);
            }
            KeyCode::Char('m') => {
                if let Some(url) = tournament
                    .get_player_info(&id)
                    .and_then(PlayerInfo::moxfield_link)
                    && let Err(err) = open_link(&url)
                {
                    log::warn!("Failed to open Moxfield link {url}: {err}");
                }
                return DecksOut::None;
            }
            _ => {}
        }

        match self.detail_tab {
            DetailTab::Overview | DetailTab::VsIdentities => match key.code {
                KeyCode::Down | KeyCode::Char('j') => {
                    self.detail_scroll = self.detail_scroll.saturating_add(1);
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    self.detail_scroll = self.detail_scroll.saturating_sub(1);
                }
                KeyCode::PageDown => {
                    self.detail_scroll = self.detail_scroll.saturating_add(6);
                }
                KeyCode::PageUp => {
                    self.detail_scroll = self.detail_scroll.saturating_sub(6);
                }
                KeyCode::Home => self.detail_scroll = 0,
                _ => {}
            },
            DetailTab::VsDecks => {
                let matchups = detail::matchups::sorted_vs_decks(tournament, id);
                let total = matchups.len();
                let (skip, take) = self.detail_paginator.slice_bounds(total);
                let page_count = total.saturating_sub(skip).min(take);

                if self.detail_paginator.handle_key(key, total) {
                    self.detail_cursor = 0;
                    return DecksOut::None;
                }

                match key.code {
                    KeyCode::Down | KeyCode::Char('j') => {
                        if page_count > 0 && self.detail_cursor + 1 < page_count {
                            self.detail_cursor += 1;
                        }
                    }
                    KeyCode::Up | KeyCode::Char('k') => {
                        if self.detail_cursor > 0 {
                            self.detail_cursor -= 1;
                        }
                    }
                    KeyCode::Enter => {
                        if let Some((opp, _)) = matchups.get(skip + self.detail_cursor) {
                            self.open_detail(opp.id());
                        }
                    }
                    _ => {}
                }
            }
            DetailTab::Matches => {
                let total = tournament.games().iter().filter(|g| g.has_player(id)).count();
                let (skip, take) = self.detail_paginator.slice_bounds(total);
                let page_count = total.saturating_sub(skip).min(take);

                if self.detail_paginator.handle_key(key, total) {
                    self.detail_cursor = 0;
                    return DecksOut::None;
                }

                match key.code {
                    KeyCode::Down | KeyCode::Char('j') => {
                        if page_count > 0 && self.detail_cursor + 1 < page_count {
                            self.detail_cursor += 1;
                        }
                    }
                    KeyCode::Up | KeyCode::Char('k') if self.detail_cursor > 0 => {
                        self.detail_cursor -= 1;
                    }
                    _ => {}
                }
            }
        }

        DecksOut::None
    }

    fn handle_list_key(&mut self, key: KeyEvent, tournament: &Tournament) -> DecksOut {
        if self.search_focused {
            match key.code {
                KeyCode::Esc | KeyCode::Enter => self.search_focused = false,
                _ => {
                    if self.search.handle_key(key) {
                        self.paginator.reset();
                        self.selected_row = 0;
                    }
                }
            }
            return DecksOut::None;
        }

        let players = list::filtered_decks(self, tournament);
        let total = players.len();
        let (skip, take) = self.paginator.slice_bounds(total);
        let page_count = total.saturating_sub(skip).min(take);

        if self.paginator.handle_key(key, total) {
            self.selected_row = 0;
            return DecksOut::None;
        }

        match key.code {
            KeyCode::Char('/') => self.search_focused = true,
            KeyCode::Char('n') => self.open_add_deck(),
            KeyCode::Char('c') => self.clear_filters(),
            KeyCode::Char('f') => self.set_bracket_filter(self.bracket_filter.next()),
            KeyCode::Char('t') => {
                let next_tag = self.tag_filter.next(tournament);
                self.set_tag_filter(next_tag);
            }
            KeyCode::Char('s') => self.set_sort_field(self.sort_by.next()),
            KeyCode::Char('S') => self.toggle_sort_direction(),
            KeyCode::Char('w') => self.toggle_color_filter(MtgColor::White),
            KeyCode::Char('u') => self.toggle_color_filter(MtgColor::Blue),
            KeyCode::Char('b') => self.toggle_color_filter(MtgColor::Black),
            KeyCode::Char('r') => self.toggle_color_filter(MtgColor::Red),
            KeyCode::Char('g') => self.toggle_color_filter(MtgColor::Green),
            KeyCode::Char('0') => self.toggle_colorless_filter(),
            KeyCode::Char('=') => self.toggle_exact_color_match(),
            KeyCode::Char('p') => {
                self.precons_only = !self.precons_only;
                self.paginator.reset();
                self.selected_row = 0;
            }
            KeyCode::Char('a') => {
                self.show_archived = !self.show_archived;
                self.paginator.reset();
                self.selected_row = 0;
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if page_count > 0 && self.selected_row + 1 < page_count {
                    self.selected_row += 1;
                }
            }
            KeyCode::Up | KeyCode::Char('k') => {
                if self.selected_row > 0 {
                    self.selected_row -= 1;
                }
            }
            KeyCode::PageDown => {
                self.paginator.next_page(total);
                self.selected_row = 0;
            }
            KeyCode::PageUp => {
                self.paginator.prev_page();
                self.selected_row = 0;
            }
            KeyCode::Home => self.selected_row = 0,
            KeyCode::End => self.selected_row = page_count.saturating_sub(1),
            KeyCode::Enter => {
                if let Some(player) = players.get(skip + self.selected_row) {
                    self.open_detail(player.id());
                }
            }
            KeyCode::Char('e') => {
                if let Some(player) = players.get(skip + self.selected_row) {
                    self.open_edit_deck(player.id(), tournament);
                }
            }
            KeyCode::Char('m') => {
                if let Some(player) = players.get(skip + self.selected_row)
                    && let Some(url) = player.info().moxfield_link()
                    && let Err(err) = open_link(&url)
                {
                    log::warn!("Failed to open Moxfield link {url}: {err}");
                }
            }
            _ => {}
        }

        DecksOut::None
    }

    pub fn scroll_mouse(&mut self, down: bool, tournament: Option<&Tournament>) {
        let Some(tournament) = tournament else {
            return;
        };
        if self.selected_deck.is_some() {
            match self.detail_tab {
                DetailTab::Overview | DetailTab::VsIdentities => {
                    if down {
                        self.detail_scroll = self.detail_scroll.saturating_add(2);
                    } else {
                        self.detail_scroll = self.detail_scroll.saturating_sub(2);
                    }
                }
                DetailTab::VsDecks | DetailTab::Matches => {
                    if down {
                        self.detail_cursor += 1;
                    } else if self.detail_cursor > 0 {
                        self.detail_cursor -= 1;
                    }
                }
            }
        } else {
            let players = list::filtered_decks(self, tournament);
            let total = players.len();
            let (skip, take) = self.paginator.slice_bounds(total);
            let page_count = total.saturating_sub(skip).min(take);
            if down {
                if page_count > 0 && self.selected_row + 1 < page_count {
                    self.selected_row += 1;
                }
            } else if self.selected_row > 0 {
                self.selected_row -= 1;
            }
        }
    }

    pub fn render(&self, frame: &mut Frame, area: Rect, tournament: Option<&Tournament>) {
        let Some(tournament) = tournament else {
            render_empty_box(
                frame,
                area,
                "No tournament file open",
                "Create a new file (Ctrl+N) or open an existing .ron/.json/.toml file (Ctrl+O) to manage decks.",
                None,
            );
            return;
        };

        if let Some(deck_id) = self.selected_deck
            && let Some(player) = tournament.get_registered_player(deck_id)
        {
            detail::render_deck_detail(
                frame,
                area,
                tournament,
                player,
                detail::DetailRenderArgs {
                    active_tab: self.detail_tab,
                    paginator: &self.detail_paginator,
                    cursor: self.detail_cursor,
                    scroll: self.detail_scroll,
                },
            );
        } else {
            list::render_decks_list(frame, area, self, tournament);
        }

        if let Some(editor) = &self.editor {
            editor.render(frame, area, tournament);
        }
    }
}
