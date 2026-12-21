mod matches;
mod matchups;
mod overview;

use commander_tournament_core::{
    game::record::GameRecord,
    player::{PlayerId, RegisteredPlayer, info::PlayerInfo},
    tournament::Tournament,
};
use iced::{
    Element, Length,
    alignment::Vertical,
    widget::{button, column, container, row, space, text},
};
use iced_tea::{Component, Model, Signal};
use nerd_font_symbols::md;
use strum::VariantArray;

use crate::{
    components::{Paginator, PaginatorMsg, empty_card, mana_pips, pill, tag_pill},
    fonts::{FONT_BOLD, FONT_MEDIUM},
    models::tournament::TournamentModel,
    screens::ScreenKind,
    style::{self, COLORS, bracket_accent},
};

use super::editor::{DeckEditor, DeckEditorMsg, DeckEditorOut};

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

#[derive(Debug)]
pub struct DeckDetailState {
    deck_id: PlayerId,
    return_screen: ScreenKind,
    tab: DetailTab,
    paginator: Paginator,
    editor: Option<DeckEditor>,
}

impl DeckDetailState {
    #[must_use]
    pub const fn new(deck_id: PlayerId, return_screen: ScreenKind) -> Self {
        Self {
            deck_id,
            return_screen,
            tab: DetailTab::Overview,
            paginator: Paginator::compact(),
            editor: None,
        }
    }

    #[must_use]
    pub const fn deck_id(&self) -> PlayerId {
        self.deck_id
    }

    #[must_use]
    pub const fn return_screen(&self) -> ScreenKind {
        self.return_screen
    }
}

#[derive(Debug, Clone, derive_more::From)]
pub enum DeckDetailMsg {
    #[from(ignore)]
    OpenDeck(PlayerId),
    Close,
    #[from(ignore)]
    SetTab(DetailTab),
    Paginator(PaginatorMsg),
    #[from(ignore)]
    PracticeDeck(PlayerId),
    #[from(ignore)]
    OpenMoxfield(String),
    #[from(ignore)]
    ToggleFocus(PlayerId),
    #[from(ignore)]
    OpenEditDeck(PlayerId),
    CloseEditor,
    Editor(DeckEditorMsg),
}

#[derive(Debug, Clone)]
pub enum DeckDetailOut {
    Close,
    UpdateDeck(PlayerId, PlayerInfo),
    DeleteDeck(PlayerId),
    MergeDecks { target: PlayerId, other: PlayerId },
    PracticeDeck(PlayerId),
}

impl Model for DeckDetailState {
    type Message = DeckDetailMsg;
    type OutMessage = DeckDetailOut;
    type Context<'a>
        = &'a TournamentModel
    where
        Self: 'a;

    fn update<'a>(
        &'a mut self,
        message: Self::Message,
        context: Self::Context<'a>,
    ) -> anyhow::Result<Signal<Self::Message, Self::OutMessage>> {
        match message {
            DeckDetailMsg::OpenDeck(id) => {
                self.deck_id = id;
                self.tab = DetailTab::Overview;
                self.paginator.reset();
                self.editor = None;
                Signal::done()
            }
            DeckDetailMsg::Close => {
                self.editor = None;
                Signal::out(DeckDetailOut::Close).ok()
            }
            DeckDetailMsg::SetTab(tab) => {
                self.tab = tab;
                self.paginator.reset();
                Signal::done()
            }
            DeckDetailMsg::Paginator(msg) => {
                let _ = self.paginator.update(msg, 0)?;
                Signal::done()
            }
            DeckDetailMsg::PracticeDeck(id) => Signal::out(DeckDetailOut::PracticeDeck(id)).ok(),
            DeckDetailMsg::OpenMoxfield(url) => {
                if let Err(err) = opener::open(&url) {
                    log::warn!("Failed to open Moxfield link {url}: {err}");
                }
                Signal::done()
            }
            DeckDetailMsg::ToggleFocus(id) => {
                if let Some(tournament) = context.tournament()
                    && let Some(info) = tournament.get_player_info(&id)
                {
                    let updated = info.clone().with_is_focus(!info.is_focus());
                    return Signal::out(DeckDetailOut::UpdateDeck(id, updated)).ok();
                }
                Signal::done()
            }
            DeckDetailMsg::OpenEditDeck(id) => {
                if let Some(tournament) = context.tournament()
                    && let Some(info) = tournament.get_player_info(&id)
                {
                    self.editor = Some(DeckEditor::from_existing(id, info, tournament));
                }
                Signal::done()
            }
            DeckDetailMsg::CloseEditor => {
                self.editor = None;
                Signal::done()
            }
            DeckDetailMsg::Editor(msg) => {
                let (Some(editor), Some(tournament)) = (&mut self.editor, context.tournament()) else {
                    return Signal::done();
                };
                editor.map_update(msg, tournament, |out| {
                    Ok(match out {
                        DeckEditorOut::Close => Signal::msg(DeckDetailMsg::CloseEditor),
                        DeckEditorOut::Delete(id) => Signal::out(DeckDetailOut::DeleteDeck(id))
                            .chain(Signal::out(DeckDetailOut::Close)),
                        DeckEditorOut::Merge { target, other } => {
                            Signal::out(DeckDetailOut::MergeDecks { target, other })
                                .chain(Signal::msg(DeckDetailMsg::CloseEditor))
                        }
                        DeckEditorOut::Save { editing_id, info } => {
                            let save = editing_id.map_or_else(Signal::default, |id| {
                                Signal::out(DeckDetailOut::UpdateDeck(id, info))
                            });
                            save.chain(Signal::msg(DeckDetailMsg::CloseEditor))
                        }
                    })
                })
            }
        }
    }
}

impl Component for DeckDetailState {
    fn render<'a>(&'a self, context: Self::Context<'a>) -> Element<'a, Self::Message> {
        let Some(tournament) = context.tournament() else {
            return empty_card(
                md::MD_FOLDER_OPEN_OUTLINE,
                "No tournament file open",
                "Create a new file or open an existing .ron file from the top bar.",
                Some(
                    button(text(format!("Back to {}", self.return_screen)).size(13))
                        .padding([8, 14])
                        .style(style::secondary_button)
                        .on_press(DeckDetailMsg::Close)
                        .into(),
                ),
            );
        };

        let Some(player) = tournament.get_registered_player(self.deck_id) else {
            return empty_card(
                md::MD_CARDS_OUTLINE,
                "Deck not found",
                "This deck is no longer registered in the current tournament.",
                Some(
                    button(text(format!("Back to {}", self.return_screen)).size(13))
                        .padding([8, 14])
                        .style(style::secondary_button)
                        .on_press(DeckDetailMsg::Close)
                        .into(),
                ),
            );
        };

        render_deck_detail(
            tournament,
            player,
            self.return_screen,
            self.tab,
            &self.paginator,
            self.editor.as_ref(),
        )
    }
}

fn render_deck_detail<'a>(
    tournament: &'a Tournament,
    player: RegisteredPlayer<'a>,
    return_screen: ScreenKind,
    active_tab: DetailTab,
    detail_paginator: &'a Paginator,
    editor: Option<&'a DeckEditor>,
) -> Element<'a, DeckDetailMsg> {
    let id = player.id();

    let mut seat_games = [0_u32; 4];
    let mut seat_wins = [0_u32; 4];
    let mut deck_games: Vec<(usize, &'a GameRecord)> = Vec::new();

    for (gid, record) in tournament.games().iter().enumerate() {
        if !record.has_player(id) {
            continue;
        }
        deck_games.push((gid, record));

        let mut winner_counted = false;
        for (seat_idx, mp) in record.players().iter().enumerate() {
            if mp.id() == id
                && let (Some(g), Some(w)) = (seat_games.get_mut(seat_idx), seat_wins.get_mut(seat_idx))
            {
                *g += 1;
                if !winner_counted && record.winner() == id {
                    *w += 1;
                    winner_counted = true;
                }
            }
        }
    }

    let header = render_detail_header(player, return_screen);
    let tab_bar = render_detail_tabs(active_tab);

    let mut content = column![header].spacing(16).width(Length::Fill);

    if let Some(ed) = editor {
        content = content.push(ed.view_into(tournament));
    }

    content = content.push(tab_bar);

    let tab_body: Element<'a, DeckDetailMsg> = match active_tab {
        DetailTab::Overview => {
            overview::render_overview_tab(tournament, player, &seat_games, &seat_wins, &deck_games)
        }
        DetailTab::VsDecks => matchups::render_vs_decks_tab(tournament, id, detail_paginator),
        DetailTab::VsIdentities => matchups::render_vs_identities_tab(tournament, id),
        DetailTab::Matches => matches::render_matches_tab(tournament, id, &deck_games, detail_paginator),
    };

    content.push(tab_body).into()
}

fn render_detail_header(
    player: RegisteredPlayer<'_>,
    return_screen: ScreenKind,
) -> Element<'_, DeckDetailMsg> {
    let id = player.id();
    let info = player.info();

    let back_btn = button(
        row![
            text(md::MD_ARROW_LEFT).size(15),
            text(format!("Back to {return_screen}")).size(13),
        ]
        .spacing(6)
        .align_y(Vertical::Center),
    )
    .padding([8, 12])
    .style(style::secondary_button)
    .on_press(DeckDetailMsg::Close);

    let mut badges = row![mana_pips(info.color_identity())]
        .spacing(8)
        .align_y(Vertical::Center);
    if let Some(bracket) = info.bracket() {
        badges = badges.push(pill(bracket.short_label(), bracket_accent(bracket)));
    }
    if info.is_focus() {
        badges = badges.push(pill("Focus", COLORS.yellow));
    }
    if info.is_precon() {
        badges = badges.push(pill("Precon", COLORS.teal));
    }
    if info.is_archived() {
        badges = badges.push(pill("Archived", COLORS.overlay1));
    }

    let focus_icon = if info.is_focus() {
        md::MD_STAR
    } else {
        md::MD_STAR_OUTLINE
    };

    let mut header_actions = row![
        button(
            row![text(focus_icon).size(14), text("Focus").size(13)]
                .spacing(6)
                .align_y(Vertical::Center),
        )
        .padding([8, 12])
        .style(style::segment_button(info.is_focus()))
        .on_press(DeckDetailMsg::ToggleFocus(id)),
    ]
    .spacing(8)
    .align_y(Vertical::Center);
    if let Some(link) = info.moxfield_link() {
        header_actions = header_actions.push(
            button(
                row![text(md::MD_OPEN_IN_NEW).size(14), text("Moxfield").size(13)]
                    .spacing(6)
                    .align_y(Vertical::Center),
            )
            .padding([8, 12])
            .style(style::secondary_button)
            .on_press(DeckDetailMsg::OpenMoxfield(link)),
        );
    }
    header_actions = header_actions
        .push(
            button(
                row![text(md::MD_PENCIL_OUTLINE).size(14), text("Edit").size(13)]
                    .spacing(6)
                    .align_y(Vertical::Center),
            )
            .padding([8, 12])
            .style(style::secondary_button)
            .on_press(DeckDetailMsg::OpenEditDeck(id)),
        )
        .push(
            button(
                row![
                    text(md::MD_TARGET).size(14),
                    text("Practice This Deck").font(FONT_BOLD).size(13),
                ]
                .spacing(6)
                .align_y(Vertical::Center),
            )
            .padding([8, 14])
            .style(style::primary_button)
            .on_press(DeckDetailMsg::PracticeDeck(id)),
        );

    let mut title_block = column![
        row![
            text(info.name().clone())
                .font(FONT_BOLD)
                .size(20)
                .color(COLORS.text),
            badges,
        ]
        .spacing(12)
        .align_y(Vertical::Center)
        .wrap(),
    ]
    .spacing(4)
    .width(Length::Fill);

    if !info.description().is_empty() {
        title_block = title_block.push(text(info.description().clone()).size(13).color(COLORS.subtext1));
    }

    if !info.tags().is_empty() {
        let tags_row = info
            .tags()
            .iter()
            .fold(row![].spacing(6).align_y(Vertical::Center), |r, tag| {
                r.push(tag_pill(tag.as_str()))
            });
        title_block = title_block.push(tags_row.wrap());
    }

    container(
        column![
            row![back_btn, space::horizontal(), header_actions]
                .spacing(12)
                .align_y(Vertical::Center)
                .width(Length::Fill),
            title_block,
        ]
        .spacing(12)
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding(16)
    .style(style::card)
    .into()
}

fn render_detail_tabs<'a>(active: DetailTab) -> Element<'a, DeckDetailMsg> {
    DetailTab::VARIANTS
        .iter()
        .copied()
        .fold(row![].spacing(6).align_y(Vertical::Center), |r, tab| {
            r.push(
                button(text(tab.to_string()).font(FONT_MEDIUM).size(13))
                    .padding([8, 14])
                    .style(style::segment_button(tab == active))
                    .on_press(DeckDetailMsg::SetTab(tab)),
            )
        })
        .into()
}
