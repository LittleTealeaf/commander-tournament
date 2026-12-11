use std::collections::{BTreeSet, HashMap};

use commander_tournament_core::{
    player::{
        PlayerId, RegisteredPlayer,
        bracket::Bracket,
        color::{ColorIdentity, MtgColor},
    },
    tournament::Tournament,
};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Clear, List, ListItem, ListState, Paragraph},
};
use strum::VariantArray;

use crate::{
    theme::{
        COLORS, bracket_accent, card_block, color, color_accent, mana_pip_spans, pill_span, segment_span,
        selected_row_style, surface_style,
    },
    widgets::{TextInput, fixed_centered_rect},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PoolColorFilterMode {
    #[default]
    Includes,
    Exact,
    ColorlessOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, derive_more::Display)]
pub enum PoolBracketFilter {
    #[default]
    #[display("All Brackets")]
    All,
    #[display("No Bracket")]
    Unassigned,
    #[display("{}", _0.short_label())]
    Bracket(Bracket),
}

impl PoolBracketFilter {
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
pub enum PoolTagFilter {
    #[default]
    #[display("All Tags")]
    All,
    #[display("{_0}")]
    Tag(String),
}

impl PoolTagFilter {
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
pub enum PoolSortField {
    #[default]
    #[display("Sort: Name")]
    Name,
    #[display("Sort: Elo")]
    Elo,
    #[display("Sort: Win Rate")]
    WinRate,
    #[display("Sort: Games")]
    Games,
    #[display("Sort: Bracket")]
    Bracket,
    #[display("Sort: Last Played")]
    LastPlayed,
}

impl PoolSortField {
    #[must_use]
    pub fn next(self) -> Self {
        let idx = Self::VARIANTS.iter().position(|&f| f == self).unwrap_or(0);
        Self::VARIANTS
            .get((idx + 1) % Self::VARIANTS.len())
            .copied()
            .unwrap_or(Self::Name)
    }
}

#[derive(Debug, Clone, Copy)]
pub enum LastPlayedBadge {
    Hidden,
    Never,
    Game(usize),
}

#[derive(Debug)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent UI drawer and filter/sort toggle flags"
)]
pub struct NextPoolPicker {
    open: bool,
    selected: BTreeSet<PlayerId>,
    search: TextInput,
    search_focused: bool,
    color_filter: ColorIdentity,
    color_mode: PoolColorFilterMode,
    bracket_filter: PoolBracketFilter,
    tag_filter: PoolTagFilter,
    include_precons: bool,
    include_archived: bool,
    selected_only: bool,
    sort_by: PoolSortField,
    sort_asc: bool,
    cursor: usize,
}

impl Default for NextPoolPicker {
    fn default() -> Self {
        Self {
            open: false,
            selected: BTreeSet::new(),
            search: TextInput::new(),
            search_focused: false,
            color_filter: ColorIdentity::COLORLESS,
            color_mode: PoolColorFilterMode::Includes,
            bracket_filter: PoolBracketFilter::All,
            tag_filter: PoolTagFilter::All,
            include_precons: false,
            include_archived: false,
            selected_only: false,
            sort_by: PoolSortField::Name,
            sort_asc: true,
            cursor: 0,
        }
    }
}

impl NextPoolPicker {
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.open
    }

    #[must_use]
    pub const fn is_capturing_text(&self) -> bool {
        self.open && self.search_focused
    }

    pub const fn toggle_open(&mut self) {
        self.open = !self.open;
        if !self.open {
            self.search_focused = false;
        }
    }

    pub const fn close(&mut self) {
        self.open = false;
        self.search_focused = false;
    }

    #[must_use]
    pub const fn sort_by(&self) -> PoolSortField {
        self.sort_by
    }

    #[must_use]
    pub const fn sort_asc(&self) -> bool {
        self.sort_asc
    }

    #[must_use]
    pub fn effective_pool(&self, tournament: &Tournament) -> Vec<PlayerId> {
        self.selected
            .iter()
            .copied()
            .filter(|id| tournament.players().contains_key(id))
            .collect()
    }

    #[must_use]
    pub fn selected_count(&self, tournament: &Tournament) -> usize {
        self.selected
            .iter()
            .filter(|id| tournament.players().contains_key(id))
            .count()
    }

    #[must_use]
    pub fn has_active_filters(&self) -> bool {
        !self.search.value().trim().is_empty()
            || self.color_mode != PoolColorFilterMode::Includes
            || !self.color_filter.is_colorless()
            || self.bracket_filter != PoolBracketFilter::All
            || self.tag_filter != PoolTagFilter::All
            || self.include_precons
            || self.include_archived
            || self.selected_only
    }

    pub fn clear_filters(&mut self) {
        self.search.clear();
        self.color_filter = ColorIdentity::COLORLESS;
        self.color_mode = PoolColorFilterMode::Includes;
        self.bracket_filter = PoolBracketFilter::All;
        self.tag_filter = PoolTagFilter::All;
        self.include_precons = false;
        self.include_archived = false;
        self.selected_only = false;
        self.cursor = 0;
    }

    pub fn set_search<S: Into<String>>(&mut self, query: S) {
        self.search.set_value(query);
        self.cursor = 0;
    }

    pub const fn toggle_color_filter(&mut self, mtg_color: MtgColor) {
        if matches!(self.color_mode, PoolColorFilterMode::ColorlessOnly) {
            self.color_mode = PoolColorFilterMode::Includes;
        }
        if self.color_filter.has_color(mtg_color) {
            self.color_filter.remove_color(mtg_color);
        } else {
            self.color_filter.add_color(mtg_color);
        }
        self.cursor = 0;
    }

    pub const fn toggle_colorless_filter(&mut self) {
        if matches!(self.color_mode, PoolColorFilterMode::ColorlessOnly) {
            self.color_mode = PoolColorFilterMode::Includes;
        } else {
            self.color_mode = PoolColorFilterMode::ColorlessOnly;
            self.color_filter = ColorIdentity::COLORLESS;
        }
        self.cursor = 0;
    }

    pub const fn toggle_exact_color_match(&mut self) {
        self.color_mode = match self.color_mode {
            PoolColorFilterMode::Exact => PoolColorFilterMode::Includes,
            PoolColorFilterMode::Includes | PoolColorFilterMode::ColorlessOnly => PoolColorFilterMode::Exact,
        };
        self.cursor = 0;
    }

    pub const fn set_bracket_filter(&mut self, filter: PoolBracketFilter) {
        self.bracket_filter = filter;
        self.cursor = 0;
    }

    pub fn set_tag_filter(&mut self, filter: PoolTagFilter) {
        self.tag_filter = filter;
        self.cursor = 0;
    }

    pub const fn set_include_precons(&mut self, include: bool) {
        self.include_precons = include;
        self.cursor = 0;
    }

    pub const fn set_include_archived(&mut self, include: bool) {
        self.include_archived = include;
        self.cursor = 0;
    }

    pub const fn set_selected_only(&mut self, only: bool) {
        self.selected_only = only;
        self.cursor = 0;
    }

    pub fn set_sort_field(&mut self, field: PoolSortField) {
        if self.sort_by != field {
            self.sort_by = field;
            self.sort_asc = matches!(field, PoolSortField::Name);
        }
        self.cursor = 0;
    }

    pub const fn toggle_sort_direction(&mut self) {
        self.sort_asc = !self.sort_asc;
        self.cursor = 0;
    }

    pub fn toggle_deck(&mut self, id: PlayerId) {
        if !self.selected.remove(&id) {
            self.selected.insert(id);
        }
    }

    pub fn select_filtered(&mut self, tournament: &Tournament) {
        for player in self.filtered_players(tournament) {
            self.selected.insert(player.id());
        }
    }

    pub fn unselect_filtered(&mut self, tournament: &Tournament) {
        for player in self.filtered_players(tournament) {
            self.selected.remove(&player.id());
        }
    }

    pub fn clear_selection(&mut self) {
        self.selected.clear();
    }

    #[must_use]
    pub fn matches_filters(&self, player: &RegisteredPlayer<'_>, search_lower: &str) -> bool {
        let info = player.info();

        if !self.include_archived && info.is_archived() {
            return false;
        }

        if !self.include_precons && info.is_precon() {
            return false;
        }

        if self.selected_only && !self.selected.contains(&player.id()) {
            return false;
        }

        match self.bracket_filter {
            PoolBracketFilter::All => {}
            PoolBracketFilter::Unassigned => {
                if info.bracket().is_some() {
                    return false;
                }
            }
            PoolBracketFilter::Bracket(target) => {
                if info.bracket() != Some(target) {
                    return false;
                }
            }
        }

        if let PoolTagFilter::Tag(tag) = &self.tag_filter
            && !info.has_tag(tag)
        {
            return false;
        }

        match self.color_mode {
            PoolColorFilterMode::ColorlessOnly => {
                if !info.color_identity().is_colorless() {
                    return false;
                }
            }
            PoolColorFilterMode::Exact => {
                if !self.color_filter.is_colorless() && info.color_identity() != self.color_filter {
                    return false;
                }
            }
            PoolColorFilterMode::Includes => {
                if !self.color_filter.is_colorless()
                    && (info.color_identity() & self.color_filter) != self.color_filter
                {
                    return false;
                }
            }
        }

        if !search_lower.is_empty() {
            let name_match = info.display_name().to_lowercase().contains(search_lower);
            let desc_match = info.description().to_lowercase().contains(search_lower);
            let tag_match = info
                .tags()
                .iter()
                .any(|t| t.to_lowercase().contains(search_lower));
            if !name_match && !desc_match && !tag_match {
                return false;
            }
        }

        true
    }

    #[must_use]
    pub fn filtered_players_with_last_played<'a>(
        &self,
        tournament: &'a Tournament,
    ) -> (Vec<RegisteredPlayer<'a>>, Option<HashMap<PlayerId, usize>>) {
        let search_lower = self.search.value().trim().to_lowercase();
        let mut players: Vec<RegisteredPlayer<'a>> = tournament
            .registered_players()
            .filter(|player| self.matches_filters(player, &search_lower))
            .collect();
        let last_played = (self.sort_by == PoolSortField::LastPlayed).then(|| last_played_map(tournament));
        sort_players(&mut players, self.sort_by, self.sort_asc, last_played.as_ref());
        (players, last_played)
    }

    #[must_use]
    pub fn filtered_players<'a>(&self, tournament: &'a Tournament) -> Vec<RegisteredPlayer<'a>> {
        self.filtered_players_with_last_played(tournament).0
    }

    #[must_use]
    pub fn format_row_summary(player: RegisteredPlayer<'_>, badge: LastPlayedBadge) -> String {
        let stats = player.stats();
        let wr_text = stats
            .wr()
            .map_or_else(|| "— WR".to_owned(), |wr| format!("{:.1}% WR", wr * 100.0));
        match badge {
            LastPlayedBadge::Game(game_idx) => format!(
                "Last #{} · {}G · {wr_text} · {:.0} Elo",
                game_idx + 1,
                stats.games(),
                stats.elo(),
            ),
            LastPlayedBadge::Never => {
                format!("Never · {}G · {wr_text} · {:.0} Elo", stats.games(), stats.elo())
            }
            LastPlayedBadge::Hidden => format!("{}G · {wr_text} · {:.0} Elo", stats.games(), stats.elo()),
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent, tournament: &Tournament) {
        if self.search_focused {
            match key.code {
                KeyCode::Esc | KeyCode::Enter => {
                    self.search_focused = false;
                }
                _ => {
                    if self.search.handle_key(key) {
                        self.cursor = 0;
                    }
                }
            }
            return;
        }

        let filtered = self.filtered_players(tournament);
        let len = filtered.len();

        match key.code {
            KeyCode::Esc | KeyCode::Char('o' | 'd') => self.close(),
            KeyCode::Char('/') => self.search_focused = true,
            KeyCode::Down | KeyCode::Char('j') => {
                if len > 0 && self.cursor + 1 < len {
                    self.cursor += 1;
                }
            }
            KeyCode::Up | KeyCode::Char('k') => {
                if self.cursor > 0 {
                    self.cursor -= 1;
                }
            }
            KeyCode::PageDown => {
                if len > 0 {
                    self.cursor = (self.cursor + 10).min(len - 1);
                }
            }
            KeyCode::PageUp => {
                self.cursor = self.cursor.saturating_sub(10);
            }
            KeyCode::Char(' ') | KeyCode::Enter => {
                if let Some(player) = filtered.get(self.cursor) {
                    self.toggle_deck(player.id());
                }
            }
            KeyCode::Char('w') => self.toggle_color_filter(MtgColor::White),
            KeyCode::Char('u') => self.toggle_color_filter(MtgColor::Blue),
            KeyCode::Char('b') => self.toggle_color_filter(MtgColor::Black),
            KeyCode::Char('r') => self.toggle_color_filter(MtgColor::Red),
            KeyCode::Char('g') => self.toggle_color_filter(MtgColor::Green),
            KeyCode::Char('0') => self.toggle_colorless_filter(),
            KeyCode::Char('=' | 'e') => self.toggle_exact_color_match(),
            KeyCode::Char('f') => self.set_bracket_filter(self.bracket_filter.next()),
            KeyCode::Char('t') => {
                let next_tag = self.tag_filter.next(tournament);
                self.set_tag_filter(next_tag);
            }
            KeyCode::Char('p') => self.set_include_precons(!self.include_precons),
            KeyCode::Char('a') => self.set_include_archived(!self.include_archived),
            KeyCode::Char('l') => self.set_selected_only(!self.selected_only),
            KeyCode::Char('s') => self.set_sort_field(self.sort_by.next()),
            KeyCode::Char('S') => self.toggle_sort_direction(),
            KeyCode::Char('c') => self.clear_filters(),
            KeyCode::Char('A') => self.select_filtered(tournament),
            KeyCode::Char('U') => self.unselect_filtered(tournament),
            KeyCode::Char('X') => self.clear_selection(),
            _ => {}
        }
    }

    pub fn render(&self, frame: &mut Frame, area: Rect, tournament: &Tournament) {
        let popup = fixed_centered_rect(104, 32, area);
        frame.render_widget(Clear, popup);

        let outer = card_block("Next Deck Pool Picker (Space toggle, Esc Done)", true);
        let inner = outer.inner(popup);
        frame.render_widget(outer, popup);

        if inner.height < 8 || inner.width < 20 {
            return;
        }

        let (filtered, last_played) = self.filtered_players_with_last_played(tournament);
        let filtered_count = filtered.len();
        let selected_count = self.selected_count(tournament);
        let filtered_selected_count = filtered
            .iter()
            .filter(|player| self.selected.contains(&player.id()))
            .count();

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1),
                Constraint::Length(3),
                Constraint::Length(2),
                Constraint::Length(1),
                Constraint::Min(1),
                Constraint::Length(1),
            ])
            .split(inner);

        if let Some(&status_rect) = chunks.first() {
            let status_text = if selected_count == 0 {
                Span::styled(
                    "Using default eligible pool (select decks to restrict)",
                    Style::new().fg(color(COLORS.subtext0)),
                )
            } else {
                Span::styled(
                    format!("Restricting next deck to {selected_count} selected"),
                    Style::new().fg(color(COLORS.blue)).add_modifier(Modifier::BOLD),
                )
            };
            let line = Line::from(vec![
                status_text,
                Span::raw("   "),
                pill_span(
                    format!("{selected_count} selected"),
                    if selected_count > 0 {
                        COLORS.blue
                    } else {
                        COLORS.overlay1
                    },
                ),
                Span::raw(" "),
                pill_span(format!("{filtered_count} shown"), COLORS.sapphire),
            ]);
            frame.render_widget(Paragraph::new(line).style(surface_style()), status_rect);
        }

        if let Some(&search_rect) = chunks.get(1) {
            let block = card_block(
                "Search (/), Bracket (f), Tag (t), Sort (s/S)",
                self.search_focused,
            );
            let search_inner = block.inner(search_rect);
            frame.render_widget(block, search_rect);

            let mut line = self
                .search
                .render_line("Filter by name, description, or tag...", self.search_focused);
            line.spans.push(Span::raw("   "));
            line.spans
                .push(pill_span(self.bracket_filter.to_string(), COLORS.blue));
            line.spans.push(Span::raw(" "));
            line.spans
                .push(pill_span(self.tag_filter.to_string(), COLORS.lavender));
            line.spans.push(Span::raw(" "));
            let dir_arrow = if self.sort_asc { "↑" } else { "↓" };
            line.spans.push(pill_span(
                format!("{} {dir_arrow}", self.sort_by),
                COLORS.sapphire,
            ));
            frame.render_widget(Paragraph::new(line).style(surface_style()), search_inner);
        }

        if let Some(&filter_rect) = chunks.get(2) {
            let colorless_only = self.color_mode == PoolColorFilterMode::ColorlessOnly;
            let exact_match = self.color_mode == PoolColorFilterMode::Exact;

            let mut spans = vec![Span::styled("Colors: ", Style::new().fg(color(COLORS.subtext0)))];
            for &mtg_color in MtgColor::VARIANTS {
                let active = !colorless_only && self.color_filter.has_color(mtg_color);
                let style = if active {
                    Style::new()
                        .fg(color(COLORS.crust))
                        .bg(color(color_accent(mtg_color)))
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::new().fg(color(COLORS.subtext1)).bg(color(COLORS.surface1))
                };
                spans.push(Span::styled(format!(" {} ", mtg_color.letter()), style));
                spans.push(Span::raw(" "));
            }
            spans.push(segment_span("C (0)", colorless_only));
            spans.push(Span::raw(" "));
            spans.push(segment_span(
                if exact_match { "Exact (=)" } else { "Includes (=)" },
                exact_match,
            ));
            spans.push(Span::raw("   "));
            let precons_box = if self.include_precons { "[x]" } else { "[ ]" };
            let archived_box = if self.include_archived { "[x]" } else { "[ ]" };
            let sel_box = if self.selected_only { "[x]" } else { "[ ]" };
            spans.push(Span::styled(
                format!("{precons_box} Precons(p)  {archived_box} Archived(a)  {sel_box} Selected only(l)"),
                Style::new().fg(color(COLORS.subtext1)),
            ));
            frame.render_widget(
                Paragraph::new(Line::from(spans)).style(surface_style()),
                filter_rect,
            );
        }

        if let Some(&bulk_rect) = chunks.get(3) {
            let line = Line::from(vec![
                Span::styled(
                    "[A] ",
                    Style::new().fg(color(COLORS.blue)).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("Select Filtered ({filtered_count})  "),
                    Style::new().fg(color(COLORS.text)),
                ),
                Span::styled(
                    "[U] ",
                    Style::new().fg(color(COLORS.blue)).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("Unselect Filtered ({filtered_selected_count})  "),
                    Style::new().fg(color(COLORS.text)),
                ),
                Span::styled(
                    "[X] ",
                    Style::new().fg(color(COLORS.red)).add_modifier(Modifier::BOLD),
                ),
                Span::styled("Clear Pool  ", Style::new().fg(color(COLORS.text))),
                Span::styled(
                    "[c] ",
                    Style::new().fg(color(COLORS.yellow)).add_modifier(Modifier::BOLD),
                ),
                Span::styled("Clear Filters", Style::new().fg(color(COLORS.text))),
            ]);
            frame.render_widget(Paragraph::new(line).style(surface_style()), bulk_rect);
        }

        if let Some(&list_rect) = chunks.get(4) {
            if filtered.is_empty() {
                frame.render_widget(
                    Paragraph::new("No decks match the current filters.")
                        .style(Style::new().fg(color(COLORS.subtext0)).bg(color(COLORS.surface0))),
                    list_rect,
                );
            } else {
                let clamped = self.cursor.min(filtered.len().saturating_sub(1));
                let items: Vec<ListItem<'static>> = filtered
                    .iter()
                    .enumerate()
                    .map(|(idx, player)| {
                        let is_selected = self.selected.contains(&player.id());
                        let check = if is_selected { "[x] " } else { "[ ] " };
                        let marker = if idx == clamped { "▶ " } else { "  " };
                        let info = player.info();
                        let badge = last_played.as_ref().map_or(LastPlayedBadge::Hidden, |map| {
                            map.get(&player.id())
                                .copied()
                                .map_or(LastPlayedBadge::Never, LastPlayedBadge::Game)
                        });
                        let summary = Self::format_row_summary(*player, badge);

                        let mut spans = vec![
                            Span::styled(marker, Style::new().fg(color(COLORS.blue))),
                            Span::styled(
                                check,
                                Style::new().fg(if is_selected {
                                    color(COLORS.green)
                                } else {
                                    color(COLORS.overlay1)
                                }),
                            ),
                            Span::styled(
                                format!("{:<26} ", info.name()),
                                Style::new()
                                    .fg(if info.is_archived() {
                                        color(COLORS.subtext0)
                                    } else {
                                        color(COLORS.text)
                                    })
                                    .add_modifier(if is_selected {
                                        Modifier::BOLD
                                    } else {
                                        Modifier::empty()
                                    }),
                            ),
                        ];
                        spans.extend(mana_pip_spans(info.color_identity()));
                        spans.push(Span::raw(" "));
                        if let Some(bracket) = info.bracket() {
                            spans.push(pill_span(bracket.short_label(), bracket_accent(bracket)));
                            spans.push(Span::raw(" "));
                        }
                        if info.is_precon() {
                            spans.push(pill_span("Precon", COLORS.teal));
                            spans.push(Span::raw(" "));
                        }
                        if info.is_archived() {
                            spans.push(pill_span("Archived", COLORS.overlay1));
                            spans.push(Span::raw(" "));
                        }
                        spans.push(Span::styled(summary, Style::new().fg(color(COLORS.subtext0))));
                        ListItem::new(Line::from(spans))
                    })
                    .collect();

                let mut list_state = ListState::default().with_selected(Some(clamped));
                frame.render_stateful_widget(
                    List::new(items)
                        .style(surface_style())
                        .highlight_style(selected_row_style()),
                    list_rect,
                    &mut list_state,
                );
            }
        }

        if let Some(&hint_rect) = chunks.get(5) {
            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled(
                        "w/u/b/r/g",
                        Style::new().fg(color(COLORS.yellow)).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(" Colors  ", Style::new().fg(color(COLORS.subtext0))),
                    Span::styled(
                        "Space",
                        Style::new().fg(color(COLORS.green)).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(" Toggle  ", Style::new().fg(color(COLORS.subtext0))),
                    Span::styled(
                        "Esc/o",
                        Style::new().fg(color(COLORS.blue)).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(" Done", Style::new().fg(color(COLORS.subtext0))),
                ]))
                .style(surface_style()),
                hint_rect,
            );
        }
    }
}

fn last_played_map(tournament: &Tournament) -> HashMap<PlayerId, usize> {
    let mut map = HashMap::new();
    for (game_idx, game) in tournament.games().iter().enumerate() {
        for player in game.players() {
            map.insert(player.id(), game_idx);
        }
    }
    map
}

fn sort_players(
    players: &mut [RegisteredPlayer<'_>],
    field: PoolSortField,
    asc: bool,
    last_played: Option<&HashMap<PlayerId, usize>>,
) {
    players.sort_by(|a, b| {
        let ord = match field {
            PoolSortField::Name => a
                .info()
                .display_name()
                .to_lowercase()
                .cmp(&b.info().display_name().to_lowercase()),
            PoolSortField::Elo => a.stats().elo().total_cmp(&b.stats().elo()),
            PoolSortField::WinRate => a.stats().wr_unwrap().total_cmp(&b.stats().wr_unwrap()),
            PoolSortField::Games => a.stats().games().cmp(&b.stats().games()),
            PoolSortField::Bracket => a.info().bracket().cmp(&b.info().bracket()),
            PoolSortField::LastPlayed => last_played
                .and_then(|m| m.get(&a.id()).copied())
                .cmp(&last_played.and_then(|m| m.get(&b.id()).copied())),
        };
        let ord = if asc { ord } else { ord.reverse() };
        ord.then_with(|| {
            a.info()
                .display_name()
                .to_lowercase()
                .cmp(&b.info().display_name().to_lowercase())
        })
        .then_with(|| a.info().name().cmp(b.info().name()))
        .then_with(|| a.id().cmp(&b.id()))
    });
}
