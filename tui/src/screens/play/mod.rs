pub mod pod;
pub mod pool;

use commander_tournament_core::{
    game::{matchup::Matchup, next_mode::NextPlayerMode, record::GameRecord},
    player::{PlayerId, info::PlayerInfo},
    tournament::Tournament,
};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};
use strum::VariantArray;

use crate::{
    services::system::open_link,
    theme::{COLORS, button_span, card_block, color, pill_span, segment_span, surface_style},
    widgets::{DeckPicker, DeckPickerModal, DeckPickerOut},
};

pub use self::pool::{NextPoolPicker, PoolBracketFilter, PoolSortField, PoolTagFilter};
use super::overview::render_empty_box;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, strum::VariantArray, derive_more::Display)]
pub enum PodMode {
    #[default]
    #[display("Auto-Next Balanced Pod")]
    AutoNext,
    #[display("Target Deck Practice")]
    TargetDeck,
    #[display("Manual Pod")]
    Manual,
}

impl PodMode {
    #[must_use]
    pub fn next(self) -> Self {
        let idx = Self::VARIANTS.iter().position(|&m| m == self).unwrap_or(0);
        Self::VARIANTS
            .get((idx + 1) % Self::VARIANTS.len())
            .copied()
            .unwrap_or(Self::AutoNext)
    }

    #[must_use]
    pub fn prev(self) -> Self {
        let idx = Self::VARIANTS.iter().position(|&m| m == self).unwrap_or(0);
        let prev_idx = if idx == 0 {
            Self::VARIANTS.len() - 1
        } else {
            idx - 1
        };
        Self::VARIANTS.get(prev_idx).copied().unwrap_or(Self::AutoNext)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayPickerTarget {
    TargetDeck,
    ManualSeat(usize),
}

#[derive(Debug)]
pub enum PlayOut {
    None,
    RecordGame {
        record: Box<GameRecord>,
        generate_next: bool,
    },
    InspectDeck(PlayerId),
}

#[derive(Debug)]
pub struct PlayState {
    pub mode: PodMode,
    pub next_mode: NextPlayerMode,
    pub next_pool: NextPoolPicker,
    pub target_picker: DeckPicker,
    pub manual_pickers: [DeckPicker; 4],
    pub manual_focus: usize,
    pub picker_modal: Option<(PlayPickerTarget, DeckPickerModal)>,
    pub current_matchup: Option<Matchup>,
    pub current_target: Option<PlayerId>,
    pub focused_seat: usize,
    pub selected_winner: Option<usize>,
    pub error: Option<String>,
}

impl Default for PlayState {
    fn default() -> Self {
        Self {
            mode: PodMode::AutoNext,
            next_mode: NextPlayerMode::Default,
            next_pool: NextPoolPicker::default(),
            target_picker: DeckPicker::active_only("Search target deck..."),
            manual_pickers: core::array::from_fn(|_| DeckPicker::active_only("Search deck...")),
            manual_focus: 0,
            picker_modal: None,
            current_matchup: None,
            current_target: None,
            focused_seat: 0,
            selected_winner: None,
            error: None,
        }
    }
}

impl PlayState {
    pub fn reset_on_file_change(&mut self) {
        self.current_matchup = None;
        self.current_target = None;
        self.selected_winner = None;
        self.focused_seat = 0;
        self.error = None;
        self.picker_modal = None;
        self.next_pool.close();
        self.next_pool.clear_selection();
        self.target_picker.clear();
        for picker in &mut self.manual_pickers {
            picker.clear();
        }
    }

    #[must_use]
    pub const fn is_modal_open(&self) -> bool {
        self.next_pool.is_open() || self.picker_modal.is_some()
    }

    #[must_use]
    pub const fn is_capturing_text(&self) -> bool {
        self.next_pool.is_capturing_text() || self.picker_modal.is_some()
    }

    #[must_use]
    pub fn next_auto_player(&self, tournament: &Tournament) -> Option<PlayerId> {
        let pool = self.next_pool.effective_pool(tournament);
        if pool.is_empty() {
            tournament.matchmaker().next_player(self.next_mode)
        } else {
            tournament.matchmaker().next_from_pool(self.next_mode, &pool)
        }
    }

    pub fn practice_deck(&mut self, id: PlayerId, tournament: &Tournament) {
        self.mode = PodMode::TargetDeck;
        self.target_picker.set_selected(Some(id));
        self.generate_pod(tournament);
    }

    pub fn set_mode(&mut self, mode: PodMode) {
        self.mode = mode;
        self.error = None;
    }

    pub fn set_next_mode(&mut self, next_mode: NextPlayerMode) {
        self.next_mode = next_mode;
        self.error = None;
    }

    pub fn cycle_next_mode(&mut self) {
        let idx = NextPlayerMode::VARIANTS
            .iter()
            .position(|&m| m == self.next_mode)
            .unwrap_or(0);
        if let Some(&next) = NextPlayerMode::VARIANTS.get((idx + 1) % NextPlayerMode::VARIANTS.len()) {
            self.set_next_mode(next);
        }
    }

    pub fn generate_pod(&mut self, tournament: &Tournament) {
        self.error = None;
        self.selected_winner = None;
        self.focused_seat = 0;

        let (result, target_id) = match self.mode {
            PodMode::AutoNext => {
                if let Some(next_id) = self.next_auto_player(tournament) {
                    (tournament.matchmaker().create_match(next_id), None)
                } else {
                    self.error = Some("No eligible active decks available for auto-next.".to_owned());
                    return;
                }
            }
            PodMode::TargetDeck => {
                if let Some(target_id) = self.target_picker.selected() {
                    (tournament.matchmaker().create_match(target_id), Some(target_id))
                } else {
                    self.error = Some("Select a target deck first.".to_owned());
                    return;
                }
            }
            PodMode::Manual => {
                let seats = self.manual_pickers.each_ref().map(DeckPicker::selected);
                let [Some(a), Some(b), Some(c), Some(d)] = seats else {
                    self.error = Some("Select a deck for all 4 seats.".to_owned());
                    return;
                };
                (tournament.create_match([a, b, c, d]), None)
            }
        };

        match result {
            Ok(matchup) => {
                self.current_matchup = Some(matchup);
                self.current_target = target_id;
            }
            Err(err) => {
                self.error = Some(err.to_string());
            }
        }
    }

    pub fn clear_pod(&mut self) {
        self.current_matchup = None;
        self.current_target = None;
        self.selected_winner = None;
        self.focused_seat = 0;
        self.error = None;
    }

    pub const fn select_winner(&mut self, seat_idx: usize) {
        if seat_idx < 4 {
            self.selected_winner = Some(seat_idx);
        }
    }

    pub const fn clear_winner(&mut self) {
        self.selected_winner = None;
    }

    pub fn confirm_result(&mut self, generate_next: bool) -> PlayOut {
        let Some(seat_idx) = self.selected_winner else {
            return PlayOut::None;
        };
        let Some(matchup) = self.current_matchup.take() else {
            return PlayOut::None;
        };
        self.current_target = None;
        let Some(winner_id) = matchup.ids().get(seat_idx).copied() else {
            return PlayOut::None;
        };
        self.selected_winner = None;
        self.focused_seat = 0;

        match matchup.record(winner_id) {
            Ok(record) => PlayOut::RecordGame {
                record: Box::new(record),
                generate_next,
            },
            Err(err) => {
                self.error = Some(err.to_string());
                PlayOut::None
            }
        }
    }

    fn open_all_goldfish(&self, tournament: &Tournament) {
        let Some(matchup) = &self.current_matchup else {
            return;
        };
        for id in matchup.ids() {
            if let Some(url) = tournament
                .get_player_info(&id)
                .and_then(PlayerInfo::moxfield_goldfish_link)
                && let Err(err) = open_link(&url)
            {
                log::warn!("Failed to open Moxfield goldfish link {url}: {err}");
            }
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent, tournament: Option<&Tournament>) -> PlayOut {
        let Some(tournament) = tournament else {
            return PlayOut::None;
        };

        if self.next_pool.is_open() {
            self.next_pool.handle_key(key, tournament);
            return PlayOut::None;
        }

        if let Some((target, mut modal)) = self.picker_modal.take() {
            match modal.handle_key(key) {
                Some(DeckPickerOut::Selected(id)) => match target {
                    PlayPickerTarget::TargetDeck => self.target_picker.set_selected(Some(id)),
                    PlayPickerTarget::ManualSeat(idx) => {
                        if let Some(picker) = self.manual_pickers.get_mut(idx) {
                            picker.set_selected(Some(id));
                        }
                    }
                },
                Some(DeckPickerOut::Cancelled) => {}
                None => {
                    self.picker_modal = Some((target, modal));
                }
            }
            return PlayOut::None;
        }

        match key.code {
            KeyCode::Tab => {
                self.set_mode(self.mode.next());
                return PlayOut::None;
            }
            KeyCode::BackTab => {
                self.set_mode(self.mode.prev());
                return PlayOut::None;
            }
            KeyCode::Char('g') => {
                self.generate_pod(tournament);
                return PlayOut::None;
            }
            _ => {}
        }

        match self.mode {
            PodMode::AutoNext => match key.code {
                KeyCode::Char('m') => {
                    self.cycle_next_mode();
                    return PlayOut::None;
                }
                KeyCode::Char('o') => {
                    self.next_pool.toggle_open();
                    return PlayOut::None;
                }
                KeyCode::Char('X') => {
                    self.next_pool.clear_selection();
                    return PlayOut::None;
                }
                _ => {}
            },
            PodMode::TargetDeck => {
                if matches!(key.code, KeyCode::Char('p')) {
                    let modal = self.target_picker.open_modal("Select Target Deck", tournament);
                    self.picker_modal = Some((PlayPickerTarget::TargetDeck, modal));
                    return PlayOut::None;
                }
            }
            PodMode::Manual => {
                if matches!(key.code, KeyCode::Char('p'))
                    || (self.current_matchup.is_none() && matches!(key.code, KeyCode::Enter))
                {
                    if let Some(picker) = self.manual_pickers.get(self.manual_focus) {
                        let modal = picker
                            .open_modal(format!("Select Seat {} Deck", self.manual_focus + 1), tournament);
                        self.picker_modal = Some((PlayPickerTarget::ManualSeat(self.manual_focus), modal));
                    }
                    return PlayOut::None;
                }
                if self.current_matchup.is_none() {
                    match key.code {
                        KeyCode::Left | KeyCode::Char('h') => {
                            self.manual_focus = if self.manual_focus == 0 {
                                3
                            } else {
                                self.manual_focus - 1
                            };
                            return PlayOut::None;
                        }
                        KeyCode::Right | KeyCode::Char('l') => {
                            self.manual_focus = (self.manual_focus + 1) % 4;
                            return PlayOut::None;
                        }
                        KeyCode::Char('1'..='4') => {
                            if let KeyCode::Char(c) = key.code {
                                self.manual_focus = (c as usize) - ('1' as usize);
                            }
                            return PlayOut::None;
                        }
                        _ => {}
                    }
                }
            }
        }

        if let Some(matchup) = &self.current_matchup {
            match key.code {
                KeyCode::Char('1'..='4') => {
                    if let KeyCode::Char(c) = key.code {
                        self.focused_seat = (c as usize) - ('1' as usize);
                    }
                }
                KeyCode::Left | KeyCode::Char('h') => {
                    self.focused_seat = if self.focused_seat == 0 {
                        3
                    } else {
                        self.focused_seat - 1
                    };
                }
                KeyCode::Right | KeyCode::Char('l') => {
                    self.focused_seat = (self.focused_seat + 1) % 4;
                }
                KeyCode::Up | KeyCode::Char('k' | 'j') | KeyCode::Down => {
                    self.focused_seat = (self.focused_seat + 2) % 4;
                }
                KeyCode::Char(' ' | 'w') => {
                    if self.selected_winner == Some(self.focused_seat) {
                        self.clear_winner();
                    } else {
                        self.select_winner(self.focused_seat);
                    }
                }
                KeyCode::Char('i') => {
                    if let Some(mp) = matchup.players().get(self.focused_seat) {
                        return PlayOut::InspectDeck(mp.id());
                    }
                }
                KeyCode::Char('M') => {
                    if let Some(mp) = matchup.players().get(self.focused_seat)
                        && let Some(url) = tournament
                            .get_player_info(&mp.id())
                            .and_then(PlayerInfo::moxfield_goldfish_link)
                        && let Err(err) = open_link(&url)
                    {
                        log::warn!("Failed to open Moxfield goldfish link {url}: {err}");
                    }
                }
                KeyCode::Char('O') => self.open_all_goldfish(tournament),
                KeyCode::Char('x') => self.clear_pod(),
                KeyCode::Char('c') if self.selected_winner.is_some() => {
                    return self.confirm_result(false);
                }
                KeyCode::Char('n') | KeyCode::Enter if self.selected_winner.is_some() => {
                    return self.confirm_result(true);
                }
                _ => {}
            }
        } else if self.mode == PodMode::AutoNext
            && matches!(key.code, KeyCode::Char('i'))
            && let Some(next_id) = self.next_auto_player(tournament)
        {
            return PlayOut::InspectDeck(next_id);
        }

        PlayOut::None
    }

    pub fn render(&self, frame: &mut Frame, area: Rect, tournament: Option<&Tournament>) {
        let Some(tournament) = tournament else {
            render_empty_box(
                frame,
                area,
                "No tournament file open",
                "Create a new file (Ctrl+N) or open an existing .ron/.json/.toml file (Ctrl+O) to generate pods.",
                None,
            );
            return;
        };

        let controls_height = match self.mode {
            PodMode::TargetDeck => 5,
            PodMode::AutoNext | PodMode::Manual => 6,
        };
        let err_height = if self.error.is_some() { 3 } else { 0 };

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(controls_height),
                Constraint::Length(err_height),
                Constraint::Min(1),
            ])
            .split(area);

        if let Some(&ctrl_rect) = chunks.first() {
            self.render_controls(frame, ctrl_rect, tournament);
        }

        if let (Some(err), Some(&err_rect)) = (&self.error, chunks.get(1)) {
            let block = card_block("Pod Error", false);
            let inner = block.inner(err_rect);
            frame.render_widget(block, err_rect);
            frame.render_widget(
                Paragraph::new(Span::styled(err.clone(), Style::new().fg(color(COLORS.red))))
                    .style(surface_style()),
                inner,
            );
        }

        if let Some(&pod_rect) = chunks.get(2) {
            if let Some(matchup) = &self.current_matchup {
                let refreshed = tournament
                    .update_match(matchup)
                    .unwrap_or_else(|_| matchup.clone());
                pod::render_pod_section(
                    frame,
                    pod_rect,
                    tournament,
                    &refreshed,
                    self.current_target,
                    self.selected_winner,
                    self.focused_seat,
                );
            } else {
                render_empty_box(
                    frame,
                    pod_rect,
                    "No active pod",
                    "Choose a matchmaker mode above and press g to generate a 4-deck pod.",
                    None,
                );
            }
        }

        if self.next_pool.is_open() {
            self.next_pool.render(frame, area, tournament);
        }
        if let Some((_, modal)) = &self.picker_modal {
            modal.render(frame, area);
        }
    }

    fn render_controls(&self, frame: &mut Frame, area: Rect, tournament: &Tournament) {
        let block = card_block("Matchmaker (Tab mode)", false);
        let inner = block.inner(area);
        frame.render_widget(block, area);

        let active_count = tournament
            .players()
            .values()
            .filter(|info| !info.is_archived())
            .count();

        let mut top_spans = Vec::new();
        for mode in PodMode::VARIANTS {
            top_spans.push(segment_span(&mode.to_string(), *mode == self.mode));
            top_spans.push(Span::raw(" "));
        }
        top_spans.push(Span::raw("  "));
        top_spans.push(pill_span(
            format!("{active_count} active decks"),
            if active_count >= 4 {
                COLORS.green
            } else {
                COLORS.yellow
            },
        ));

        let mut lines = vec![Line::from(top_spans), Line::raw("")];

        match self.mode {
            PodMode::AutoNext => {
                let mut rule_spans = vec![Span::styled(
                    "Next deck rule (m): ",
                    Style::new().fg(color(COLORS.subtext0)),
                )];
                for nm in NextPlayerMode::VARIANTS {
                    rule_spans.push(segment_span(&nm.to_string(), *nm == self.next_mode));
                    rule_spans.push(Span::raw(" "));
                }

                let selected_count = self.next_pool.selected_count(tournament);
                let pool_label = if selected_count == 0 {
                    "Deck Pool (o)".to_owned()
                } else {
                    format!("Pool: {selected_count} selected (o / X clear)")
                };
                rule_spans.push(Span::raw(" "));
                rule_spans.push(segment_span(
                    &pool_label,
                    selected_count > 0 || self.next_pool.is_open(),
                ));
                lines.push(Line::from(rule_spans));

                let mut bottom_spans = Vec::new();
                if let Some(next_id) = self.next_auto_player(tournament) {
                    let next_name = tournament
                        .get_player_display_name(&next_id)
                        .unwrap_or_else(|| format!("Deck {next_id:?}"));
                    bottom_spans.push(Span::styled(
                        "Next target: ",
                        Style::new().fg(color(COLORS.blue)).add_modifier(Modifier::BOLD),
                    ));
                    bottom_spans.push(Span::styled(
                        next_name,
                        Style::new().fg(color(COLORS.text)).add_modifier(Modifier::BOLD),
                    ));
                    bottom_spans.push(Span::styled(
                        " (i inspect)   ",
                        Style::new().fg(color(COLORS.subtext0)),
                    ));
                }
                bottom_spans.push(button_span(
                    "Generate Next Pod (g)",
                    true,
                    active_count >= 4,
                    true,
                ));
                lines.push(Line::from(bottom_spans));
            }
            PodMode::TargetDeck => {
                let label = self.target_picker.display_label(tournament);
                let can_gen = active_count >= 4 && self.target_picker.selected().is_some();
                lines.push(Line::from(vec![
                    Span::styled("Target Deck (p): ", Style::new().fg(color(COLORS.subtext0))),
                    Span::styled(
                        format!(" {label} "),
                        Style::new()
                            .fg(color(COLORS.text))
                            .bg(color(COLORS.surface1))
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::raw("   "),
                    button_span("Generate 3 Opponents (g)", true, can_gen, can_gen),
                ]));
            }
            PodMode::Manual => {
                let mut seat_spans = Vec::new();
                for (idx, picker) in self.manual_pickers.iter().enumerate() {
                    let focused = idx == self.manual_focus;
                    let label = picker.display_label(tournament);
                    seat_spans.push(Span::styled(
                        format!("S{}: ", idx + 1),
                        Style::new()
                            .fg(if focused {
                                color(COLORS.blue)
                            } else {
                                color(COLORS.subtext0)
                            })
                            .add_modifier(Modifier::BOLD),
                    ));
                    seat_spans.push(Span::styled(
                        format!(" {label} "),
                        Style::new().fg(color(COLORS.text)).bg(if focused {
                            color(COLORS.surface2)
                        } else {
                            color(COLORS.surface1)
                        }),
                    ));
                    seat_spans.push(Span::raw("  "));
                }
                lines.push(Line::from(seat_spans));

                let all_selected = self.manual_pickers.iter().all(|p| p.selected().is_some());
                lines.push(Line::from(vec![
                    Span::styled(
                        "←/→ or 1–4 focus seat, p/Enter pick deck   ",
                        Style::new().fg(color(COLORS.subtext0)),
                    ),
                    button_span("Build Pod (g)", true, all_selected, all_selected),
                ]));
            }
        }

        frame.render_widget(Paragraph::new(lines).style(surface_style()), inner);
    }
}
