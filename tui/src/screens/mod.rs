pub mod decks;
pub mod history;
pub mod import;
pub mod overview;
pub mod play;
pub mod settings;

use commander_tournament_core::{
    config::{game::GameConfig, matchmaker::MatchmakerConfig},
    game::record::GameRecord,
    player::{PlayerId, info::PlayerInfo},
    tournament::Tournament,
};
use crossterm::event::KeyEvent;
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
};
use strum::VariantArray;

use crate::{
    models::tournament::TournamentModel,
    theme::{COLORS, button_span, color, mantle_style, pill_span},
};

use self::{
    decks::{DecksOut, DecksState},
    history::{MatchHistoryOut, MatchHistoryState},
    import::{ImportOut, ImportState},
    overview::{OverviewOut, OverviewState},
    play::{PlayOut, PlayState, PodMode},
    settings::{SettingsOut, SettingsState},
};

#[derive(
    Debug, Clone, Copy, Default, strum::VariantArray, derive_more::Display, PartialEq, Eq, PartialOrd, Ord,
)]
pub enum ScreenKind {
    #[default]
    Overview,
    Play,
    Decks,
    #[display("Match History")]
    MatchHistory,
    Settings,
}

impl ScreenKind {
    #[must_use]
    pub const fn short_tag(self) -> &'static str {
        match self {
            Self::Overview => "1",
            Self::Play => "2",
            Self::Decks => "3",
            Self::MatchHistory => "4",
            Self::Settings => "5",
        }
    }

    #[must_use]
    pub const fn collapsed_icon(self) -> &'static str {
        match self {
            Self::Overview => "OVR",
            Self::Play => "PLY",
            Self::Decks => "DCK",
            Self::MatchHistory => "HIS",
            Self::Settings => "SET",
        }
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct LayoutRegions {
    pub sidebar_toggle: Rect,
    pub nav_items: [(ScreenKind, Rect); 5],
    pub btn_new: Rect,
    pub btn_open: Rect,
    pub btn_save: Rect,
    pub btn_save_as: Rect,
    pub btn_import: Rect,
}

#[derive(Debug)]
pub enum AppViewOut {
    None,
    OpenImportBrowser,
    ImportGames {
        source: Box<Tournament>,
        prepend: bool,
    },
    RecordGame {
        record: Box<GameRecord>,
        generate_next: bool,
    },
    RegisterDeck(PlayerInfo),
    UpdateDeck(PlayerId, PlayerInfo),
    DeleteDeck(PlayerId),
    MergeDecks {
        target: PlayerId,
        other: PlayerId,
    },
    DeleteGame(usize),
    SaveGameConfig(GameConfig),
    SaveMatchmakerConfig(MatchmakerConfig),
    ReloadRatings,
}

#[derive(Debug, Default)]
pub struct AppView {
    pub sidebar_collapsed: bool,
    pub screen: ScreenKind,
    pub import_open: bool,
    pub overview: OverviewState,
    pub play: PlayState,
    pub decks: DecksState,
    pub history: MatchHistoryState,
    pub settings: SettingsState,
    pub import: ImportState,
    pub regions: LayoutRegions,
}

impl AppView {
    pub fn reset_on_file_change(&mut self) {
        self.import_open = false;
        self.overview.reset_on_file_change();
        self.play.reset_on_file_change();
        self.decks.reset_on_file_change();
        self.history.reset_on_file_change();
        self.settings.reset_on_file_change();
        self.import.reset_on_file_change();
    }

    pub const fn set_screen(&mut self, screen: ScreenKind) {
        self.screen = screen;
        self.import_open = false;
    }

    pub const fn toggle_sidebar(&mut self) {
        self.sidebar_collapsed = !self.sidebar_collapsed;
    }

    pub const fn open_import(&mut self) {
        self.import_open = true;
    }

    pub const fn close_import(&mut self) {
        self.import_open = false;
    }

    #[must_use]
    pub const fn is_capturing_text(&self) -> bool {
        if self.import_open {
            return false;
        }
        match self.screen {
            ScreenKind::Overview => self.overview.is_capturing_text(),
            ScreenKind::Play => self.play.is_capturing_text(),
            ScreenKind::Decks => self.decks.is_capturing_text(),
            ScreenKind::MatchHistory => self.history.is_capturing_text(),
            ScreenKind::Settings => self.settings.is_capturing_text(),
        }
    }

    #[must_use]
    pub const fn is_modal_open(&self) -> bool {
        if self.import_open {
            return false;
        }
        match self.screen {
            ScreenKind::Overview | ScreenKind::Settings => false,
            ScreenKind::Play => self.play.is_modal_open(),
            ScreenKind::Decks => self.decks.is_modal_open(),
            ScreenKind::MatchHistory => self.history.is_modal_open(),
        }
    }

    #[must_use]
    pub const fn wants_number_keys(&self) -> bool {
        !self.import_open
            && matches!(self.screen, ScreenKind::Play)
            && (self.play.current_matchup.is_some() || matches!(self.play.mode, PodMode::Manual))
    }

    pub fn handle_key(&mut self, key: KeyEvent, tournament: Option<&Tournament>) -> AppViewOut {
        if self.import_open {
            return match self.import.handle_key(key, tournament) {
                ImportOut::None => AppViewOut::None,
                ImportOut::OpenFileBrowser => AppViewOut::OpenImportBrowser,
                ImportOut::Close => {
                    self.import_open = false;
                    AppViewOut::None
                }
                ImportOut::Apply { source, prepend } => {
                    self.import_open = false;
                    self.screen = ScreenKind::MatchHistory;
                    AppViewOut::ImportGames { source, prepend }
                }
            };
        }

        match self.screen {
            ScreenKind::Overview => match self.overview.handle_key(key, tournament) {
                OverviewOut::None => AppViewOut::None,
                OverviewOut::InspectDeck(id) => {
                    self.screen = ScreenKind::Decks;
                    self.decks.open_detail(id);
                    AppViewOut::None
                }
                OverviewOut::GoToPlay => {
                    self.screen = ScreenKind::Play;
                    AppViewOut::None
                }
            },
            ScreenKind::Play => match self.play.handle_key(key, tournament) {
                PlayOut::None => AppViewOut::None,
                PlayOut::RecordGame {
                    record,
                    generate_next,
                } => AppViewOut::RecordGame {
                    record,
                    generate_next,
                },
                PlayOut::InspectDeck(id) => {
                    self.screen = ScreenKind::Decks;
                    self.decks.open_detail(id);
                    AppViewOut::None
                }
            },
            ScreenKind::Decks => match self.decks.handle_key(key, tournament) {
                DecksOut::None => AppViewOut::None,
                DecksOut::RegisterDeck(info) => AppViewOut::RegisterDeck(info),
                DecksOut::UpdateDeck(id, info) => AppViewOut::UpdateDeck(id, info),
                DecksOut::DeleteDeck(id) => AppViewOut::DeleteDeck(id),
                DecksOut::MergeDecks { target, other } => AppViewOut::MergeDecks { target, other },
                DecksOut::PracticeDeck(id) => {
                    self.screen = ScreenKind::Play;
                    if let Some(t) = tournament {
                        self.play.practice_deck(id, t);
                    }
                    AppViewOut::None
                }
            },
            ScreenKind::MatchHistory => match self.history.handle_key(key, tournament) {
                MatchHistoryOut::None => AppViewOut::None,
                MatchHistoryOut::DeleteGame(gid) => AppViewOut::DeleteGame(gid),
                MatchHistoryOut::OpenImport => {
                    self.import_open = true;
                    AppViewOut::None
                }
            },
            ScreenKind::Settings => match self.settings.handle_key(key, tournament) {
                SettingsOut::None => AppViewOut::None,
                SettingsOut::SaveGameConfig(cfg) => AppViewOut::SaveGameConfig(cfg),
                SettingsOut::SaveMatchmakerConfig(cfg) => AppViewOut::SaveMatchmakerConfig(cfg),
                SettingsOut::ReloadRatings => AppViewOut::ReloadRatings,
            },
        }
    }

    pub fn scroll_mouse(&mut self, down: bool, tournament: Option<&Tournament>) {
        if self.import_open {
            return;
        }
        match self.screen {
            ScreenKind::Overview => self.overview.scroll_mouse(down, tournament),
            ScreenKind::Decks => self.decks.scroll_mouse(down, tournament),
            ScreenKind::MatchHistory => self.history.scroll_mouse(down, tournament),
            ScreenKind::Settings => self.settings.scroll_mouse(down),
            ScreenKind::Play => {}
        }
    }

    pub fn render(&mut self, frame: &mut Frame, area: Rect, context: &TournamentModel) {
        let collapsed = self.sidebar_collapsed || area.width < 70;
        let sidebar_width = if collapsed { 7 } else { 22 };

        let outer = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(sidebar_width), Constraint::Min(1)])
            .split(area);

        if let Some(&sidebar_rect) = outer.first() {
            self.render_sidebar(frame, sidebar_rect, collapsed);
        }

        if let Some(&main_rect) = outer.get(1) {
            let main_chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Length(3), Constraint::Min(1), Constraint::Length(1)])
                .split(main_rect);

            if let Some(&topbar_rect) = main_chunks.first() {
                self.render_topbar(frame, topbar_rect, context);
            }

            if let Some(&body_rect) = main_chunks.get(1) {
                let tournament = context.tournament();
                if self.import_open {
                    self.import.render(frame, body_rect, tournament);
                } else {
                    match self.screen {
                        ScreenKind::Overview => self.overview.render(frame, body_rect, tournament),
                        ScreenKind::Play => self.play.render(frame, body_rect, tournament),
                        ScreenKind::Decks => self.decks.render(frame, body_rect, tournament),
                        ScreenKind::MatchHistory => self.history.render(frame, body_rect, tournament),
                        ScreenKind::Settings => self.settings.render(frame, body_rect, tournament),
                    }
                }
            }

            if let Some(&footer_rect) = main_chunks.get(2) {
                self.render_footer(frame, footer_rect);
            }
        }
    }

    fn render_sidebar(&mut self, frame: &mut Frame, area: Rect, collapsed: bool) {
        let block = Block::default()
            .borders(Borders::RIGHT)
            .border_style(Style::new().fg(color(COLORS.surface1)))
            .style(mantle_style());
        let inner = block.inner(area);
        frame.render_widget(block, area);

        if inner.height < 2 || inner.width < 2 {
            return;
        }

        let header_rect = Rect::new(inner.x, inner.y, inner.width, 1);
        self.regions.sidebar_toggle = header_rect;
        let header_line = if collapsed {
            Line::from(Span::styled(
                " [»] ",
                Style::new().fg(color(COLORS.blue)).add_modifier(Modifier::BOLD),
            ))
        } else {
            Line::from(vec![
                Span::styled(
                    " Goldfish Lab ",
                    Style::new().fg(color(COLORS.text)).add_modifier(Modifier::BOLD),
                ),
                Span::styled("[B]", Style::new().fg(color(COLORS.overlay1))),
            ])
        };
        frame.render_widget(Paragraph::new(header_line).style(mantle_style()), header_rect);

        let sep_y = inner.y + 1;
        if sep_y < inner.y + inner.height {
            let sep_rect = Rect::new(inner.x, sep_y, inner.width, 1);
            frame.render_widget(
                Paragraph::new("─".repeat(usize::from(inner.width)))
                    .style(Style::new().fg(color(COLORS.surface1)).bg(color(COLORS.mantle))),
                sep_rect,
            );
        }

        for (idx, &screen) in ScreenKind::VARIANTS.iter().enumerate() {
            let row_y = inner.y + 2 + u16::try_from(idx).unwrap_or(0);
            if row_y >= inner.y + inner.height {
                continue;
            }
            let rect = Rect::new(inner.x, row_y, inner.width, 1);
            if let Some(slot) = self.regions.nav_items.get_mut(idx) {
                *slot = (screen, rect);
            }

            let active = !self.import_open && screen == self.screen;
            let row_style = if active {
                Style::new()
                    .bg(color(COLORS.surface1))
                    .fg(color(COLORS.blue))
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::new().bg(color(COLORS.mantle)).fg(color(COLORS.subtext1))
            };

            let label = if collapsed {
                format!(" {}", screen.collapsed_icon())
            } else {
                format!(" {} {}", screen.short_tag(), screen)
            };
            frame.render_widget(Paragraph::new(label).style(row_style), rect);
        }
    }

    fn render_topbar(&mut self, frame: &mut Frame, area: Rect, context: &TournamentModel) {
        let block = Block::default()
            .borders(Borders::BOTTOM)
            .border_style(Style::new().fg(color(COLORS.surface1)))
            .style(mantle_style());
        let inner = block.inner(area);
        frame.render_widget(block, area);

        if inner.height == 0 || inner.width == 0 {
            return;
        }

        let (status_label, status_accent) = if context.tournament().is_none() {
            ("No File", COLORS.overlay1)
        } else if context.modified() {
            ("Unsaved", COLORS.yellow)
        } else {
            ("Saved", COLORS.green)
        };

        let title = if self.import_open {
            "Import Games".to_owned()
        } else {
            self.screen.to_string()
        };

        let mut left_spans = vec![
            Span::styled(
                format!(" {title} "),
                Style::new().fg(color(COLORS.text)).add_modifier(Modifier::BOLD),
            ),
            pill_span(status_label, status_accent),
        ];

        if let Some(path) = context.save_path()
            && let Some(fname) = path.file_name()
        {
            left_spans.push(Span::styled(
                format!("  {}", fname.to_string_lossy()),
                Style::new().fg(color(COLORS.subtext0)),
            ));
        }

        let has_file = context.tournament().is_some();

        let row_rect = Rect::new(inner.x, inner.y, inner.width, 1);
        let right_labels = [
            ("New (^N)", true, false),
            ("Open (^O)", true, false),
            ("Save (^S)", has_file, false),
            ("Save As (F2)", has_file, false),
            ("Import (^I)", true, true),
        ];

        let total_btn_width: u16 = right_labels
            .iter()
            .map(|(lbl, _, _)| u16::try_from(lbl.len() + 5).unwrap_or(12))
            .sum();

        if inner.width > total_btn_width + 20 {
            let split = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Min(10), Constraint::Length(total_btn_width)])
                .split(row_rect);

            if let Some(&left_rect) = split.first() {
                frame.render_widget(
                    Paragraph::new(Line::from(left_spans)).style(mantle_style()),
                    left_rect,
                );
            }

            if let Some(&right_rect) = split.get(1) {
                let mut x = right_rect.x;
                let mut right_spans = Vec::new();
                for (idx, (lbl, enabled, primary)) in right_labels.iter().enumerate() {
                    let span = button_span(lbl, *primary, *enabled, false);
                    let w = u16::try_from(span.content.chars().count()).unwrap_or(10);
                    let btn_rect = Rect::new(x, right_rect.y, w, 1);
                    match idx {
                        0 => self.regions.btn_new = btn_rect,
                        1 => self.regions.btn_open = btn_rect,
                        2 => self.regions.btn_save = btn_rect,
                        3 => self.regions.btn_save_as = btn_rect,
                        4 => self.regions.btn_import = btn_rect,
                        _ => {}
                    }
                    x = x.saturating_add(w + 1);
                    right_spans.push(span);
                    right_spans.push(Span::raw(" "));
                }
                frame.render_widget(
                    Paragraph::new(Line::from(right_spans)).style(mantle_style()),
                    right_rect,
                );
            }
        } else {
            frame.render_widget(
                Paragraph::new(Line::from(left_spans)).style(mantle_style()),
                row_rect,
            );
        }
    }

    fn render_footer(&self, frame: &mut Frame, area: Rect) {
        let context_hint = if self.import_open {
            "o: Choose File  a/p: Append/Prepend  Enter: Apply Import  Esc: Back"
        } else {
            match self.screen {
                ScreenKind::Overview => {
                    "Tab: Analytics  /: Search  f: Bracket  p/a: Precons/Archived  j/k: Select  Enter: Inspect"
                }
                ScreenKind::Play => {
                    "Tab: Mode  m: Rule  o: Pool  p: Pick Deck  g: Generate  1-4/Space: Winner  c/n: Confirm"
                }
                ScreenKind::Decks => {
                    if self.decks.selected_deck.is_some() {
                        "Tab: Sub-tab  e: Edit  p: Practice  m: Moxfield  Esc: Back to Decks"
                    } else {
                        "/: Search  n: New Deck  e: Edit  Enter: Detail  f/t/s/S: Filter/Sort  w/u/b/r/g: Colors"
                    }
                }
                ScreenKind::MatchHistory => {
                    "d/D: Deck Filter  /: Search  s: Sort  x: Delete Game  i: Import  [ / ]: Page"
                }
                ScreenKind::Settings => {
                    "↑/↓: Navigate  Enter/Space: Edit or Activate  S: Save Section  Ctrl+S: Save File"
                }
            }
        };

        let line = Line::from(vec![
            Span::styled(
                format!(" {context_hint} "),
                Style::new().fg(color(COLORS.subtext0)),
            ),
            Span::styled("  |  ?: Help  q: Quit", Style::new().fg(color(COLORS.blue))),
        ]);
        frame.render_widget(Paragraph::new(line).style(mantle_style()), area);
    }
}
