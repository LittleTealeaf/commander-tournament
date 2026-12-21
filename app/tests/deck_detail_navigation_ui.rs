use std::collections::VecDeque;
use std::sync::Mutex;

use commander_tournament::{
    Component, Model, Signal,
    models::{
        file::FileModelMsg,
        tournament::{TournamentMessage, TournamentModel},
    },
    screens::{
        ScreenKind,
        decks::{DeckDetailMsg, DecksMsg},
        history::MatchHistoryMsg,
        overview::OverviewMsg,
        play::PlayMsg,
    },
    view::{AppView, AppViewMsg, AppViewOut},
};
use commander_tournament_core::{
    player::{PlayerId, info::PlayerInfo},
    tournament::Tournament,
};
use iced_test::simulator;

/// `iced_test::simulator` initializes shared renderer state that is not safe to
/// instantiate concurrently across test threads.
static SIMULATOR_LOCK: Mutex<()> = Mutex::new(());

fn setup_tournament_with_game() -> anyhow::Result<(TournamentModel, [PlayerId; 4])> {
    let mut tournament = Tournament::new();
    let urza = tournament.register_player(PlayerInfo::new("Urza".to_owned()))?;
    let kinnan = tournament.register_player(PlayerInfo::new("Kinnan".to_owned()))?;
    let atraxa = tournament.register_player(PlayerInfo::new("Atraxa".to_owned()))?;
    let tymna = tournament.register_player(PlayerInfo::new("Tymna".to_owned()))?;

    let game = tournament
        .create_match([urza, kinnan, atraxa, tymna])?
        .record(urza)?;
    tournament.record_game(game)?;

    let mut model = TournamentModel::default();
    model.update(
        TournamentMessage::File(FileModelMsg::OpenNew(Box::new(tournament))),
        (),
    )?;

    Ok((model, [urza, kinnan, atraxa, tymna]))
}

/// Drains all chained internal `AppViewMsg` signals produced by an update.
fn collect_signal(
    signal: Signal<AppViewMsg, AppViewOut>,
    queue: &mut VecDeque<AppViewMsg>,
    outs: &mut Vec<AppViewOut>,
) {
    match signal {
        Signal::Message(msg) => queue.push_back(msg),
        Signal::Out(out) => outs.push(out),
        Signal::Batch(signals) | Signal::Sequence(signals) => {
            for s in signals {
                collect_signal(s, queue, outs);
            }
        }
        Signal::OnError(inner, _) => collect_signal(*inner, queue, outs),
        Signal::Task(_) | Signal::Done => {}
    }
}

fn dispatch(
    view: &mut AppView,
    model: &TournamentModel,
    initial: AppViewMsg,
) -> anyhow::Result<Vec<AppViewOut>> {
    let mut queue = VecDeque::from([initial]);
    let mut outs = Vec::new();
    while let Some(msg) = queue.pop_front() {
        let signal = view.update(msg, model)?;
        collect_signal(signal, &mut queue, &mut outs);
    }
    Ok(outs)
}

#[test]
fn overview_deck_inspection_returns_to_overview_and_leaves_decks_tab_on_list() -> anyhow::Result<()> {
    let _guard = SIMULATOR_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (model, [urza, ..]) = setup_tournament_with_game()?;
    let mut view = AppView::default();

    // Open Urza from Overview leaderboard.
    dispatch(
        &mut view,
        &model,
        AppViewMsg::Overview(OverviewMsg::InspectDeck(urza)),
    )?;
    {
        let mut ui = simulator(view.view(&model));
        assert!(
            ui.find("Deck Details").is_ok(),
            "topbar should show Deck Details when inspecting a deck"
        );
        assert!(
            ui.find("Back to Overview").is_ok(),
            "detail header should show Back to Overview when opened from Overview"
        );
        assert!(
            ui.find("Urza").is_ok(),
            "detail view should display the inspected deck"
        );
    }

    // Hit Back -> returns to Overview.
    dispatch(&mut view, &model, AppViewMsg::DeckDetail(DeckDetailMsg::Close))?;
    {
        let mut ui = simulator(view.view(&model));
        assert!(
            ui.find("Back to Overview").is_err(),
            "deck detail should be closed after hitting Back"
        );
        assert!(
            ui.find("4 ranked decks").is_ok(),
            "closing detail should return to the Overview leaderboard"
        );
    }

    // Switch to Decks tab -> should show the Decks list, NOT Urza's detail.
    dispatch(&mut view, &model, AppViewMsg::SetScreen(ScreenKind::Decks))?;
    {
        let mut ui = simulator(view.view(&model));
        assert!(
            ui.find("Back to Decks").is_err(),
            "Decks tab should not be opened on a previously inspected deck"
        );
        assert!(
            ui.find("Add Deck").is_ok(),
            "Decks tab should render the decks list toolbar"
        );
        assert!(ui.find("Urza").is_ok(), "Decks list should include Urza");
        assert!(ui.find("Kinnan").is_ok(), "Decks list should include Kinnan");
    }

    Ok(())
}

#[test]
fn switching_sidebar_tab_dismisses_open_deck_detail() -> anyhow::Result<()> {
    let _guard = SIMULATOR_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (model, [urza, ..]) = setup_tournament_with_game()?;
    let mut view = AppView::default();

    dispatch(
        &mut view,
        &model,
        AppViewMsg::Overview(OverviewMsg::InspectDeck(urza)),
    )?;
    dispatch(&mut view, &model, AppViewMsg::SetScreen(ScreenKind::Decks))?;

    let mut ui = simulator(view.view(&model));
    assert!(
        ui.find("Deck Details").is_err(),
        "switching tabs via sidebar should close the deck detail overlay"
    );
    assert!(
        ui.find("Add Deck").is_ok(),
        "Decks tab should show the decks list after switching from an open deck detail"
    );

    Ok(())
}

#[test]
fn deck_detail_back_button_matches_play_decks_and_match_history() -> anyhow::Result<()> {
    let _guard = SIMULATOR_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (model, [urza, kinnan, ..]) = setup_tournament_with_game()?;
    let mut view = AppView::default();

    // Play -> InspectDeck -> Back to Play
    dispatch(&mut view, &model, AppViewMsg::SetScreen(ScreenKind::Play))?;
    dispatch(&mut view, &model, AppViewMsg::Play(PlayMsg::InspectDeck(urza)))?;
    {
        let mut ui = simulator(view.view(&model));
        assert!(
            ui.find("Back to Play").is_ok(),
            "inspecting a deck from Play should show Back to Play"
        );
    }
    dispatch(&mut view, &model, AppViewMsg::DeckDetail(DeckDetailMsg::Close))?;
    {
        let mut ui = simulator(view.view(&model));
        assert!(
            ui.find("Back to Play").is_err(),
            "closing deck detail from Play should return to Play"
        );
        assert!(
            ui.find("Generate Next Pod").is_ok(),
            "Play screen should be visible after closing deck detail"
        );
    }

    // Decks -> OpenDetail -> Back to Decks
    dispatch(&mut view, &model, AppViewMsg::SetScreen(ScreenKind::Decks))?;
    dispatch(&mut view, &model, AppViewMsg::Decks(DecksMsg::OpenDetail(urza)))?;
    {
        let mut ui = simulator(view.view(&model));
        assert!(
            ui.find("Back to Decks").is_ok(),
            "inspecting a deck from Decks should show Back to Decks"
        );
    }
    dispatch(&mut view, &model, AppViewMsg::DeckDetail(DeckDetailMsg::Close))?;
    {
        let mut ui = simulator(view.view(&model));
        assert!(
            ui.find("Add Deck").is_ok(),
            "closing deck detail from Decks should return to Decks list"
        );
    }

    // Match History -> InspectDeck -> Back to Match History
    dispatch(&mut view, &model, AppViewMsg::SetScreen(ScreenKind::MatchHistory))?;
    {
        let mut ui = simulator(view.view(&model));
        ui.click("Kinnan")?;
        let clicked: Vec<AppViewMsg> = ui.into_messages().collect();
        assert!(
            clicked
                .iter()
                .any(|m| matches!(m, AppViewMsg::History(MatchHistoryMsg::InspectDeck(id)) if *id == kinnan)),
            "clicking a deck name in Match History should emit MatchHistoryMsg::InspectDeck"
        );
    }
    dispatch(
        &mut view,
        &model,
        AppViewMsg::History(MatchHistoryMsg::InspectDeck(kinnan)),
    )?;
    {
        let mut ui = simulator(view.view(&model));
        assert!(
            ui.find("Back to Match History").is_ok(),
            "inspecting a deck from Match History should show Back to Match History"
        );
        assert!(ui.find("Kinnan").is_ok(), "detail view should display Kinnan");
    }
    dispatch(&mut view, &model, AppViewMsg::DeckDetail(DeckDetailMsg::Close))?;
    {
        let mut ui = simulator(view.view(&model));
        assert!(
            ui.find("Back to Match History").is_err(),
            "closing deck detail from Match History should return to Match History"
        );
        assert!(
            ui.find("1 games").is_ok(),
            "Match History screen should be visible after closing deck detail"
        );
    }

    Ok(())
}

#[test]
fn navigating_to_opponent_preserves_return_screen_and_practice_switches_to_play() -> anyhow::Result<()> {
    let _guard = SIMULATOR_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (model, [urza, kinnan, ..]) = setup_tournament_with_game()?;
    let mut view = AppView::default();

    // Open Urza from Overview, then click opponent Kinnan inside detail.
    dispatch(
        &mut view,
        &model,
        AppViewMsg::Overview(OverviewMsg::InspectDeck(urza)),
    )?;
    dispatch(
        &mut view,
        &model,
        AppViewMsg::DeckDetail(DeckDetailMsg::OpenDeck(kinnan)),
    )?;
    {
        let mut ui = simulator(view.view(&model));
        assert!(
            ui.find("Kinnan").is_ok(),
            "clicking an opponent inside deck detail should switch to that deck"
        );
        assert!(
            ui.find("Back to Overview").is_ok(),
            "switching to an opponent deck should preserve the originating return screen"
        );
    }

    // Practice This Deck closes deck detail and navigates to Play.
    dispatch(
        &mut view,
        &model,
        AppViewMsg::DeckDetail(DeckDetailMsg::PracticeDeck(kinnan)),
    )?;
    {
        let mut ui = simulator(view.view(&model));
        assert!(
            ui.find("Deck Details").is_err(),
            "Practice This Deck should close the deck detail overlay"
        );
        assert!(
            ui.find("Target Deck:").is_ok(),
            "Practice This Deck should navigate to Target Deck Practice on the Play screen"
        );
    }

    Ok(())
}
