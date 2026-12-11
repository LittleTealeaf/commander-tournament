pub mod analytics;
pub mod leaderboard;

use commander_tournament_core::{
    player::{PlayerId, bracket::Bracket},
    tournament::Tournament,
};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
};
use strum::VariantArray;

use crate::{
    theme::{COLORS, card_block, color, segment_span, surface_style},
    widgets::{Paginator, TextInput},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, strum::VariantArray, derive_more::Display)]
pub enum OverviewTab {
    #[default]
    Leaderboard,
    Analytics,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, derive_more::Display)]
pub enum OverviewBracketFilter {
    #[default]
    #[display("All Brackets")]
    All,
    #[display("{}", _0.short_label())]
    Bracket(Bracket),
}

impl OverviewBracketFilter {
    #[must_use]
    pub fn all_options() -> Vec<Self> {
        let mut opts = Vec::with_capacity(Bracket::VARIANTS.len() + 1);
        opts.push(Self::All);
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverviewOut {
    None,
    InspectDeck(PlayerId),
    GoToPlay,
}

#[derive(Debug)]
pub struct OverviewState {
    pub tab: OverviewTab,
    pub search: TextInput,
    pub search_focused: bool,
    pub bracket_filter: OverviewBracketFilter,
    pub include_precons: bool,
    pub include_archived: bool,
    pub paginator: Paginator,
    pub selected_row: usize,
    pub analytics_scroll: u16,
}

impl Default for OverviewState {
    fn default() -> Self {
        Self {
            tab: OverviewTab::Leaderboard,
            search: TextInput::new(),
            search_focused: false,
            bracket_filter: OverviewBracketFilter::All,
            include_precons: true,
            include_archived: false,
            paginator: Paginator::compact(),
            selected_row: 0,
            analytics_scroll: 0,
        }
    }
}

impl OverviewState {
    pub const fn reset_on_file_change(&mut self) {
        self.paginator.reset();
        self.selected_row = 0;
        self.analytics_scroll = 0;
        self.search_focused = false;
    }

    #[must_use]
    pub const fn is_capturing_text(&self) -> bool {
        self.search_focused
    }

    pub fn set_search<S: Into<String>>(&mut self, query: S) {
        self.search.set_value(query);
        self.paginator.reset();
        self.selected_row = 0;
    }

    pub fn clear_filters(&mut self) {
        self.search.clear();
        self.bracket_filter = OverviewBracketFilter::All;
        self.paginator.reset();
        self.selected_row = 0;
        self.search_focused = false;
    }

    pub fn handle_key(&mut self, key: KeyEvent, tournament: Option<&Tournament>) -> OverviewOut {
        let Some(tournament) = tournament else {
            return OverviewOut::None;
        };

        if self.search_focused {
            match key.code {
                KeyCode::Esc | KeyCode::Enter => {
                    self.search_focused = false;
                }
                _ => {
                    if self.search.handle_key(key) {
                        self.paginator.reset();
                        self.selected_row = 0;
                    }
                }
            }
            return OverviewOut::None;
        }

        match key.code {
            KeyCode::Tab | KeyCode::BackTab => {
                self.tab = match self.tab {
                    OverviewTab::Leaderboard => OverviewTab::Analytics,
                    OverviewTab::Analytics => OverviewTab::Leaderboard,
                };
                OverviewOut::None
            }
            KeyCode::Char('p') => {
                self.include_precons = !self.include_precons;
                self.paginator.reset();
                self.selected_row = 0;
                OverviewOut::None
            }
            KeyCode::Char('a') => {
                self.include_archived = !self.include_archived;
                self.paginator.reset();
                self.selected_row = 0;
                OverviewOut::None
            }
            _ => match self.tab {
                OverviewTab::Leaderboard => self.handle_leaderboard_key(key, tournament),
                OverviewTab::Analytics => {
                    match key.code {
                        KeyCode::Down | KeyCode::Char('j') => {
                            self.analytics_scroll = self.analytics_scroll.saturating_add(1);
                        }
                        KeyCode::Up | KeyCode::Char('k') => {
                            self.analytics_scroll = self.analytics_scroll.saturating_sub(1);
                        }
                        KeyCode::PageDown => {
                            self.analytics_scroll = self.analytics_scroll.saturating_add(6);
                        }
                        KeyCode::PageUp => {
                            self.analytics_scroll = self.analytics_scroll.saturating_sub(6);
                        }
                        KeyCode::Home => self.analytics_scroll = 0,
                        _ => {}
                    }
                    OverviewOut::None
                }
            },
        }
    }

    fn handle_leaderboard_key(&mut self, key: KeyEvent, tournament: &Tournament) -> OverviewOut {
        if tournament.games().is_empty() && tournament.players().is_empty() {
            if matches!(key.code, KeyCode::Char('g') | KeyCode::Enter) {
                return OverviewOut::GoToPlay;
            }
            return OverviewOut::None;
        }

        let ranked = leaderboard::filtered_leaderboard(self, tournament);
        let total = ranked.len();
        let (skip, take) = self.paginator.slice_bounds(total);
        let page_count = total.saturating_sub(skip).min(take);

        if self.paginator.handle_key(key, total) {
            self.selected_row = 0;
            return OverviewOut::None;
        }

        match key.code {
            KeyCode::Char('/') => {
                self.search_focused = true;
            }
            KeyCode::Char('f') => {
                self.bracket_filter = self.bracket_filter.next();
                self.paginator.reset();
                self.selected_row = 0;
            }
            KeyCode::Char('c') => {
                self.clear_filters();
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
            KeyCode::Home => {
                self.selected_row = 0;
            }
            KeyCode::End => {
                self.selected_row = page_count.saturating_sub(1);
            }
            KeyCode::Enter => {
                if let Some(player) = ranked.get(skip + self.selected_row) {
                    return OverviewOut::InspectDeck(player.id());
                }
            }
            _ => {}
        }

        OverviewOut::None
    }

    pub fn scroll_mouse(&mut self, down: bool, tournament: Option<&Tournament>) {
        match self.tab {
            OverviewTab::Analytics => {
                if down {
                    self.analytics_scroll = self.analytics_scroll.saturating_add(2);
                } else {
                    self.analytics_scroll = self.analytics_scroll.saturating_sub(2);
                }
            }
            OverviewTab::Leaderboard => {
                let Some(t) = tournament else {
                    return;
                };
                let ranked = leaderboard::filtered_leaderboard(self, t);
                let total = ranked.len();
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
    }

    pub fn render(&self, frame: &mut Frame, area: Rect, tournament: Option<&Tournament>) {
        let Some(tournament) = tournament else {
            render_empty_box(
                frame,
                area,
                "No tournament file open",
                "Create a new file (Ctrl+N) or open an existing .ron/.json/.toml file (Ctrl+O).",
                None,
            );
            return;
        };

        let kpi_height = if area.width >= 96 { 4 } else { 8 };
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(kpi_height),
                Constraint::Length(2),
                Constraint::Min(1),
            ])
            .split(area);

        if let Some(&kpi_rect) = chunks.first() {
            render_kpi_strip(frame, kpi_rect, tournament);
        }

        if let Some(&sub_rect) = chunks.get(1) {
            render_sub_header(frame, sub_rect, self);
        }

        if let Some(&body_rect) = chunks.get(2) {
            match self.tab {
                OverviewTab::Leaderboard => {
                    leaderboard::render_leaderboard(frame, body_rect, self, tournament);
                }
                OverviewTab::Analytics => analytics::render_analytics(frame, body_rect, self, tournament),
            }
        }
    }
}

pub fn render_empty_box(frame: &mut Frame, area: Rect, title: &str, subtitle: &str, cta: Option<&str>) {
    let block = card_block(title, false);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut lines = vec![
        Line::raw(""),
        Line::from(Span::styled(
            title.to_owned(),
            Style::new().fg(color(COLORS.text)).add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            subtitle.to_owned(),
            Style::new().fg(color(COLORS.subtext0)),
        )),
    ];
    if let Some(action) = cta {
        lines.push(Line::raw(""));
        lines.push(Line::from(Span::styled(
            format!(" [{action}] "),
            Style::new()
                .fg(color(COLORS.crust))
                .bg(color(COLORS.blue))
                .add_modifier(Modifier::BOLD),
        )));
    }
    frame.render_widget(
        Paragraph::new(lines)
            .alignment(ratatui::layout::Alignment::Center)
            .wrap(Wrap { trim: true })
            .style(surface_style()),
        inner,
    );
}

fn render_kpi_strip(frame: &mut Frame, area: Rect, tournament: &Tournament) {
    let total_decks = tournament.players().len();
    let active_decks = tournament
        .players()
        .values()
        .filter(|info| !info.is_archived())
        .count();
    let total_games = tournament.games().len();

    let top_deck = tournament
        .registered_players()
        .filter(|p| !p.info().is_archived())
        .max_by(|a, b| a.stats().elo().total_cmp(&b.stats().elo()));

    let (top_value, top_sub) = top_deck.map_or_else(
        || ("—".to_owned(), "No decks yet".to_owned()),
        |p| (format!("{:.1}", p.stats().elo()), p.info().display_name()),
    );

    let calibration = tournament.game_config().calibration_games;
    let calibrated = tournament
        .registered_players()
        .filter(|p| !p.info().is_archived() && p.stats().games() >= calibration)
        .count();

    let cards = [
        (
            "Active Decks",
            active_decks.to_string(),
            format!("{total_decks} total registered"),
            COLORS.blue,
        ),
        (
            "Goldfish Games",
            total_games.to_string(),
            "Recorded 4-player pods".to_owned(),
            COLORS.sapphire,
        ),
        ("Top Rated Deck", top_value, top_sub, COLORS.green),
        (
            "Calibrated Decks",
            format!("{calibrated} / {active_decks}"),
            format!("Threshold: {calibration} games"),
            COLORS.mauve,
        ),
    ];

    if area.width >= 96 {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(25),
                Constraint::Percentage(25),
                Constraint::Percentage(25),
                Constraint::Percentage(25),
            ])
            .split(area);
        for (idx, (label, val, sub, accent)) in cards.into_iter().enumerate() {
            if let Some(&rect) = cols.get(idx) {
                render_kpi_card(frame, rect, label, &val, &sub, accent);
            }
        }
    } else {
        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(area);
        for row_idx in 0..2 {
            if let Some(&row_rect) = rows.get(row_idx) {
                let cols = Layout::default()
                    .direction(Direction::Horizontal)
                    .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
                    .split(row_rect);
                for col_idx in 0..2 {
                    if let (Some((label, val, sub, accent)), Some(&rect)) =
                        (cards.get(row_idx * 2 + col_idx), cols.get(col_idx))
                    {
                        render_kpi_card(frame, rect, label, val, sub, *accent);
                    }
                }
            }
        }
    }
}

fn render_kpi_card(
    frame: &mut Frame,
    area: Rect,
    label: &str,
    value: &str,
    subtitle: &str,
    accent: catppuccin::Color,
) {
    let block = card_block(label, false);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let lines = vec![
        Line::from(Span::styled(
            value.to_owned(),
            Style::new().fg(color(accent)).add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            subtitle.to_owned(),
            Style::new().fg(color(COLORS.subtext1)),
        )),
    ];
    frame.render_widget(Paragraph::new(lines).style(surface_style()), inner);
}

fn render_sub_header(frame: &mut Frame, area: Rect, state: &OverviewState) {
    let mut spans = Vec::new();
    for tab in OverviewTab::VARIANTS {
        spans.push(segment_span(&tab.to_string(), *tab == state.tab));
        spans.push(Span::raw(" "));
    }
    spans.push(Span::styled("(Tab)   ", Style::new().fg(color(COLORS.overlay1))));

    let precons_box = if state.include_precons { "[x]" } else { "[ ]" };
    let archived_box = if state.include_archived { "[x]" } else { "[ ]" };
    spans.push(Span::styled(
        format!("{precons_box} Include precons (p)   {archived_box} Include archived (a)"),
        Style::new().fg(color(COLORS.subtext1)),
    ));

    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::new().bg(color(COLORS.crust))),
        area,
    );
}
