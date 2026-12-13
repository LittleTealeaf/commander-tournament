use commander_tournament_core::{game::record::GameRecord, player::PlayerId, tournament::Tournament};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{List, ListItem, ListState, Paragraph},
};

use crate::{
    theme::{
        COLORS, button_span, card_block, color, danger_button_span, pill_span, selected_row_style,
        surface_style,
    },
    widgets::{DeckPicker, DeckPickerModal, DeckPickerOut, Paginator, TextInput},
};

use super::overview::render_empty_box;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchHistoryOut {
    None,
    DeleteGame(usize),
    OpenImport,
}

#[derive(Debug)]
pub struct MatchHistoryState {
    pub search: TextInput,
    pub search_focused: bool,
    pub deck_picker: DeckPicker,
    pub picker_modal: Option<DeckPickerModal>,
    pub oldest_first: bool,
    pub confirm_delete: Option<usize>,
    pub paginator: Paginator,
    pub selected_row: usize,
}

impl Default for MatchHistoryState {
    fn default() -> Self {
        Self {
            search: TextInput::new(),
            search_focused: false,
            deck_picker: DeckPicker::all_decks("Filter by deck...").with_clearable(true),
            picker_modal: None,
            oldest_first: false,
            confirm_delete: None,
            paginator: Paginator::default(),
            selected_row: 0,
        }
    }
}

impl MatchHistoryState {
    pub fn reset_on_file_change(&mut self) {
        self.confirm_delete = None;
        self.picker_modal = None;
        self.deck_picker.clear();
        self.paginator.reset();
        self.selected_row = 0;
        self.search_focused = false;
    }

    #[must_use]
    pub const fn is_capturing_text(&self) -> bool {
        self.search_focused || self.picker_modal.is_some()
    }

    #[must_use]
    pub const fn is_modal_open(&self) -> bool {
        self.picker_modal.is_some()
    }

    pub fn clear_filters(&mut self) {
        self.search.clear();
        self.deck_picker.clear();
        self.paginator.reset();
        self.confirm_delete = None;
        self.selected_row = 0;
        self.search_focused = false;
    }

    #[must_use]
    pub fn filtered_games<'a>(&self, tournament: &'a Tournament) -> Vec<(usize, &'a GameRecord)> {
        let search_lower = self.search.value().trim().to_lowercase();
        let deck_filter = self.deck_picker.selected();

        let mut filtered: Vec<(usize, &GameRecord)> = tournament
            .games()
            .iter()
            .enumerate()
            .filter(|(_, record)| matches_filters(tournament, record, deck_filter, &search_lower))
            .collect();

        if !self.oldest_first {
            filtered.reverse();
        }
        filtered
    }

    pub fn handle_key(&mut self, key: KeyEvent, tournament: Option<&Tournament>) -> MatchHistoryOut {
        let Some(tournament) = tournament else {
            return MatchHistoryOut::None;
        };

        if let Some(mut modal) = self.picker_modal.take() {
            match modal.handle_key(key) {
                Some(DeckPickerOut::Selected(id)) => {
                    self.deck_picker.set_selected(Some(id));
                    self.paginator.reset();
                    self.confirm_delete = None;
                    self.selected_row = 0;
                }
                Some(DeckPickerOut::Cancelled) => {}
                None => {
                    self.picker_modal = Some(modal);
                }
            }
            return MatchHistoryOut::None;
        }

        if self.search_focused {
            match key.code {
                KeyCode::Esc | KeyCode::Enter => self.search_focused = false,
                _ => {
                    if self.search.handle_key(key) {
                        self.paginator.reset();
                        self.confirm_delete = None;
                        self.selected_row = 0;
                    }
                }
            }
            return MatchHistoryOut::None;
        }

        if let Some(gid) = self.confirm_delete {
            match key.code {
                KeyCode::Char('y' | 'Y') | KeyCode::Enter => {
                    self.confirm_delete = None;
                    return MatchHistoryOut::DeleteGame(gid);
                }
                KeyCode::Char('n' | 'N') | KeyCode::Esc => {
                    self.confirm_delete = None;
                    return MatchHistoryOut::None;
                }
                _ => return MatchHistoryOut::None,
            }
        }

        let total_games = tournament.games().len();
        if total_games == 0 {
            if matches!(key.code, KeyCode::Char('i') | KeyCode::Enter) {
                return MatchHistoryOut::OpenImport;
            }
            return MatchHistoryOut::None;
        }

        let filtered = self.filtered_games(tournament);
        let total_filtered = filtered.len();
        let (skip, take) = self.paginator.slice_bounds(total_filtered);
        let page_count = total_filtered.saturating_sub(skip).min(take);

        if self.paginator.handle_key(key, total_filtered) {
            self.confirm_delete = None;
            self.selected_row = 0;
            return MatchHistoryOut::None;
        }

        match key.code {
            KeyCode::Char('/') => self.search_focused = true,
            KeyCode::Char('d') => {
                self.picker_modal = Some(self.deck_picker.open_modal("Filter History by Deck", tournament));
            }
            KeyCode::Char('D') => {
                self.deck_picker.clear();
                self.paginator.reset();
                self.confirm_delete = None;
                self.selected_row = 0;
            }
            KeyCode::Char('c') => self.clear_filters(),
            KeyCode::Char('s') => {
                self.oldest_first = !self.oldest_first;
                self.paginator.reset();
                self.confirm_delete = None;
                self.selected_row = 0;
            }
            KeyCode::Char('i') => return MatchHistoryOut::OpenImport,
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
                self.paginator.next_page(total_filtered);
                self.confirm_delete = None;
                self.selected_row = 0;
            }
            KeyCode::PageUp => {
                self.paginator.prev_page();
                self.confirm_delete = None;
                self.selected_row = 0;
            }
            KeyCode::Home => self.selected_row = 0,
            KeyCode::End => self.selected_row = page_count.saturating_sub(1),
            KeyCode::Char('x') | KeyCode::Delete => {
                if let Some(&(gid, _)) = filtered.get(skip + self.selected_row) {
                    self.confirm_delete = Some(gid);
                }
            }
            _ => {}
        }

        MatchHistoryOut::None
    }

    pub fn scroll_mouse(&mut self, down: bool, tournament: Option<&Tournament>) {
        let Some(t) = tournament else {
            return;
        };
        let filtered = self.filtered_games(t);
        let total = filtered.len();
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

    pub fn render(&self, frame: &mut Frame, area: Rect, tournament: Option<&Tournament>) {
        let Some(tournament) = tournament else {
            render_empty_box(
                frame,
                area,
                "No tournament file open",
                "Create a new file (Ctrl+N) or open an existing .ron/.json/.toml file (Ctrl+O) to view match history.",
                None,
            );
            return;
        };

        let total_games = tournament.games().len();
        let filtered = self.filtered_games(tournament);
        let shown_count = filtered.len();
        let pager_height = u16::from(shown_count > 0);

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(4),
                Constraint::Min(1),
                Constraint::Length(pager_height),
            ])
            .split(area);

        if let Some(&toolbar_rect) = chunks.first() {
            self.render_toolbar(frame, toolbar_rect, tournament, shown_count, total_games);
        }

        if let Some(&body_rect) = chunks.get(1) {
            if total_games == 0 {
                render_empty_box(
                    frame,
                    body_rect,
                    "No matches recorded yet",
                    "Play a pod or import games from a .ron/.json/.toml file to populate your match history.",
                    Some("Import Games (i)"),
                );
            } else if filtered.is_empty() {
                render_empty_box(
                    frame,
                    body_rect,
                    "No matching games found",
                    "Try adjusting your deck filter or search query.",
                    Some("Clear Filters (c)"),
                );
            } else {
                let (skip, take) = self.paginator.slice_bounds(shown_count);
                let page_rows: Vec<(usize, &GameRecord)> =
                    filtered.into_iter().skip(skip).take(take).collect();

                let items: Vec<ListItem<'static>> = page_rows
                    .iter()
                    .map(|&(gid, record)| {
                        ListItem::new(render_match_line(
                            tournament,
                            gid,
                            record,
                            self.confirm_delete == Some(gid),
                        ))
                    })
                    .collect();

                let clamped = self.selected_row.min(page_rows.len().saturating_sub(1));
                let mut state = ListState::default().with_selected(Some(clamped));
                let block = card_block("Match History (x delete, [ / ] page)", true);
                frame.render_stateful_widget(
                    List::new(items)
                        .block(block)
                        .style(surface_style())
                        .highlight_style(selected_row_style()),
                    body_rect,
                    &mut state,
                );
            }
        }

        if pager_height > 0
            && let Some(&pager_rect) = chunks.get(2)
        {
            self.paginator.render(frame, pager_rect, shown_count);
        }

        if let Some(modal) = &self.picker_modal {
            modal.render(frame, area);
        }
    }

    fn render_toolbar(
        &self,
        frame: &mut Frame,
        area: Rect,
        tournament: &Tournament,
        shown_count: usize,
        total_count: usize,
    ) {
        let block = card_block(
            "Match History Filters (d deck, D clear deck, / search, s sort, c clear)",
            self.search_focused,
        );
        let inner = block.inner(area);
        frame.render_widget(block, area);

        let deck_label = self.deck_picker.display_label(tournament);
        let sort_label = if self.oldest_first {
            "Oldest First (s)"
        } else {
            "Newest First (s)"
        };
        let count_label = if shown_count == total_count {
            format!("{total_count} games")
        } else {
            format!("{shown_count} / {total_count} games")
        };

        let line1 = Line::from(vec![
            Span::styled("Deck (d): ", Style::new().fg(color(COLORS.subtext0))),
            Span::styled(
                format!(" {deck_label} "),
                Style::new()
                    .fg(color(COLORS.text))
                    .bg(color(COLORS.surface1))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("   "),
            pill_span(sort_label, COLORS.blue),
            Span::raw("   "),
            pill_span(count_label, COLORS.sapphire),
            Span::raw("   "),
            button_span("Import & Splice Games (i)", true, true, false),
        ]);

        let mut line2 = self.search.render_line("Search decks...", self.search_focused);
        line2.spans.insert(
            0,
            Span::styled("Search (/): ", Style::new().fg(color(COLORS.subtext0))),
        );

        frame.render_widget(Paragraph::new(vec![line1, line2]).style(surface_style()), inner);
    }
}

fn matches_filters(
    tournament: &Tournament,
    record: &GameRecord,
    deck_filter: Option<PlayerId>,
    search_lower: &str,
) -> bool {
    if let Some(target_id) = deck_filter
        && !record.has_player(target_id)
    {
        return false;
    }

    if search_lower.is_empty() {
        return true;
    }

    record.ids().into_iter().any(|id| {
        tournament
            .get_player_display_name(&id)
            .is_some_and(|name| name.to_lowercase().contains(search_lower))
    })
}

fn render_match_line(
    tournament: &Tournament,
    gid: usize,
    record: &GameRecord,
    confirming_delete: bool,
) -> Line<'static> {
    let mut winner_tracked = false;
    let mut winner_entry: Option<(String, f64)> = None;
    let mut loser_entries: Vec<(String, f64)> = Vec::with_capacity(3);

    for player in record.players() {
        let name = tournament
            .get_player_display_name(&player.id())
            .unwrap_or_else(|| format!("Deck {:?}", player.id()));

        if !winner_tracked && player.id() == record.winner() {
            winner_tracked = true;
            winner_entry = Some((name, *player.elo_win()));
        } else {
            loser_entries.push((name, *player.elo_loss()));
        }
    }

    let mut spans = vec![Span::styled(
        format!("#{:<4} ", gid + 1),
        Style::new()
            .fg(color(COLORS.subtext0))
            .add_modifier(Modifier::BOLD),
    )];

    if let Some((name, delta)) = winner_entry {
        spans.push(Span::styled(
            "W ",
            Style::new().fg(color(COLORS.green)).add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(
            name,
            Style::new().fg(color(COLORS.text)).add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::raw(" "));
        spans.push(pill_span(format!("+{delta:.1}"), COLORS.green));
    } else {
        spans.push(Span::styled(
            "Unknown winner",
            Style::new().fg(color(COLORS.subtext0)),
        ));
    }

    spans.push(Span::styled("  vs  ", Style::new().fg(color(COLORS.overlay0))));
    for (idx, (name, loss)) in loser_entries.into_iter().enumerate() {
        if idx > 0 {
            spans.push(Span::styled(" · ", Style::new().fg(color(COLORS.overlay0))));
        }
        spans.push(Span::styled(name, Style::new().fg(color(COLORS.subtext1))));
        spans.push(Span::styled(
            format!(" -{loss:.1}"),
            Style::new().fg(color(COLORS.red)),
        ));
    }

    if confirming_delete {
        spans.push(Span::raw("   "));
        spans.push(danger_button_span("Delete (y)", true));
        spans.push(Span::raw(" "));
        spans.push(button_span("Cancel (n/Esc)", false, true, false));
    }

    Line::from(spans)
}
