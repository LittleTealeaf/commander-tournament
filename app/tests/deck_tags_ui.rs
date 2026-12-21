use std::sync::Mutex;

use commander_tournament::{
    Component, Model,
    models::{
        file::FileModelMsg,
        tournament::{TournamentMessage, TournamentModel},
    },
    screens::{
        decks::{DecksMsg, DecksState, TagFilter},
        overview::{OverviewMsg, OverviewState},
    },
};
use commander_tournament_core::{player::info::PlayerInfo, tournament::Tournament};
use iced_test::simulator;

/// `iced_test::simulator` initializes shared renderer state that is not safe to
/// instantiate concurrently across test threads.
static SIMULATOR_LOCK: Mutex<()> = Mutex::new(());

fn tournament_model_with_tagged_decks() -> anyhow::Result<TournamentModel> {
    let mut model = TournamentModel::default();
    model.update(
        TournamentMessage::File(FileModelMsg::OpenNew(Box::new(Tournament::new()))),
        (),
    )?;
    model.update(
        TournamentMessage::RegisterPlayer(
            PlayerInfo::new("Urza".to_owned()).with_tags(["Artifacts", "Combo"]),
        ),
        (),
    )?;
    model.update(
        TournamentMessage::RegisterPlayer(PlayerInfo::new("Kinnan".to_owned()).with_tags(["Combo", "Ramp"])),
        (),
    )?;
    model.update(
        TournamentMessage::RegisterPlayer(PlayerInfo::new("Atraxa".to_owned())),
        (),
    )?;
    Ok(model)
}

#[test]
fn tag_filter_display_formats_variants() {
    assert_eq!(
        TagFilter::All.to_string(),
        "All Tags",
        "TagFilter::All should display as 'All Tags'"
    );
    assert_eq!(
        TagFilter::Tag("Artifacts".to_owned()).to_string(),
        "Artifacts",
        "TagFilter::Tag should display the tag name"
    );
}

#[test]
fn decks_list_renders_tag_pills_filters_by_tag_and_clears() -> anyhow::Result<()> {
    let _guard = SIMULATOR_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let model = tournament_model_with_tagged_decks()?;
    let mut state = DecksState::default();

    {
        let mut ui = simulator(state.view(&model));
        assert!(ui.find("Urza").is_ok(), "Urza should be visible before filtering");
        assert!(
            ui.find("Kinnan").is_ok(),
            "Kinnan should be visible before filtering"
        );
        assert!(
            ui.find("Atraxa").is_ok(),
            "Atraxa should be visible before filtering"
        );
        assert!(
            ui.find("Artifacts").is_ok(),
            "Artifacts tag pill should be rendered in deck list"
        );
        assert!(
            ui.find("Ramp").is_ok(),
            "Ramp tag pill should be rendered in deck list"
        );
    }

    state.update(
        DecksMsg::TagFilterChanged(TagFilter::Tag("Artifacts".to_owned())),
        &model,
    )?;
    {
        let mut ui = simulator(state.view(&model));
        assert!(ui.find("Urza").is_ok(), "Urza should match Artifacts tag filter");
        assert!(
            ui.find("Kinnan").is_err(),
            "Kinnan should be filtered out by Artifacts tag filter"
        );
        assert!(
            ui.find("Atraxa").is_err(),
            "Atraxa should be filtered out by Artifacts tag filter"
        );
    }

    state.update(
        DecksMsg::TagFilterChanged(TagFilter::Tag("Combo".to_owned())),
        &model,
    )?;
    {
        let mut ui = simulator(state.view(&model));
        assert!(ui.find("Urza").is_ok(), "Urza should match Combo tag filter");
        assert!(ui.find("Kinnan").is_ok(), "Kinnan should match Combo tag filter");
        assert!(
            ui.find("Atraxa").is_err(),
            "Atraxa should be filtered out by Combo tag filter"
        );
    }

    state.update(DecksMsg::ClearFilters, &model)?;
    {
        let mut ui = simulator(state.view(&model));
        assert!(
            ui.find("Urza").is_ok(),
            "Urza should be visible after ClearFilters"
        );
        assert!(
            ui.find("Kinnan").is_ok(),
            "Kinnan should be visible after ClearFilters"
        );
        assert!(
            ui.find("Atraxa").is_ok(),
            "Atraxa should be visible after ClearFilters"
        );
    }
    Ok(())
}

#[test]
fn decks_list_search_matches_tags_case_insensitively() -> anyhow::Result<()> {
    let _guard = SIMULATOR_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let model = tournament_model_with_tagged_decks()?;
    let mut state = DecksState::default();

    state.update(DecksMsg::SearchChanged("rAmP".to_owned()), &model)?;
    let mut ui = simulator(state.view(&model));
    assert!(
        ui.find("Kinnan").is_ok(),
        "Kinnan should match case-insensitive tag search 'rAmP'"
    );
    assert!(
        ui.find("Urza").is_err(),
        "Urza should not match tag search 'rAmP'"
    );
    assert!(
        ui.find("Atraxa").is_err(),
        "Atraxa should not match tag search 'rAmP'"
    );
    Ok(())
}

#[test]
fn deck_detail_header_renders_tag_pills() -> anyhow::Result<()> {
    let _guard = SIMULATOR_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let model = tournament_model_with_tagged_decks()?;
    let urza_id = model
        .require_tournament()?
        .get_player_id(&"Urza".to_owned())
        .ok_or_else(|| anyhow::anyhow!("Urza should be registered"))?;

    let state = commander_tournament::screens::decks::DeckDetailState::new(
        urza_id,
        commander_tournament::screens::ScreenKind::Decks,
    );

    let mut ui = simulator(state.view(&model));
    assert!(ui.find("Urza").is_ok(), "detail header should render deck name");
    assert!(
        ui.find("Artifacts").is_ok(),
        "detail header should render Artifacts tag pill"
    );
    assert!(
        ui.find("Combo").is_ok(),
        "detail header should render Combo tag pill"
    );
    Ok(())
}

#[test]
fn overview_leaderboard_search_matches_tags_case_insensitively() -> anyhow::Result<()> {
    let _guard = SIMULATOR_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let model = tournament_model_with_tagged_decks()?;
    let mut state = OverviewState::default();

    state.update(OverviewMsg::SearchChanged("aRtIfAcTs".to_owned()), &model)?;
    {
        let mut ui = simulator(state.view(&model));
        assert!(
            ui.find("1 ranked decks").is_ok(),
            "case-insensitive tag search 'aRtIfAcTs' should match exactly 1 deck in leaderboard"
        );
        assert!(
            ui.find("Urza").is_ok(),
            "Urza should match case-insensitive leaderboard tag search 'aRtIfAcTs'"
        );
    }

    state.update(OverviewMsg::SearchChanged("cOmBo".to_owned()), &model)?;
    {
        let mut ui = simulator(state.view(&model));
        assert!(
            ui.find("2 ranked decks").is_ok(),
            "case-insensitive tag search 'cOmBo' should match 2 decks in leaderboard"
        );
        assert!(
            ui.find("Urza").is_ok(),
            "Urza should match leaderboard tag search 'cOmBo'"
        );
        assert!(
            ui.find("Kinnan").is_ok(),
            "Kinnan should match leaderboard tag search 'cOmBo'"
        );
    }

    state.update(OverviewMsg::SearchChanged("no-such-tag".to_owned()), &model)?;
    {
        let mut ui = simulator(state.view(&model));
        assert!(
            ui.find("0 ranked decks").is_ok(),
            "unmatched tag search should yield 0 ranked decks"
        );
        assert!(
            ui.find("No decks match the current leaderboard filters.").is_ok(),
            "unmatched tag search should show empty leaderboard state"
        );
    }
    Ok(())
}
