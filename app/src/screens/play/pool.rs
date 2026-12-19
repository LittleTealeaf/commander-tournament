use std::collections::{BTreeSet, HashMap};

use commander_tournament_core::{
    player::{
        PlayerId, RegisteredPlayer,
        bracket::Bracket,
        color::{ColorIdentity, MtgColor},
    },
    tournament::Tournament,
};
use iced::{
    Element, Length,
    alignment::Vertical,
    widget::{button, checkbox, column, container, pick_list, row, scrollable, space, text, text_input},
};
use iced_tea::{Component, Model, Signal};
use nerd_font_symbols::md;
use strum::VariantArray;

use crate::{
    components::{mana_pips, pill},
    fonts::{FONT_BOLD, FONT_MEDIUM, FONT_SEMIBOLD},
    icons::{color_icon, colorless_icon},
    style::{self, COLORS, bracket_accent},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum PoolColorFilterMode {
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
    fn all_options() -> Vec<Self> {
        let mut opts = Vec::with_capacity(Bracket::VARIANTS.len() + 2);
        opts.push(Self::All);
        opts.push(Self::Unassigned);
        opts.extend(Bracket::VARIANTS.iter().copied().map(Self::Bracket));
        opts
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
    fn options(tournament: &Tournament) -> Vec<Self> {
        let tags = tournament.all_tags();
        let mut opts = Vec::with_capacity(tags.len() + 1);
        opts.push(Self::All);
        opts.extend(tags.into_iter().map(Self::Tag));
        opts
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

#[derive(Debug)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent UI drawer and filter/sort toggle flags"
)]
pub struct NextPoolPicker {
    open: bool,
    selected: BTreeSet<PlayerId>,
    search: String,
    color_filter: ColorIdentity,
    color_mode: PoolColorFilterMode,
    bracket_filter: PoolBracketFilter,
    tag_filter: PoolTagFilter,
    include_precons: bool,
    include_archived: bool,
    focus_only: bool,
    selected_only: bool,
    sort_by: PoolSortField,
    sort_asc: bool,
}

impl Default for NextPoolPicker {
    fn default() -> Self {
        Self {
            open: false,
            selected: BTreeSet::new(),
            search: String::new(),
            color_filter: ColorIdentity::COLORLESS,
            color_mode: PoolColorFilterMode::Includes,
            bracket_filter: PoolBracketFilter::All,
            tag_filter: PoolTagFilter::All,
            include_precons: false,
            include_archived: false,
            focus_only: false,
            selected_only: false,
            sort_by: PoolSortField::Name,
            sort_asc: true,
        }
    }
}

#[derive(Debug, Clone)]
pub enum NextPoolMsg {
    ToggleOpen,
    SearchChanged(String),
    ToggleColorFilter(MtgColor),
    ToggleColorlessFilter,
    ToggleExactColorMatch,
    BracketFilterChanged(PoolBracketFilter),
    TagFilterChanged(PoolTagFilter),
    ToggleIncludePrecons(bool),
    ToggleIncludeArchived(bool),
    ToggleFocusOnly(bool),
    ToggleSelectedOnly(bool),
    SortFieldChanged(PoolSortField),
    ToggleSortDirection,
    ClearFilters,
    ToggleDeck(PlayerId),
    SelectFiltered,
    SelectFocus,
    UnselectFiltered,
    ClearSelection,
}

impl NextPoolPicker {
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.open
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
        !self.search.trim().is_empty()
            || self.color_mode != PoolColorFilterMode::Includes
            || !self.color_filter.is_colorless()
            || self.bracket_filter != PoolBracketFilter::All
            || self.tag_filter != PoolTagFilter::All
            || self.include_precons
            || self.include_archived
            || self.focus_only
            || self.selected_only
    }

    fn clear_filters(&mut self) {
        self.search.clear();
        self.color_filter = ColorIdentity::COLORLESS;
        self.color_mode = PoolColorFilterMode::Includes;
        self.bracket_filter = PoolBracketFilter::All;
        self.tag_filter = PoolTagFilter::All;
        self.include_precons = false;
        self.include_archived = false;
        self.focus_only = false;
        self.selected_only = false;
    }

    fn matches_filters(&self, player: &RegisteredPlayer<'_>, search_lower: &str) -> bool {
        let info = player.info();

        if !self.include_archived && info.is_archived() {
            return false;
        }

        if !self.include_precons && info.is_precon() {
            return false;
        }

        if self.focus_only && !info.is_focus() {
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

    fn filtered_players_with_last_played<'a>(
        &self,
        tournament: &'a Tournament,
    ) -> (Vec<RegisteredPlayer<'a>>, Option<HashMap<PlayerId, usize>>) {
        let search_lower = self.search.trim().to_lowercase();
        let mut players: Vec<RegisteredPlayer<'a>> = tournament
            .registered_players()
            .filter(|player| self.matches_filters(player, &search_lower))
            .collect();
        let last_played = (self.sort_by == PoolSortField::LastPlayed).then(|| last_played_map(tournament));
        sort_players(&mut players, self.sort_by, self.sort_asc, last_played.as_ref());
        (players, last_played)
    }

    fn filtered_players<'a>(&self, tournament: &'a Tournament) -> Vec<RegisteredPlayer<'a>> {
        self.filtered_players_with_last_played(tournament).0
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

impl Model for NextPoolPicker {
    type Message = NextPoolMsg;
    type OutMessage = ();
    type Context<'a>
        = &'a Tournament
    where
        Self: 'a;

    fn update<'a>(
        &'a mut self,
        message: Self::Message,
        context: Self::Context<'a>,
    ) -> anyhow::Result<Signal<Self::Message, Self::OutMessage>> {
        match message {
            NextPoolMsg::ToggleOpen => {
                self.open = !self.open;
            }
            NextPoolMsg::SearchChanged(query) => {
                self.search = query;
            }
            NextPoolMsg::ToggleColorFilter(color) => {
                if self.color_mode == PoolColorFilterMode::ColorlessOnly {
                    self.color_mode = PoolColorFilterMode::Includes;
                }
                if self.color_filter.has_color(color) {
                    self.color_filter.remove_color(color);
                } else {
                    self.color_filter.add_color(color);
                }
            }
            NextPoolMsg::ToggleColorlessFilter => {
                if self.color_mode == PoolColorFilterMode::ColorlessOnly {
                    self.color_mode = PoolColorFilterMode::Includes;
                } else {
                    self.color_mode = PoolColorFilterMode::ColorlessOnly;
                    self.color_filter = ColorIdentity::COLORLESS;
                }
            }
            NextPoolMsg::ToggleExactColorMatch => {
                self.color_mode = match self.color_mode {
                    PoolColorFilterMode::Exact => PoolColorFilterMode::Includes,
                    PoolColorFilterMode::Includes | PoolColorFilterMode::ColorlessOnly => {
                        PoolColorFilterMode::Exact
                    }
                };
            }
            NextPoolMsg::BracketFilterChanged(filter) => {
                self.bracket_filter = filter;
            }
            NextPoolMsg::TagFilterChanged(filter) => {
                self.tag_filter = filter;
            }
            NextPoolMsg::ToggleIncludePrecons(include) => {
                self.include_precons = include;
            }
            NextPoolMsg::ToggleIncludeArchived(include) => {
                self.include_archived = include;
            }
            NextPoolMsg::ToggleFocusOnly(only) => {
                self.focus_only = only;
            }
            NextPoolMsg::ToggleSelectedOnly(only) => {
                self.selected_only = only;
            }
            NextPoolMsg::SortFieldChanged(field) => {
                if self.sort_by != field {
                    self.sort_by = field;
                    self.sort_asc = matches!(field, PoolSortField::Name);
                }
            }
            NextPoolMsg::ToggleSortDirection => {
                self.sort_asc = !self.sort_asc;
            }
            NextPoolMsg::ClearFilters => {
                self.clear_filters();
            }
            NextPoolMsg::ToggleDeck(id) => {
                if !self.selected.remove(&id) {
                    self.selected.insert(id);
                }
            }
            NextPoolMsg::SelectFiltered => {
                for player in self.filtered_players(context) {
                    self.selected.insert(player.id());
                }
            }
            NextPoolMsg::SelectFocus => {
                self.selected.clear();
                for player in context.registered_players() {
                    let info = player.info();
                    if info.is_focus() && !info.is_archived() {
                        self.selected.insert(player.id());
                    }
                }
            }
            NextPoolMsg::UnselectFiltered => {
                for player in self.filtered_players(context) {
                    self.selected.remove(&player.id());
                }
            }
            NextPoolMsg::ClearSelection => {
                self.selected.clear();
            }
        }

        Signal::done()
    }
}

impl Component for NextPoolPicker {
    fn render<'a>(&'a self, context: Self::Context<'a>) -> Element<'a, Self::Message> {
        let (filtered, last_played) = self.filtered_players_with_last_played(context);
        let filtered_count = filtered.len();
        let selected_count = self.selected_count(context);
        let filtered_selected_count = filtered
            .iter()
            .filter(|player| self.selected.contains(&player.id()))
            .count();

        let status_subtitle = if selected_count == 0 {
            text("Using default eligible pool (select decks to restrict)")
                .size(12)
                .color(COLORS.subtext0)
        } else {
            text(format!("Restricting next deck to {selected_count} selected"))
                .size(12)
                .color(COLORS.blue)
        };

        let header_row = row![
            text("Next Deck Pool").font(FONT_SEMIBOLD).size(13),
            status_subtitle,
            space::horizontal(),
            pill(
                format!("{selected_count} selected"),
                if selected_count > 0 {
                    COLORS.blue
                } else {
                    COLORS.overlay1
                },
            ),
            pill(format!("{filtered_count} shown"), COLORS.sapphire),
        ]
        .spacing(8)
        .align_y(Vertical::Center)
        .width(Length::Fill);

        let search_box = text_input("Filter by name, description, or tag...", &self.search)
            .on_input(NextPoolMsg::SearchChanged)
            .size(13)
            .padding([8, 12])
            .width(Length::Fill)
            .style(style::search_input);

        let bracket_picker = pick_list(
            PoolBracketFilter::all_options(),
            Some(self.bracket_filter),
            NextPoolMsg::BracketFilterChanged,
        )
        .text_size(12)
        .width(Length::Fixed(150.0))
        .padding([8, 10]);

        let tag_picker = pick_list(
            PoolTagFilter::options(context),
            Some(self.tag_filter.clone()),
            NextPoolMsg::TagFilterChanged,
        )
        .text_size(12)
        .width(Length::Fixed(140.0))
        .padding([8, 10]);

        let sort_picker = pick_list(
            PoolSortField::VARIANTS,
            Some(self.sort_by),
            NextPoolMsg::SortFieldChanged,
        )
        .text_size(12)
        .width(Length::Fixed(160.0))
        .padding([8, 10]);

        let sort_dir_icon = if self.sort_asc {
            md::MD_SORT_ASCENDING
        } else {
            md::MD_SORT_DESCENDING
        };
        let sort_dir_btn = button(text(sort_dir_icon).size(14))
            .padding([7, 10])
            .style(style::secondary_button)
            .on_press(NextPoolMsg::ToggleSortDirection);

        let mut clear_filters_btn = button(text("Clear Filters").size(12))
            .padding([7, 12])
            .style(style::secondary_button);
        if self.has_active_filters() {
            clear_filters_btn = clear_filters_btn.on_press(NextPoolMsg::ClearFilters);
        }

        let filter_row_1 = row![
            search_box,
            bracket_picker,
            tag_picker,
            sort_picker,
            sort_dir_btn,
            clear_filters_btn,
        ]
        .spacing(8)
        .align_y(Vertical::Center)
        .width(Length::Fill);

        let colorless_only = self.color_mode == PoolColorFilterMode::ColorlessOnly;
        let exact_match = self.color_mode == PoolColorFilterMode::Exact;

        let color_buttons = MtgColor::VARIANTS.iter().fold(
            row![text("Colors:").size(12).color(COLORS.subtext0)]
                .spacing(6)
                .align_y(Vertical::Center),
            |r, &color| {
                let selected = !colorless_only && self.color_filter.has_color(color);
                r.push(
                    button(color_icon(color))
                        .padding([5, 7])
                        .style(style::segment_button(selected))
                        .on_press(NextPoolMsg::ToggleColorFilter(color)),
                )
            },
        );

        let colorless_btn = button(colorless_icon())
            .padding([5, 7])
            .style(style::segment_button(colorless_only))
            .on_press(NextPoolMsg::ToggleColorlessFilter);

        let exact_btn = button(text(if exact_match { "Exact" } else { "Includes" }).size(11))
            .padding([5, 10])
            .style(style::segment_button(exact_match))
            .on_press(NextPoolMsg::ToggleExactColorMatch);

        let focus_only_check = checkbox(self.focus_only)
            .label("Focus only")
            .text_size(12)
            .on_toggle(NextPoolMsg::ToggleFocusOnly);

        let precons_check = checkbox(self.include_precons)
            .label("Include precons")
            .text_size(12)
            .on_toggle(NextPoolMsg::ToggleIncludePrecons);

        let archived_check = checkbox(self.include_archived)
            .label("Include archived")
            .text_size(12)
            .on_toggle(NextPoolMsg::ToggleIncludeArchived);

        let selected_only_check = checkbox(self.selected_only)
            .label("Selected only")
            .text_size(12)
            .on_toggle(NextPoolMsg::ToggleSelectedOnly);

        let filter_row_2 = row![
            color_buttons,
            colorless_btn,
            exact_btn,
            space::horizontal().width(8),
            focus_only_check,
            precons_check,
            archived_check,
            selected_only_check,
        ]
        .spacing(8)
        .align_y(Vertical::Center)
        .width(Length::Fill);

        let focus_count = context
            .players()
            .values()
            .filter(|info| info.is_focus() && !info.is_archived())
            .count();

        let mut select_filtered_btn = button(text(format!("Select Filtered ({filtered_count})")).size(12))
            .padding([6, 12])
            .style(style::secondary_button);
        if filtered_count > 0 {
            select_filtered_btn = select_filtered_btn.on_press(NextPoolMsg::SelectFiltered);
        }

        let mut select_focus_btn = button(text(format!("Select Focus ({focus_count})")).size(12))
            .padding([6, 12])
            .style(style::secondary_button);
        if focus_count > 0 {
            select_focus_btn = select_focus_btn.on_press(NextPoolMsg::SelectFocus);
        }

        let mut unselect_filtered_btn =
            button(text(format!("Unselect Filtered ({filtered_selected_count})")).size(12))
                .padding([6, 12])
                .style(style::secondary_button);
        if filtered_selected_count > 0 {
            unselect_filtered_btn = unselect_filtered_btn.on_press(NextPoolMsg::UnselectFiltered);
        }

        let mut clear_pool_btn = button(text("Clear Pool").size(12))
            .padding([6, 12])
            .style(style::secondary_button);
        if selected_count > 0 {
            clear_pool_btn = clear_pool_btn.on_press(NextPoolMsg::ClearSelection);
        }

        let done_btn = button(text("Done").font(FONT_BOLD).size(12))
            .padding([6, 14])
            .style(style::primary_button)
            .on_press(NextPoolMsg::ToggleOpen);

        let bulk_row = row![
            select_filtered_btn,
            select_focus_btn,
            unselect_filtered_btn,
            clear_pool_btn,
            space::horizontal(),
            done_btn,
        ]
        .spacing(8)
        .align_y(Vertical::Center)
        .width(Length::Fill);

        let list_content: Element<'a, NextPoolMsg> = if filtered.is_empty() {
            container(
                text("No decks match the current filters.")
                    .size(12)
                    .color(COLORS.subtext0),
            )
            .padding(16)
            .width(Length::Fill)
            .into()
        } else {
            filtered
                .into_iter()
                .fold(column![].spacing(6).width(Length::Fill), |col, player| {
                    let is_selected = self.selected.contains(&player.id());
                    let last_played_badge = last_played.as_ref().map_or(LastPlayedBadge::Hidden, |map| {
                        map.get(&player.id())
                            .copied()
                            .map_or(LastPlayedBadge::Never, LastPlayedBadge::Game)
                    });
                    col.push(render_pool_row(player, is_selected, last_played_badge))
                })
                .into()
        };

        let deck_list = scrollable(list_content)
            .height(Length::Fixed(260.0))
            .width(Length::Fill);

        column![header_row, filter_row_1, filter_row_2, bulk_row, deck_list]
            .spacing(10)
            .width(Length::Fill)
            .into()
    }
}

#[derive(Debug, Clone, Copy)]
enum LastPlayedBadge {
    Hidden,
    Never,
    Game(usize),
}

fn render_pool_row(
    player: RegisteredPlayer<'_>,
    is_selected: bool,
    last_played_badge: LastPlayedBadge,
) -> Element<'_, NextPoolMsg> {
    let id = player.id();
    let info = player.info();
    let stats = player.stats();

    let check = checkbox(is_selected).on_toggle(move |_| NextPoolMsg::ToggleDeck(id));

    let name = text(info.name().clone())
        .font(if is_selected { FONT_BOLD } else { FONT_MEDIUM })
        .size(13)
        .color(if info.is_archived() {
            COLORS.subtext0
        } else {
            COLORS.text
        });

    let mut label_row = row![name, mana_pips(info.color_identity())]
        .spacing(8)
        .align_y(Vertical::Center)
        .width(Length::Fill);

    if let Some(bracket) = info.bracket() {
        label_row = label_row.push(pill(bracket.short_label(), bracket_accent(bracket)));
    }
    if info.is_focus() {
        label_row = label_row.push(pill("Focus", COLORS.yellow));
    }
    if info.is_precon() {
        label_row = label_row.push(pill("Precon", COLORS.teal));
    }
    if info.is_archived() {
        label_row = label_row.push(pill("Archived", COLORS.overlay1));
    }

    let wr_text = stats
        .wr()
        .map_or_else(|| "— WR".to_owned(), |wr| format!("{:.1}% WR", wr * 100.0));
    let summary_text = match last_played_badge {
        LastPlayedBadge::Game(game_idx) => format!(
            "Last #{} · {}G · {wr_text} · {:.0} Elo",
            game_idx + 1,
            stats.games(),
            stats.elo(),
        ),
        LastPlayedBadge::Never => format!("Never · {}G · {wr_text} · {:.0} Elo", stats.games(), stats.elo()),
        LastPlayedBadge::Hidden => format!("{}G · {wr_text} · {:.0} Elo", stats.games(), stats.elo()),
    };

    label_row = label_row
        .push(space::horizontal())
        .push(text(summary_text).size(11).color(COLORS.subtext0));

    let row_btn = button(label_row)
        .padding([2, 4])
        .width(Length::Fill)
        .style(style::icon_button)
        .on_press(NextPoolMsg::ToggleDeck(id));

    container(
        row![check, row_btn]
            .spacing(8)
            .align_y(Vertical::Center)
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding([6, 10])
    .style(style::table_row(is_selected))
    .into()
}

#[cfg(test)]
mod tests {
    use commander_tournament_core::{game::next_mode::NextPlayerMode, player::info::PlayerInfo};

    use super::*;

    fn sample_tournament() -> (Tournament, [PlayerId; 5]) {
        let mut tourn = Tournament::new();

        let id_atraxa = tourn
            .register_player(
                PlayerInfo::new("Atraxa".to_owned())
                    .with_description("Superfriends".to_owned())
                    .with_color_identity(ColorIdentity::from_iter([
                        MtgColor::White,
                        MtgColor::Blue,
                        MtgColor::Black,
                        MtgColor::Green,
                    ]))
                    .with_bracket(Some(Bracket::HighPower))
                    .with_tags(["Control", "Counters"]),
            )
            .expect("register atraxa");

        let id_krenko = tourn
            .register_player(
                PlayerInfo::new("Krenko".to_owned())
                    .with_description("Goblin tokens".to_owned())
                    .with_color_identity(ColorIdentity::RED)
                    .with_bracket(Some(Bracket::Battlecruiser))
                    .with_tags(["Aggro"]),
            )
            .expect("register krenko");

        let id_eldrazi = tourn
            .register_player(
                PlayerInfo::new("Zhulodok".to_owned())
                    .with_description("Colorless cascade".to_owned())
                    .with_color_identity(ColorIdentity::COLORLESS)
                    .with_bracket(Some(Bracket::Battlecruiser))
                    .with_tags(["Ramp"]),
            )
            .expect("register zhulodok");

        let id_precon = tourn
            .register_player(
                PlayerInfo::new("Bumbleflower".to_owned())
                    .with_color_identity(ColorIdentity::BANT)
                    .with_is_precon(true)
                    .with_bracket(Some(Bracket::Battlecruiser)),
            )
            .expect("register precon");

        let id_archived = tourn
            .register_player(
                PlayerInfo::new("Old Deck".to_owned())
                    .with_color_identity(ColorIdentity::DIMIR)
                    .with_is_archived(true)
                    .with_bracket(Some(Bracket::Clash)),
            )
            .expect("register archived");

        (tourn, [id_atraxa, id_krenko, id_eldrazi, id_precon, id_archived])
    }

    fn filtered_ids(picker: &NextPoolPicker, tourn: &Tournament) -> Vec<PlayerId> {
        picker
            .filtered_players(tourn)
            .into_iter()
            .map(|p| p.id())
            .collect()
    }

    #[test]
    fn default_filters_exclude_precons_and_archived() {
        let (tourn, [atraxa, krenko, eldrazi, precon, archived]) = sample_tournament();
        let mut picker = NextPoolPicker::default();

        let ids = filtered_ids(&picker, &tourn);
        assert_eq!(ids.len(), 3, "should include only active non-precon decks");
        assert!(ids.contains(&atraxa));
        assert!(ids.contains(&krenko));
        assert!(ids.contains(&eldrazi));
        assert!(!ids.contains(&precon));
        assert!(!ids.contains(&archived));

        let _ = picker
            .update(NextPoolMsg::ToggleIncludePrecons(true), &tourn)
            .expect("toggle precons");
        let ids = filtered_ids(&picker, &tourn);
        assert!(ids.contains(&precon), "precon should appear when enabled");
        assert!(!ids.contains(&archived), "archived should remain hidden");

        let _ = picker
            .update(NextPoolMsg::ToggleIncludeArchived(true), &tourn)
            .expect("toggle archived");
        let ids = filtered_ids(&picker, &tourn);
        assert_eq!(ids.len(), 5, "all 5 decks should appear when both enabled");
    }

    #[test]
    fn search_bracket_tag_and_color_filters_work() {
        let (tourn, [atraxa, krenko, eldrazi, _, _]) = sample_tournament();
        let mut picker = NextPoolPicker::default();

        // Search by description
        let _ = picker
            .update(NextPoolMsg::SearchChanged("goblin".to_owned()), &tourn)
            .expect("search goblin");
        assert_eq!(filtered_ids(&picker, &tourn), vec![krenko]);

        // Search by tag
        let _ = picker
            .update(NextPoolMsg::SearchChanged("counters".to_owned()), &tourn)
            .expect("search counters");
        assert_eq!(filtered_ids(&picker, &tourn), vec![atraxa]);

        let _ = picker
            .update(NextPoolMsg::ClearFilters, &tourn)
            .expect("clear filters");

        // Bracket filter
        let _ = picker
            .update(
                NextPoolMsg::BracketFilterChanged(PoolBracketFilter::Bracket(Bracket::Battlecruiser)),
                &tourn,
            )
            .expect("bracket filter");
        let ids = filtered_ids(&picker, &tourn);
        assert_eq!(ids.len(), 2, "two Battlecruiser non-precon decks");
        assert!(ids.contains(&krenko));
        assert!(ids.contains(&eldrazi));

        // Tag filter
        let _ = picker
            .update(
                NextPoolMsg::TagFilterChanged(PoolTagFilter::Tag("Aggro".to_owned())),
                &tourn,
            )
            .expect("tag filter");
        assert_eq!(filtered_ids(&picker, &tourn), vec![krenko]);

        let _ = picker
            .update(NextPoolMsg::ClearFilters, &tourn)
            .expect("clear filters");

        // Color Includes vs Exact
        let _ = picker
            .update(NextPoolMsg::ToggleColorFilter(MtgColor::Green), &tourn)
            .expect("toggle green");
        assert_eq!(filtered_ids(&picker, &tourn), vec![atraxa]);

        let _ = picker
            .update(NextPoolMsg::ToggleExactColorMatch, &tourn)
            .expect("toggle exact");
        assert!(
            filtered_ids(&picker, &tourn).is_empty(),
            "Atraxa is 4-color, not exact mono-Green"
        );

        // ColorlessOnly
        let _ = picker
            .update(NextPoolMsg::ToggleColorlessFilter, &tourn)
            .expect("toggle colorless");
        assert_eq!(filtered_ids(&picker, &tourn), vec![eldrazi]);
    }

    #[test]
    fn bulk_select_unselect_and_clear_preserve_non_filtered() {
        let (tourn, [atraxa, krenko, eldrazi, _, _]) = sample_tournament();
        let mut picker = NextPoolPicker::default();

        // Select Atraxa directly
        let _ = picker
            .update(NextPoolMsg::ToggleDeck(atraxa), &tourn)
            .expect("toggle atraxa");
        assert_eq!(picker.selected_count(&tourn), 1);

        // Filter to Battlecruiser (Krenko + Zhulodok) and SelectFiltered
        let _ = picker
            .update(
                NextPoolMsg::BracketFilterChanged(PoolBracketFilter::Bracket(Bracket::Battlecruiser)),
                &tourn,
            )
            .expect("bracket battlecruiser");
        let _ = picker
            .update(NextPoolMsg::SelectFiltered, &tourn)
            .expect("select filtered");

        let pool = picker.effective_pool(&tourn);
        assert_eq!(pool.len(), 3, "Atraxa + Krenko + Zhulodok should be selected");
        assert!(pool.contains(&atraxa));
        assert!(pool.contains(&krenko));
        assert!(pool.contains(&eldrazi));

        // Narrow filter to "krenko" and UnselectFiltered: only Krenko removed
        let _ = picker
            .update(NextPoolMsg::SearchChanged("krenko".to_owned()), &tourn)
            .expect("search krenko");
        let _ = picker
            .update(NextPoolMsg::UnselectFiltered, &tourn)
            .expect("unselect filtered");

        let pool = picker.effective_pool(&tourn);
        assert_eq!(pool.len(), 2, "Atraxa and Zhulodok should remain selected");
        assert!(pool.contains(&atraxa));
        assert!(!pool.contains(&krenko));
        assert!(pool.contains(&eldrazi));

        // ToggleDeck removes existing selection
        let _ = picker
            .update(NextPoolMsg::ToggleDeck(atraxa), &tourn)
            .expect("toggle atraxa off");
        assert_eq!(picker.effective_pool(&tourn), vec![eldrazi]);

        // ClearSelection empties pool
        let _ = picker
            .update(NextPoolMsg::ClearSelection, &tourn)
            .expect("clear selection");
        assert_eq!(picker.effective_pool(&tourn), Vec::<PlayerId>::new());
    }

    #[test]
    fn effective_pool_drops_missing_ids_and_works_with_next_from_pool() {
        let (tourn, [atraxa, krenko, _, _, _]) = sample_tournament();
        let mut other_tourn = Tournament::new();
        for i in 0..10 {
            let _ = other_tourn
                .register_player(format!("Other {i}"))
                .expect("register other");
        }
        let foreign_id = other_tourn
            .registered_players()
            .map(|p| p.id())
            .find(|id| !tourn.players().contains_key(id))
            .expect("foreign player id not in sample tournament");

        let mut picker = NextPoolPicker::default();
        picker.selected.insert(atraxa);
        picker.selected.insert(krenko);
        picker.selected.insert(foreign_id);

        let pool = picker.effective_pool(&tourn);
        assert_eq!(pool.len(), 2, "foreign ID must be filtered out");
        assert!(!pool.contains(&foreign_id));

        let next = tourn.matchmaker().next_from_pool(NextPlayerMode::Default, &pool);
        assert!(
            next.is_some_and(|id| pool.contains(&id)),
            "next_from_pool must pick from the custom pool"
        );
    }

    fn tournament_with_varied_stats() -> (Tournament, [PlayerId; 5]) {
        let mut tourn = Tournament::new();

        let alpha = tourn
            .register_player(PlayerInfo::new("Alpha".to_owned()).with_bracket(None))
            .expect("register alpha");
        let beta = tourn
            .register_player(PlayerInfo::new("Beta".to_owned()).with_bracket(Some(Bracket::Battlecruiser)))
            .expect("register beta");
        let gamma = tourn
            .register_player(PlayerInfo::new("Gamma".to_owned()).with_bracket(Some(Bracket::HighPower)))
            .expect("register gamma");
        let delta = tourn
            .register_player(PlayerInfo::new("Delta".to_owned()).with_bracket(Some(Bracket::Exhibition)))
            .expect("register delta");
        let epsilon = tourn
            .register_player(PlayerInfo::new("Epsilon".to_owned()).with_bracket(Some(Bracket::Unlimited)))
            .expect("register epsilon");

        let bench1 = tourn
            .register_player(PlayerInfo::new("Bench 1".to_owned()).with_is_archived(true))
            .expect("register bench1");
        let bench2 = tourn
            .register_player(PlayerInfo::new("Bench 2".to_owned()).with_is_archived(true))
            .expect("register bench2");
        let bench3 = tourn
            .register_player(PlayerInfo::new("Bench 3".to_owned()).with_is_archived(true))
            .expect("register bench3");

        for (players, winner) in [
            ([alpha, beta, gamma, delta], alpha),
            ([beta, gamma, delta, bench1], beta),
            ([gamma, delta, bench1, bench2], gamma),
            ([delta, bench1, bench2, bench3], delta),
        ] {
            let game = tourn
                .create_match(players)
                .expect("create match")
                .record(winner)
                .expect("record winner");
            tourn.record_game(game).expect("record game");
        }

        (tourn, [alpha, beta, gamma, delta, epsilon])
    }

    #[test]
    fn default_sort_is_name_ascending_and_toggles_direction() {
        let (tourn, [atraxa, krenko, eldrazi, precon, archived]) = sample_tournament();
        let mut picker = NextPoolPicker::default();

        assert_eq!(
            filtered_ids(&picker, &tourn),
            vec![atraxa, krenko, eldrazi],
            "default sort should be ascending by display name"
        );

        let _ = picker
            .update(NextPoolMsg::ToggleSortDirection, &tourn)
            .expect("toggle sort direction");
        assert_eq!(
            filtered_ids(&picker, &tourn),
            vec![eldrazi, krenko, atraxa],
            "toggling sort direction should reverse name order"
        );

        let _ = picker
            .update(NextPoolMsg::ToggleIncludePrecons(true), &tourn)
            .expect("include precons");
        let _ = picker
            .update(NextPoolMsg::ToggleIncludeArchived(true), &tourn)
            .expect("include archived");
        assert_eq!(
            filtered_ids(&picker, &tourn),
            vec![eldrazi, archived, krenko, precon, atraxa],
            "descending name order should include precons and archived"
        );

        let _ = picker
            .update(NextPoolMsg::ToggleSortDirection, &tourn)
            .expect("toggle sort direction back to ascending");
        assert_eq!(
            filtered_ids(&picker, &tourn),
            vec![atraxa, precon, krenko, archived, eldrazi],
            "ascending name order should include precons and archived"
        );
    }

    #[test]
    fn sort_by_elo_win_rate_games_bracket_and_last_played() {
        let (tourn, [alpha, beta, gamma, delta, epsilon]) = tournament_with_varied_stats();
        let mut picker = NextPoolPicker::default();

        // Name default (ascending)
        assert_eq!(
            filtered_ids(&picker, &tourn),
            vec![alpha, beta, delta, epsilon, gamma],
            "Name ascending order should be Alpha, Beta, Delta, Epsilon, Gamma"
        );

        // Games: Delta (4), Gamma (3), Beta (2), Alpha (1), Epsilon (0)
        let _ = picker
            .update(NextPoolMsg::SortFieldChanged(PoolSortField::Games), &tourn)
            .expect("sort by games");
        assert_eq!(
            filtered_ids(&picker, &tourn),
            vec![delta, gamma, beta, alpha, epsilon],
            "Games should default to descending"
        );
        let _ = picker
            .update(NextPoolMsg::ToggleSortDirection, &tourn)
            .expect("toggle games asc");
        assert_eq!(
            filtered_ids(&picker, &tourn),
            vec![epsilon, alpha, beta, gamma, delta],
            "Games ascending should place fewest games first"
        );

        // WinRate: Alpha (100%), Beta (50%), Gamma (33.3%), Delta (25%), Epsilon (None -> 0%)
        let _ = picker
            .update(NextPoolMsg::SortFieldChanged(PoolSortField::WinRate), &tourn)
            .expect("sort by win rate");
        assert_eq!(
            filtered_ids(&picker, &tourn),
            vec![alpha, beta, gamma, delta, epsilon],
            "Win Rate should default to descending"
        );
        let _ = picker
            .update(NextPoolMsg::ToggleSortDirection, &tourn)
            .expect("toggle win rate asc");
        assert_eq!(
            filtered_ids(&picker, &tourn),
            vec![epsilon, delta, gamma, beta, alpha],
            "Win Rate ascending should place lowest win rate first"
        );

        // Bracket: Unlimited (5, Epsilon) > HighPower (4, Gamma) > Battlecruiser (2, Beta) > Exhibition (1, Delta) > None (Alpha)
        let _ = picker
            .update(NextPoolMsg::SortFieldChanged(PoolSortField::Bracket), &tourn)
            .expect("sort by bracket");
        assert_eq!(
            filtered_ids(&picker, &tourn),
            vec![epsilon, gamma, beta, delta, alpha],
            "Bracket should default to descending"
        );
        let _ = picker
            .update(NextPoolMsg::ToggleSortDirection, &tourn)
            .expect("toggle bracket asc");
        assert_eq!(
            filtered_ids(&picker, &tourn),
            vec![alpha, delta, beta, gamma, epsilon],
            "Bracket ascending should place None and lowest brackets first"
        );

        // LastPlayed: Delta (#4) > Gamma (#3) > Beta (#2) > Alpha (#1) > Epsilon (Never)
        let _ = picker
            .update(NextPoolMsg::SortFieldChanged(PoolSortField::LastPlayed), &tourn)
            .expect("sort by last played");
        assert_eq!(
            filtered_ids(&picker, &tourn),
            vec![delta, gamma, beta, alpha, epsilon],
            "Last Played should default to most recently played first"
        );
        let _ = picker
            .update(NextPoolMsg::ToggleSortDirection, &tourn)
            .expect("toggle last played asc");
        assert_eq!(
            filtered_ids(&picker, &tourn),
            vec![epsilon, alpha, beta, gamma, delta],
            "Last Played ascending should place never-played and oldest first"
        );

        // Elo: Alpha > Beta > Gamma > Epsilon (1500) > Delta
        let _ = picker
            .update(NextPoolMsg::SortFieldChanged(PoolSortField::Elo), &tourn)
            .expect("sort by elo");
        let mut expected_elo_desc = [alpha, beta, gamma, delta, epsilon];
        expected_elo_desc.sort_by(|a, b| {
            tourn
                .get_player_or_default_stats(*b)
                .elo()
                .total_cmp(&tourn.get_player_or_default_stats(*a).elo())
        });
        assert_eq!(
            filtered_ids(&picker, &tourn),
            expected_elo_desc,
            "Elo should default to descending"
        );
        assert_eq!(
            expected_elo_desc,
            [alpha, beta, gamma, epsilon, delta],
            "Elo ordering should distinguish all 5 decks"
        );

        let _ = picker
            .update(NextPoolMsg::ToggleSortDirection, &tourn)
            .expect("toggle elo asc");
        let mut expected_elo_asc = expected_elo_desc;
        expected_elo_asc.reverse();
        assert_eq!(
            filtered_ids(&picker, &tourn),
            expected_elo_asc,
            "Elo ascending should reverse Elo order"
        );

        // Re-selecting the active field keeps the current sort direction
        let _ = picker
            .update(NextPoolMsg::SortFieldChanged(PoolSortField::Elo), &tourn)
            .expect("re-select elo");
        assert_eq!(
            filtered_ids(&picker, &tourn),
            expected_elo_asc,
            "re-selecting the already-active sort field should preserve direction"
        );

        // Sort controls are not filters and are preserved across ClearFilters
        assert!(
            !picker.has_active_filters(),
            "changing sort field/direction should not mark filters as active"
        );
        let _ = picker
            .update(NextPoolMsg::ClearFilters, &tourn)
            .expect("clear filters");
        assert_eq!(
            filtered_ids(&picker, &tourn),
            expected_elo_asc,
            "ClearFilters should preserve sort field and direction"
        );

        // Switching back to Name resets direction to ascending
        let _ = picker
            .update(NextPoolMsg::SortFieldChanged(PoolSortField::Name), &tourn)
            .expect("sort by name again");
        assert_eq!(
            filtered_ids(&picker, &tourn),
            vec![alpha, beta, delta, epsilon, gamma],
            "switching back to Name should reset direction to ascending"
        );
    }

    #[test]
    fn focus_only_filter_and_select_focus() {
        let mut tourn = Tournament::new();
        let regular = tourn
            .register_player(PlayerInfo::new("Regular".to_owned()))
            .expect("register regular");
        let focus_a = tourn
            .register_player(PlayerInfo::new("Focus A".to_owned()).with_is_focus(true))
            .expect("register focus A");
        let focus_b = tourn
            .register_player(PlayerInfo::new("Focus B".to_owned()).with_is_focus(true))
            .expect("register focus B");
        let archived_focus = tourn
            .register_player(
                PlayerInfo::new("Archived Focus".to_owned())
                    .with_is_focus(true)
                    .with_is_archived(true),
            )
            .expect("register archived focus");

        let mut picker = NextPoolPicker::default();

        // Filter to focus decks only
        let _ = picker
            .update(NextPoolMsg::ToggleFocusOnly(true), &tourn)
            .expect("enable focus only");
        assert!(
            picker.has_active_filters(),
            "focus_only should count as an active filter"
        );
        assert_eq!(
            filtered_ids(&picker, &tourn),
            vec![focus_a, focus_b],
            "focus_only should show only active focus decks by default"
        );

        // Including archived shows archived focus decks too
        let _ = picker
            .update(NextPoolMsg::ToggleIncludeArchived(true), &tourn)
            .expect("include archived");
        assert_eq!(
            filtered_ids(&picker, &tourn),
            vec![archived_focus, focus_a, focus_b],
            "focus_only + include_archived should include archived focus decks"
        );

        // ClearFilters resets focus_only
        let _ = picker
            .update(NextPoolMsg::ClearFilters, &tourn)
            .expect("clear filters");
        assert!(
            !picker.has_active_filters(),
            "ClearFilters should reset focus_only"
        );

        // SelectFocus replaces any existing selection with active (non-archived) focus decks
        let _ = picker
            .update(NextPoolMsg::ToggleDeck(regular), &tourn)
            .expect("select regular");
        assert_eq!(
            picker.effective_pool(&tourn),
            vec![regular],
            "regular deck should initially be selected"
        );

        let _ = picker
            .update(NextPoolMsg::SelectFocus, &tourn)
            .expect("select focus decks");
        assert_eq!(
            picker.effective_pool(&tourn),
            vec![focus_a, focus_b],
            "SelectFocus should replace selection with active non-archived focus decks"
        );
    }
}
