use std::collections::BTreeSet;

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
    widget::{
        button, checkbox, column, container, pick_list, row, scrollable, space, text, text_input,
    },
};
use iced_tea::{Component, Model, Signal};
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

#[derive(Debug, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent UI drawer and filter toggle flags"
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
    selected_only: bool,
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
    ToggleSelectedOnly(bool),
    ClearFilters,
    ToggleDeck(PlayerId),
    SelectFiltered,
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
                if !self.color_filter.is_colorless()
                    && info.color_identity() != self.color_filter
                {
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

    fn filtered_players<'a>(&self, tournament: &'a Tournament) -> Vec<RegisteredPlayer<'a>> {
        let search_lower = self.search.trim().to_lowercase();
        let mut players: Vec<RegisteredPlayer<'a>> = tournament
            .registered_players()
            .filter(|player| self.matches_filters(player, &search_lower))
            .collect();
        players.sort_by(|a, b| {
            a.info()
                .display_name()
                .to_lowercase()
                .cmp(&b.info().display_name().to_lowercase())
                .then_with(|| a.info().name().cmp(b.info().name()))
                .then_with(|| a.id().cmp(&b.id()))
        });
        players
    }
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
            NextPoolMsg::ToggleSelectedOnly(only) => {
                self.selected_only = only;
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
        let filtered = self.filtered_players(context);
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
            text(format!(
                "Restricting next deck to {selected_count} selected"
            ))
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
        .width(Length::Fixed(160.0))
        .padding([8, 10]);

        let tag_picker = pick_list(
            PoolTagFilter::options(context),
            Some(self.tag_filter.clone()),
            NextPoolMsg::TagFilterChanged,
        )
        .text_size(12)
        .width(Length::Fixed(150.0))
        .padding([8, 10]);

        let mut clear_filters_btn = button(text("Clear Filters").size(12))
            .padding([7, 12])
            .style(style::secondary_button);
        if self.has_active_filters() {
            clear_filters_btn = clear_filters_btn.on_press(NextPoolMsg::ClearFilters);
        }

        let filter_row_1 = row![search_box, bracket_picker, tag_picker, clear_filters_btn]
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
            precons_check,
            archived_check,
            selected_only_check,
        ]
        .spacing(8)
        .align_y(Vertical::Center)
        .width(Length::Fill);

        let mut select_filtered_btn = button(text(format!("Select Filtered ({filtered_count})")).size(12))
            .padding([6, 12])
            .style(style::secondary_button);
        if filtered_count > 0 {
            select_filtered_btn = select_filtered_btn.on_press(NextPoolMsg::SelectFiltered);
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
                    col.push(render_pool_row(player, is_selected))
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

fn render_pool_row(
    player: RegisteredPlayer<'_>,
    is_selected: bool,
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
    if info.is_precon() {
        label_row = label_row.push(pill("Precon", COLORS.teal));
    }
    if info.is_archived() {
        label_row = label_row.push(pill("Archived", COLORS.overlay1));
    }

    label_row = label_row.push(space::horizontal()).push(
        text(format!("{}G · {:.0} Elo", stats.games(), stats.elo()))
            .size(11)
            .color(COLORS.subtext0),
    );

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
    use commander_tournament_core::{
        game::next_mode::NextPlayerMode,
        player::info::PlayerInfo,
    };

    use super::*;

    fn sample_tournament() -> (Tournament, [PlayerId; 5]) {
        let mut tourn = Tournament::new();

        let id_atraxa = tourn
            .register_player(
                PlayerInfo::new("Atraxa".to_owned())
                    .with_description("Superfriends".to_owned())
                    .with_color_identity(
                        ColorIdentity::from_iter([
                            MtgColor::White,
                            MtgColor::Blue,
                            MtgColor::Black,
                            MtgColor::Green,
                        ]),
                    )
                    .with_bracket(Some(Bracket::Optimized))
                    .with_tags(["Control", "Counters"]),
            )
            .expect("register atraxa");

        let id_krenko = tourn
            .register_player(
                PlayerInfo::new("Krenko".to_owned())
                    .with_description("Goblin tokens".to_owned())
                    .with_color_identity(ColorIdentity::RED)
                    .with_bracket(Some(Bracket::Core))
                    .with_tags(["Aggro"]),
            )
            .expect("register krenko");

        let id_eldrazi = tourn
            .register_player(
                PlayerInfo::new("Zhulodok".to_owned())
                    .with_description("Colorless cascade".to_owned())
                    .with_color_identity(ColorIdentity::COLORLESS)
                    .with_bracket(Some(Bracket::Core))
                    .with_tags(["Ramp"]),
            )
            .expect("register zhulodok");

        let id_precon = tourn
            .register_player(
                PlayerInfo::new("Bumbleflower".to_owned())
                    .with_color_identity(ColorIdentity::BANT)
                    .with_is_precon(true)
                    .with_bracket(Some(Bracket::Core)),
            )
            .expect("register precon");

        let id_archived = tourn
            .register_player(
                PlayerInfo::new("Old Deck".to_owned())
                    .with_color_identity(ColorIdentity::DIMIR)
                    .with_is_archived(true)
                    .with_bracket(Some(Bracket::Upgraded)),
            )
            .expect("register archived");

        (
            tourn,
            [id_atraxa, id_krenko, id_eldrazi, id_precon, id_archived],
        )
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
                NextPoolMsg::BracketFilterChanged(PoolBracketFilter::Bracket(Bracket::Core)),
                &tourn,
            )
            .expect("bracket filter");
        let ids = filtered_ids(&picker, &tourn);
        assert_eq!(ids.len(), 2, "two Core non-precon decks");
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

        // Filter to Core (Krenko + Zhulodok) and SelectFiltered
        let _ = picker
            .update(
                NextPoolMsg::BracketFilterChanged(PoolBracketFilter::Bracket(Bracket::Core)),
                &tourn,
            )
            .expect("bracket core");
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

        let next = NextPlayerMode::Default.next_from_pool(&tourn, &pool);
        assert!(
            next.is_some_and(|id| pool.contains(&id)),
            "next_from_pool must pick from the custom pool"
        );
    }
}
