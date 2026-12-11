pub mod drafts;

use commander_tournament_core::{
    config::{game::GameConfig, matchmaker::MatchmakerConfig},
    tournament::Tournament,
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
};
use strum::VariantArray;

use crate::{
    theme::{COLORS, button_span, card_block, color, surface_style},
    widgets::TextInput,
};

use self::drafts::{GameConfigDraft, MatchmakerConfigDraft};
use super::overview::render_empty_box;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, strum::VariantArray)]
pub enum SettingsField {
    #[default]
    InitialElo,
    LogisticScale,
    InitialK,
    BaseK,
    CalibrationGames,
    MomentumAlpha,
    MomentumK,
    MomentumWinStreak,
    MomentumLossStreak,
    ResetGameDefaults,
    SaveGameConfig,
    EloRange,
    MinPoolSize,
    RepeatPenalty,
    MaxPrecon,
    MaxUnranked,
    StrictCalibrate,
    ReorderPlayers,
    ResetMatchmakerDefaults,
    SaveMatchmakerConfig,
    ReloadRatings,
}

impl SettingsField {
    fn next(self) -> Self {
        let idx = Self::VARIANTS.iter().position(|&f| f == self).unwrap_or(0);
        Self::VARIANTS
            .get((idx + 1) % Self::VARIANTS.len())
            .copied()
            .unwrap_or(Self::InitialElo)
    }

    fn prev(self) -> Self {
        let idx = Self::VARIANTS.iter().position(|&f| f == self).unwrap_or(0);
        let prev_idx = if idx == 0 {
            Self::VARIANTS.len() - 1
        } else {
            idx - 1
        };
        Self::VARIANTS.get(prev_idx).copied().unwrap_or(Self::InitialElo)
    }

    const fn is_text_input(self) -> bool {
        matches!(
            self,
            Self::InitialElo
                | Self::LogisticScale
                | Self::InitialK
                | Self::BaseK
                | Self::CalibrationGames
                | Self::MomentumAlpha
                | Self::MomentumK
                | Self::MomentumWinStreak
                | Self::MomentumLossStreak
                | Self::EloRange
                | Self::MinPoolSize
                | Self::RepeatPenalty
                | Self::MaxPrecon
                | Self::MaxUnranked
        )
    }

    const fn is_game_section(self) -> bool {
        matches!(
            self,
            Self::InitialElo
                | Self::LogisticScale
                | Self::InitialK
                | Self::BaseK
                | Self::CalibrationGames
                | Self::MomentumAlpha
                | Self::MomentumK
                | Self::MomentumWinStreak
                | Self::MomentumLossStreak
                | Self::ResetGameDefaults
                | Self::SaveGameConfig
        )
    }
}

#[derive(Debug, Clone)]
pub enum SettingsOut {
    None,
    SaveGameConfig(GameConfig),
    SaveMatchmakerConfig(MatchmakerConfig),
    ReloadRatings,
}

#[derive(Debug, Default)]
pub struct SettingsState {
    pub game_draft: Option<GameConfigDraft>,
    pub mm_draft: Option<MatchmakerConfigDraft>,
    pub status_message: Option<(String, bool)>,
    pub focused: SettingsField,
    pub editing: Option<TextInput>,
    pub scroll: u16,
}

impl SettingsState {
    pub fn reset_on_file_change(&mut self) {
        self.game_draft = None;
        self.mm_draft = None;
        self.status_message = None;
        self.editing = None;
        self.scroll = 0;
        self.focused = SettingsField::InitialElo;
    }

    #[must_use]
    pub const fn is_capturing_text(&self) -> bool {
        self.editing.is_some()
    }

    pub fn ensure_game_draft(&mut self, tournament: Option<&Tournament>) -> &mut GameConfigDraft {
        self.game_draft.get_or_insert_with(|| {
            tournament.map_or_else(
                || GameConfigDraft::from(&GameConfig::default()),
                |t| GameConfigDraft::from(t.game_config()),
            )
        })
    }

    pub fn ensure_mm_draft(&mut self, tournament: Option<&Tournament>) -> &mut MatchmakerConfigDraft {
        self.mm_draft.get_or_insert_with(|| {
            tournament.map_or_else(
                || MatchmakerConfigDraft::from(&MatchmakerConfig::default()),
                |t| MatchmakerConfigDraft::from(t.matchmaker_config()),
            )
        })
    }

    fn current_field_value(&self, field: SettingsField, tournament: &Tournament) -> Option<String> {
        let game = self
            .game_draft
            .clone()
            .unwrap_or_else(|| GameConfigDraft::from(tournament.game_config()));
        let mm = self
            .mm_draft
            .clone()
            .unwrap_or_else(|| MatchmakerConfigDraft::from(tournament.matchmaker_config()));

        Some(match field {
            SettingsField::InitialElo => game.initial_elo,
            SettingsField::LogisticScale => game.logistic_scale,
            SettingsField::InitialK => game.initial_k,
            SettingsField::BaseK => game.base_k,
            SettingsField::CalibrationGames => game.calibration_games,
            SettingsField::MomentumAlpha => game.momentum_alpha,
            SettingsField::MomentumK => game.momentum_k,
            SettingsField::MomentumWinStreak => game.momentum_win_streak,
            SettingsField::MomentumLossStreak => game.momentum_loss_streak,
            SettingsField::EloRange => mm.elo_range,
            SettingsField::MinPoolSize => mm.min_pool_size,
            SettingsField::RepeatPenalty => mm.repeat_penalty,
            SettingsField::MaxPrecon => mm.max_precon,
            SettingsField::MaxUnranked => mm.max_unranked,
            _ => return None,
        })
    }

    fn set_field_value(&mut self, field: SettingsField, val: String, tournament: &Tournament) {
        self.status_message = None;
        match field {
            SettingsField::InitialElo => self.ensure_game_draft(Some(tournament)).initial_elo = val,
            SettingsField::LogisticScale => {
                self.ensure_game_draft(Some(tournament)).logistic_scale = val;
            }
            SettingsField::InitialK => self.ensure_game_draft(Some(tournament)).initial_k = val,
            SettingsField::BaseK => self.ensure_game_draft(Some(tournament)).base_k = val,
            SettingsField::CalibrationGames => {
                self.ensure_game_draft(Some(tournament)).calibration_games = val;
            }
            SettingsField::MomentumAlpha => {
                self.ensure_game_draft(Some(tournament)).momentum_alpha = val;
            }
            SettingsField::MomentumK => self.ensure_game_draft(Some(tournament)).momentum_k = val,
            SettingsField::MomentumWinStreak => {
                self.ensure_game_draft(Some(tournament)).momentum_win_streak = val;
            }
            SettingsField::MomentumLossStreak => {
                self.ensure_game_draft(Some(tournament)).momentum_loss_streak = val;
            }
            SettingsField::EloRange => self.ensure_mm_draft(Some(tournament)).elo_range = val,
            SettingsField::MinPoolSize => self.ensure_mm_draft(Some(tournament)).min_pool_size = val,
            SettingsField::RepeatPenalty => self.ensure_mm_draft(Some(tournament)).repeat_penalty = val,
            SettingsField::MaxPrecon => self.ensure_mm_draft(Some(tournament)).max_precon = val,
            SettingsField::MaxUnranked => self.ensure_mm_draft(Some(tournament)).max_unranked = val,
            _ => {}
        }
    }

    pub fn reset_game_defaults(&mut self) {
        self.game_draft = Some(GameConfigDraft::from(&GameConfig::default()));
        self.status_message = None;
        self.editing = None;
    }

    pub fn reset_mm_defaults(&mut self) {
        self.mm_draft = Some(MatchmakerConfigDraft::from(&MatchmakerConfig::default()));
        self.status_message = None;
        self.editing = None;
    }

    pub fn save_game_config(&mut self, tournament: &Tournament) -> SettingsOut {
        let draft = self.ensure_game_draft(Some(tournament)).clone();
        match draft.parse() {
            Ok(cfg) => {
                self.game_draft = Some(GameConfigDraft::from(&cfg));
                self.status_message = Some((
                    "Rating engine settings saved & ratings replayed.".to_owned(),
                    false,
                ));
                SettingsOut::SaveGameConfig(cfg)
            }
            Err(err) => {
                self.status_message = Some((err, true));
                SettingsOut::None
            }
        }
    }

    pub fn save_mm_config(&mut self, tournament: &Tournament) -> SettingsOut {
        let draft = self.ensure_mm_draft(Some(tournament)).clone();
        match draft.parse() {
            Ok(cfg) => {
                self.mm_draft = Some(MatchmakerConfigDraft::from(&cfg));
                self.status_message = Some(("Matchmaker settings saved.".to_owned(), false));
                SettingsOut::SaveMatchmakerConfig(cfg)
            }
            Err(err) => {
                self.status_message = Some((err, true));
                SettingsOut::None
            }
        }
    }

    pub fn reload_ratings(&mut self) -> SettingsOut {
        self.status_message = Some(("Recalculated all ratings from match history.".to_owned(), false));
        SettingsOut::ReloadRatings
    }

    fn commit_editing(&mut self, tournament: &Tournament) {
        if let Some(input) = self.editing.take() {
            self.set_field_value(self.focused, input.value().to_owned(), tournament);
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent, tournament: Option<&Tournament>) -> SettingsOut {
        let Some(tournament) = tournament else {
            return SettingsOut::None;
        };

        if let Some(mut input) = self.editing.take() {
            match key.code {
                KeyCode::Esc => {
                    return SettingsOut::None;
                }
                KeyCode::Enter => {
                    self.set_field_value(self.focused, input.value().to_owned(), tournament);
                    return SettingsOut::None;
                }
                KeyCode::Tab | KeyCode::Down => {
                    self.set_field_value(self.focused, input.value().to_owned(), tournament);
                    self.focused = self.focused.next();
                    return SettingsOut::None;
                }
                KeyCode::BackTab | KeyCode::Up => {
                    self.set_field_value(self.focused, input.value().to_owned(), tournament);
                    self.focused = self.focused.prev();
                    return SettingsOut::None;
                }
                _ => {
                    let _ = input.handle_key(key);
                    self.editing = Some(input);
                    return SettingsOut::None;
                }
            }
        }

        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if matches!(key.code, KeyCode::Char('S')) || (ctrl && matches!(key.code, KeyCode::Enter)) {
            return if self.focused.is_game_section() {
                self.save_game_config(tournament)
            } else {
                self.save_mm_config(tournament)
            };
        }

        match key.code {
            KeyCode::Down | KeyCode::Char('j') | KeyCode::Tab => {
                self.focused = self.focused.next();
            }
            KeyCode::Up | KeyCode::Char('k') | KeyCode::BackTab => {
                self.focused = self.focused.prev();
            }
            KeyCode::PageDown => {
                self.scroll = self.scroll.saturating_add(4);
            }
            KeyCode::PageUp => {
                self.scroll = self.scroll.saturating_sub(4);
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                if self.focused.is_text_input() {
                    if let Some(val) = self.current_field_value(self.focused, tournament) {
                        self.editing = Some(TextInput::with_value(val));
                    }
                    return SettingsOut::None;
                }
                match self.focused {
                    SettingsField::ResetGameDefaults => self.reset_game_defaults(),
                    SettingsField::SaveGameConfig => return self.save_game_config(tournament),
                    SettingsField::StrictCalibrate => {
                        let mm = self.ensure_mm_draft(Some(tournament));
                        mm.strict_calibrate = !mm.strict_calibrate;
                        self.status_message = None;
                    }
                    SettingsField::ReorderPlayers => {
                        let mm = self.ensure_mm_draft(Some(tournament));
                        mm.reorder_players = !mm.reorder_players;
                        self.status_message = None;
                    }
                    SettingsField::ResetMatchmakerDefaults => self.reset_mm_defaults(),
                    SettingsField::SaveMatchmakerConfig => return self.save_mm_config(tournament),
                    SettingsField::ReloadRatings => return self.reload_ratings(),
                    _ => {}
                }
            }
            _ => {}
        }

        SettingsOut::None
    }

    pub const fn scroll_mouse(&mut self, down: bool) {
        if down {
            self.scroll = self.scroll.saturating_add(2);
        } else {
            self.scroll = self.scroll.saturating_sub(2);
        }
    }

    pub fn render(&self, frame: &mut Frame, area: Rect, tournament: Option<&Tournament>) {
        let Some(tournament) = tournament else {
            render_empty_box(
                frame,
                area,
                "No tournament file open",
                "Open or create a .ron/.json/.toml file to configure rating engine and matchmaker settings.",
                None,
            );
            return;
        };

        let status_height = if self.status_message.is_some() { 3 } else { 0 };
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(status_height), Constraint::Min(1)])
            .split(area);

        if let (Some((msg, is_err)), Some(&status_rect)) = (&self.status_message, chunks.first()) {
            let block = card_block(if *is_err { "Validation Error" } else { "Status" }, false);
            let inner = block.inner(status_rect);
            frame.render_widget(block, status_rect);
            frame.render_widget(
                Paragraph::new(Span::styled(
                    msg.clone(),
                    Style::new().fg(if *is_err {
                        color(COLORS.red)
                    } else {
                        color(COLORS.green)
                    }),
                ))
                .style(surface_style()),
                inner,
            );
        }

        let Some(&body_rect) = chunks.get(1) else {
            return;
        };

        let game_draft = self
            .game_draft
            .clone()
            .unwrap_or_else(|| GameConfigDraft::from(tournament.game_config()));
        let mm_draft = self
            .mm_draft
            .clone()
            .unwrap_or_else(|| MatchmakerConfigDraft::from(tournament.matchmaker_config()));

        let block = card_block(
            "Settings (↑/↓ navigate, Enter edit/activate, Esc finish edit)",
            false,
        );
        let inner = block.inner(body_rect);
        frame.render_widget(block, body_rect);

        let lines = vec![
            Line::from(Span::styled(
                "Plackett-Luce Rating Engine",
                Style::new().fg(color(COLORS.blue)).add_modifier(Modifier::BOLD),
            )),
            self.render_input_line("Initial Elo", &game_draft.initial_elo, SettingsField::InitialElo),
            self.render_input_line(
                "Logistic Scale",
                &game_draft.logistic_scale,
                SettingsField::LogisticScale,
            ),
            self.render_input_line("Initial K-Factor", &game_draft.initial_k, SettingsField::InitialK),
            self.render_input_line("Base K-Factor", &game_draft.base_k, SettingsField::BaseK),
            self.render_input_line(
                "Calibration Games",
                &game_draft.calibration_games,
                SettingsField::CalibrationGames,
            ),
            self.render_input_line(
                "Momentum Alpha",
                &game_draft.momentum_alpha,
                SettingsField::MomentumAlpha,
            ),
            self.render_input_line(
                "Momentum K-Factor",
                &game_draft.momentum_k,
                SettingsField::MomentumK,
            ),
            self.render_input_line(
                "Momentum Win Streak",
                &game_draft.momentum_win_streak,
                SettingsField::MomentumWinStreak,
            ),
            self.render_input_line(
                "Momentum Loss Streak",
                &game_draft.momentum_loss_streak,
                SettingsField::MomentumLossStreak,
            ),
            Line::from(vec![
                Span::raw("  "),
                button_span(
                    "Reset Defaults",
                    false,
                    true,
                    self.focused == SettingsField::ResetGameDefaults,
                ),
                Span::raw("  "),
                button_span(
                    "Save Rating Config",
                    true,
                    true,
                    self.focused == SettingsField::SaveGameConfig,
                ),
            ]),
            Line::raw(""),
            Line::from(Span::styled(
                "Matchmaker Parameters",
                Style::new().fg(color(COLORS.blue)).add_modifier(Modifier::BOLD),
            )),
            self.render_input_line("Elo Range", &mm_draft.elo_range, SettingsField::EloRange),
            self.render_input_line(
                "Min Pool Size",
                &mm_draft.min_pool_size,
                SettingsField::MinPoolSize,
            ),
            self.render_input_line(
                "Repeat Penalty",
                &mm_draft.repeat_penalty,
                SettingsField::RepeatPenalty,
            ),
            self.render_input_line(
                "Max Precons per Pod",
                &mm_draft.max_precon,
                SettingsField::MaxPrecon,
            ),
            self.render_input_line(
                "Max Unranked per Pod",
                &mm_draft.max_unranked,
                SettingsField::MaxUnranked,
            ),
            render_checkbox_line(
                "Strict calibration (pair unranked decks strictly with nearest Elo neighbors)",
                mm_draft.strict_calibrate,
                self.focused == SettingsField::StrictCalibrate,
            ),
            render_checkbox_line(
                "Reorder Players to their least played seats",
                mm_draft.reorder_players,
                self.focused == SettingsField::ReorderPlayers,
            ),
            Line::from(vec![
                Span::raw("  "),
                button_span(
                    "Reset Defaults",
                    false,
                    true,
                    self.focused == SettingsField::ResetMatchmakerDefaults,
                ),
                Span::raw("  "),
                button_span(
                    "Save Matchmaker Config",
                    true,
                    true,
                    self.focused == SettingsField::SaveMatchmakerConfig,
                ),
            ]),
            Line::raw(""),
            Line::from(Span::styled(
                "Recalculate Ratings",
                Style::new().fg(color(COLORS.blue)).add_modifier(Modifier::BOLD),
            )),
            Line::from(vec![
                Span::styled(
                    "  Replays all recorded games chronologically from Game 1.  ",
                    Style::new().fg(color(COLORS.subtext0)),
                ),
                button_span(
                    "Recalculate All Ratings",
                    false,
                    true,
                    self.focused == SettingsField::ReloadRatings,
                ),
            ]),
        ];

        let focus_line = self.focused_line_index();
        let view_height = usize::from(inner.height);
        let auto_scroll = if view_height > 0 && focus_line >= view_height {
            u16::try_from(focus_line - view_height + 2).unwrap_or(self.scroll)
        } else {
            0
        };
        let effective_scroll = self.scroll.max(auto_scroll);

        frame.render_widget(
            Paragraph::new(lines)
                .scroll((effective_scroll, 0))
                .wrap(Wrap { trim: false })
                .style(surface_style()),
            inner,
        );
    }

    const fn focused_line_index(&self) -> usize {
        match self.focused {
            SettingsField::InitialElo => 1,
            SettingsField::LogisticScale => 2,
            SettingsField::InitialK => 3,
            SettingsField::BaseK => 4,
            SettingsField::CalibrationGames => 5,
            SettingsField::MomentumAlpha => 6,
            SettingsField::MomentumK => 7,
            SettingsField::MomentumWinStreak => 8,
            SettingsField::MomentumLossStreak => 9,
            SettingsField::ResetGameDefaults | SettingsField::SaveGameConfig => 10,
            SettingsField::EloRange => 13,
            SettingsField::MinPoolSize => 14,
            SettingsField::RepeatPenalty => 15,
            SettingsField::MaxPrecon => 16,
            SettingsField::MaxUnranked => 17,
            SettingsField::StrictCalibrate => 18,
            SettingsField::ReorderPlayers => 19,
            SettingsField::ResetMatchmakerDefaults | SettingsField::SaveMatchmakerConfig => 20,
            SettingsField::ReloadRatings => 23,
        }
    }

    fn render_input_line(&self, label: &str, value: &str, field: SettingsField) -> Line<'static> {
        let is_focused = self.focused == field;
        let marker = if is_focused { "▶ " } else { "  " };
        let mut spans = vec![
            Span::styled(marker, Style::new().fg(color(COLORS.blue))),
            Span::styled(
                format!("{label:<24}"),
                Style::new()
                    .fg(if is_focused {
                        color(COLORS.blue)
                    } else {
                        color(COLORS.subtext1)
                    })
                    .add_modifier(if is_focused {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            ),
        ];

        if is_focused && let Some(editing) = &self.editing {
            spans.extend(editing.render_line("", true).spans);
            spans.push(Span::styled(
                "  (editing: Enter save, Esc cancel)",
                Style::new().fg(color(COLORS.yellow)),
            ));
        } else {
            spans.push(Span::styled(
                format!(" {value} "),
                Style::new()
                    .fg(color(COLORS.text))
                    .bg(if is_focused {
                        color(COLORS.surface2)
                    } else {
                        color(COLORS.surface1)
                    })
                    .add_modifier(if is_focused {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            ));
        }

        Line::from(spans)
    }
}

fn render_checkbox_line(label: &str, checked: bool, focused: bool) -> Line<'static> {
    let marker = if focused { "▶ " } else { "  " };
    let box_str = if checked { "[x]" } else { "[ ]" };
    Line::from(vec![
        Span::styled(marker, Style::new().fg(color(COLORS.blue))),
        Span::styled(
            format!("{box_str} {label}"),
            Style::new()
                .fg(if focused {
                    color(COLORS.blue)
                } else {
                    color(COLORS.text)
                })
                .add_modifier(if focused {
                    Modifier::BOLD
                } else {
                    Modifier::empty()
                }),
        ),
    ])
}
