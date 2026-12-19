use std::sync::Mutex;

use commander_tournament::{
    Component, Model,
    models::{
        file::FileModelMsg,
        tournament::{TournamentMessage, TournamentModel},
    },
    screens::play::{NextPoolMsg, PlayMsg, PlayState, PodMode, PoolSortField},
};
use commander_tournament_core::{
    game::next_mode::NextPlayerMode,
    player::{PlayerId, bracket::Bracket, info::PlayerInfo},
    tournament::Tournament,
};
use iced_test::simulator;

/// `iced_test::simulator` initializes shared renderer state that is not safe to
/// instantiate concurrently across test threads.
static SIMULATOR_LOCK: Mutex<()> = Mutex::new(());

fn setup_tournament_with_history() -> anyhow::Result<(TournamentModel, [PlayerId; 5])> {
    let mut tournament = Tournament::new();
    let id_a = tournament.register_player(PlayerInfo::new("Aerith".to_owned()))?;
    let id_b = tournament.register_player(PlayerInfo::new("Cloud".to_owned()))?;
    let id_c = tournament.register_player(PlayerInfo::new("Tifa".to_owned()))?;
    let id_d = tournament.register_player(PlayerInfo::new("Barret".to_owned()))?;
    let id_e = tournament.register_player(PlayerInfo::new("Yuffie".to_owned()))?;

    // Game 1: Aerith plays in Seat 1, Cloud in Seat 2, Tifa in Seat 3, Barret in Seat 4.
    // Because Aerith has played Seat 1 once and Seat 2 zero times, seat reordering will
    // shift Aerith out of Seat 1 in the next pod.
    let game1 = tournament.create_match([id_a, id_b, id_c, id_d])?.record(id_b)?;
    tournament.record_game(game1)?;

    // Game 2: Yuffie plays 2 games (with Cloud, Tifa, Barret) so we can distinguish
    // LeastGames vs LongestBreak later if needed.
    let mut model = TournamentModel::default();
    model.update(
        TournamentMessage::File(FileModelMsg::OpenNew(Box::new(tournament))),
        (),
    )?;

    Ok((model, [id_a, id_b, id_c, id_d, id_e]))
}

#[test]
fn auto_next_toolbar_previews_next_target_deck_and_updates_with_rule() -> anyhow::Result<()> {
    let _guard = SIMULATOR_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    let mut tournament = Tournament::new();
    let id_a = tournament.register_player(PlayerInfo::new("Aerith".to_owned()))?;
    let id_b = tournament.register_player(PlayerInfo::new("Cloud".to_owned()))?;
    let id_c = tournament.register_player(PlayerInfo::new("Tifa".to_owned()))?;
    let id_d = tournament.register_player(PlayerInfo::new("Barret".to_owned()))?;
    let id_e = tournament.register_player(PlayerInfo::new("Yuffie".to_owned()))?;

    // Game 1: Aerith, Cloud, Tifa, Barret (Yuffie has 0 games).
    let g1 = tournament.create_match([id_a, id_b, id_c, id_d])?.record(id_a)?;
    tournament.record_game(g1)?;

    // Games 2 & 3: Yuffie plays twice with Cloud, Tifa, Barret, so Aerith has the
    // longest break (only played Game 1) and fewest games (1 game).
    let g2 = tournament.create_match([id_e, id_b, id_c, id_d])?.record(id_e)?;
    tournament.record_game(g2)?;
    let g3 = tournament.create_match([id_e, id_b, id_c, id_d])?.record(id_b)?;
    tournament.record_game(g3)?;

    // Game 4: Red XIII plays 1 game. Game 5: Aerith plays a 2nd game.
    // Final state: Red XIII has the fewest games (1), while Yuffie has the longest break (last played Game 3).
    let id_f = tournament.register_player(PlayerInfo::new("Red XIII".to_owned()))?;
    let g4 = tournament.create_match([id_f, id_b, id_c, id_d])?.record(id_f)?;
    tournament.record_game(g4)?;
    let g5 = tournament.create_match([id_a, id_b, id_c, id_d])?.record(id_a)?;
    tournament.record_game(g5)?;

    let mut model = TournamentModel::default();
    model.update(
        TournamentMessage::File(FileModelMsg::OpenNew(Box::new(tournament))),
        (),
    )?;

    let mut state = PlayState::default();
    state.update(PlayMsg::SetMode(PodMode::AutoNext), &model)?;

    // Under LeastGames, Red XIII (1 game) should be previewed.
    state.update(PlayMsg::SetNextMode(NextPlayerMode::LeastGames), &model)?;
    {
        let mut ui = simulator(state.view(&model));
        assert!(
            ui.find("Next target:").is_ok(),
            "Auto-Next toolbar should display 'Next target:' preview label"
        );
        assert!(
            ui.find("Red XIII").is_ok(),
            "LeastGames preview should show Red XIII"
        );
    }

    // Under LongestBreak, Yuffie (last played Game 3) should be previewed.
    state.update(PlayMsg::SetNextMode(NextPlayerMode::LongestBreak), &model)?;
    {
        let mut ui = simulator(state.view(&model));
        assert!(
            ui.find("Next target:").is_ok(),
            "Auto-Next toolbar should display 'Next target:' preview label"
        );
        assert!(
            ui.find("Yuffie").is_ok(),
            "LongestBreak preview should show Yuffie"
        );
        assert!(
            ui.find("Red XIII").is_err(),
            "LongestBreak preview should no longer show Red XIII"
        );
    }

    Ok(())
}

#[test]
fn deck_pool_picker_sorts_by_selected_field_and_direction() -> anyhow::Result<()> {
    let _guard = SIMULATOR_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    let mut tournament = Tournament::new();
    let alpha = tournament.register_player(PlayerInfo::new("Alpha".to_owned()).with_bracket(None))?;
    let beta = tournament
        .register_player(PlayerInfo::new("Beta".to_owned()).with_bracket(Some(Bracket::Battlecruiser)))?;
    let gamma = tournament
        .register_player(PlayerInfo::new("Gamma".to_owned()).with_bracket(Some(Bracket::HighPower)))?;
    let delta = tournament
        .register_player(PlayerInfo::new("Delta".to_owned()).with_bracket(Some(Bracket::Exhibition)))?;
    // Epsilon has 0 games so the Auto-Next "Next target:" preview always points to Epsilon,
    // leaving Alpha, Beta, Gamma, and Delta unique inside the pool list.
    let _epsilon = tournament
        .register_player(PlayerInfo::new("Epsilon".to_owned()).with_bracket(Some(Bracket::Unlimited)))?;

    let bench1 = tournament.register_player(PlayerInfo::new("Bench 1".to_owned()).with_is_archived(true))?;
    let bench2 = tournament.register_player(PlayerInfo::new("Bench 2".to_owned()).with_is_archived(true))?;
    let bench3 = tournament.register_player(PlayerInfo::new("Bench 3".to_owned()).with_is_archived(true))?;

    for (players, winner) in [
        ([alpha, beta, gamma, delta], alpha),
        ([beta, gamma, delta, bench1], beta),
        ([gamma, delta, bench1, bench2], gamma),
        ([delta, bench1, bench2, bench3], delta),
    ] {
        let game = tournament.create_match(players)?.record(winner)?;
        tournament.record_game(game)?;
    }

    let mut model = TournamentModel::default();
    model.update(
        TournamentMessage::File(FileModelMsg::OpenNew(Box::new(tournament))),
        (),
    )?;

    let mut state = PlayState::default();
    state.update(PlayMsg::SetMode(PodMode::AutoNext), &model)?;
    state.update(PlayMsg::NextPool(NextPoolMsg::ToggleOpen), &model)?;

    let check_vertical_order = |state: &PlayState, names: &[&str], label: &str| -> anyhow::Result<()> {
        let mut ui = simulator(state.view(&model));
        let ys: Vec<f32> = names
            .iter()
            .map(|name| {
                ui.find(*name)
                    .map(|el| el.bounds().y)
                    .map_err(|err| anyhow::anyhow!("{label}: '{name}' missing: {err:?}"))
            })
            .collect::<anyhow::Result<Vec<_>>>()?;

        for pair in ys.windows(2) {
            if let [top, bottom] = pair {
                assert!(
                    top < bottom,
                    "{label}: expected vertical order {names:?}, got y positions {ys:?}"
                );
            }
        }
        Ok(())
    };

    // Default: Sort by Name ascending
    {
        let mut ui = simulator(state.view(&model));
        let _ = ui
            .find("1G · 100.0% WR · 1518 Elo")
            .map_err(|err| anyhow::anyhow!("Alpha row summary missing: {err:?}"))?;
    }
    check_vertical_order(&state, &["Alpha", "Beta", "Delta", "Gamma"], "Name ascending")?;

    // Games descending (Delta 4G, Gamma 3G, Beta 2G, Alpha 1G)
    state.update(
        PlayMsg::NextPool(NextPoolMsg::SortFieldChanged(PoolSortField::Games)),
        &model,
    )?;
    check_vertical_order(&state, &["Delta", "Gamma", "Beta", "Alpha"], "Games descending")?;

    // Toggle direction -> Games ascending
    state.update(PlayMsg::NextPool(NextPoolMsg::ToggleSortDirection), &model)?;
    check_vertical_order(&state, &["Alpha", "Beta", "Gamma", "Delta"], "Games ascending")?;

    // Win Rate descending (Alpha 100%, Beta 50%, Gamma 33.3%, Delta 25%)
    state.update(
        PlayMsg::NextPool(NextPoolMsg::SortFieldChanged(PoolSortField::WinRate)),
        &model,
    )?;
    check_vertical_order(
        &state,
        &["Alpha", "Beta", "Gamma", "Delta"],
        "Win Rate descending",
    )?;

    // Bracket descending (Gamma B4 > Beta B2 > Delta B1 > Alpha unassigned)
    state.update(
        PlayMsg::NextPool(NextPoolMsg::SortFieldChanged(PoolSortField::Bracket)),
        &model,
    )?;
    check_vertical_order(&state, &["Gamma", "Beta", "Delta", "Alpha"], "Bracket descending")?;

    // Elo descending (Alpha > Beta > Gamma > Delta)
    state.update(
        PlayMsg::NextPool(NextPoolMsg::SortFieldChanged(PoolSortField::Elo)),
        &model,
    )?;
    check_vertical_order(&state, &["Alpha", "Beta", "Gamma", "Delta"], "Elo descending")?;

    // Last Played descending (Delta #4, Gamma #3, Beta #2, Alpha #1) and check rendered labels
    state.update(
        PlayMsg::NextPool(NextPoolMsg::SortFieldChanged(PoolSortField::LastPlayed)),
        &model,
    )?;
    {
        let mut ui = simulator(state.view(&model));
        let _ = ui
            .find("Never · 0G · — WR · 1500 Elo")
            .map_err(|err| anyhow::anyhow!("Never summary missing for 0-game deck: {err:?}"))?;
        let _ = ui
            .find("Last #1 · 1G · 100.0% WR · 1518 Elo")
            .map_err(|err| anyhow::anyhow!("Last #1 summary missing for Alpha: {err:?}"))?;
    }
    check_vertical_order(
        &state,
        &["Delta", "Gamma", "Beta", "Alpha"],
        "Last Played descending",
    )?;

    // Toggle direction -> Last Played ascending
    state.update(PlayMsg::NextPool(NextPoolMsg::ToggleSortDirection), &model)?;
    check_vertical_order(
        &state,
        &["Alpha", "Beta", "Gamma", "Delta"],
        "Last Played ascending",
    )?;

    Ok(())
}

#[test]
fn pool_sort_field_display_formats_variants() {
    assert_eq!(
        PoolSortField::Name.to_string(),
        "Sort: Name",
        "PoolSortField::Name display mismatch"
    );
    assert_eq!(
        PoolSortField::Elo.to_string(),
        "Sort: Elo",
        "PoolSortField::Elo display mismatch"
    );
    assert_eq!(
        PoolSortField::WinRate.to_string(),
        "Sort: Win Rate",
        "PoolSortField::WinRate display mismatch"
    );
    assert_eq!(
        PoolSortField::Games.to_string(),
        "Sort: Games",
        "PoolSortField::Games display mismatch"
    );
    assert_eq!(
        PoolSortField::Bracket.to_string(),
        "Sort: Bracket",
        "PoolSortField::Bracket display mismatch"
    );
    assert_eq!(
        PoolSortField::LastPlayed.to_string(),
        "Sort: Last Played",
        "PoolSortField::LastPlayed display mismatch"
    );
}

#[test]
fn focus_deck_practice_mode_filters_to_active_focus_decks_and_respects_rule() -> anyhow::Result<()> {
    let _guard = SIMULATOR_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    let mut tournament = Tournament::new();
    let focus_a =
        tournament.register_player(PlayerInfo::new("Focus Alpha".to_owned()).with_is_focus(true))?;
    let focus_b = tournament.register_player(PlayerInfo::new("Focus Beta".to_owned()).with_is_focus(true))?;
    let _archived_focus = tournament.register_player(
        PlayerInfo::new("Archived Focus".to_owned())
            .with_is_focus(true)
            .with_is_archived(true),
    )?;
    let normal_1 = tournament.register_player(PlayerInfo::new("Normal One".to_owned()))?;
    let normal_2 = tournament.register_player(PlayerInfo::new("Normal Two".to_owned()))?;
    let normal_3 = tournament.register_player(PlayerInfo::new("Normal Three".to_owned()))?;

    // Game 1: Focus Alpha plays (1G, last played #1).
    let g1 = tournament
        .create_match([focus_a, normal_1, normal_2, normal_3])?
        .record(focus_a)?;
    tournament.record_game(g1)?;

    let focus_c =
        tournament.register_player(PlayerInfo::new("Focus Gamma".to_owned()).with_is_focus(true))?;
    // Game 2: Focus Beta plays (1G, #2)
    let g2 = tournament
        .create_match([focus_b, normal_1, normal_2, normal_3])?
        .record(focus_b)?;
    tournament.record_game(g2)?;
    // Game 3: Focus Beta plays again (2G, #3)
    let g3 = tournament
        .create_match([focus_b, normal_1, normal_2, normal_3])?
        .record(normal_1)?;
    tournament.record_game(g3)?;
    // Game 4: Focus Gamma plays (1G, #4)
    let g4 = tournament
        .create_match([focus_c, normal_1, normal_2, normal_3])?
        .record(focus_c)?;
    tournament.record_game(g4)?;
    // Game 5: Focus Alpha plays again (2G, #5)
    let g5 = tournament
        .create_match([focus_a, normal_1, normal_2, normal_3])?
        .record(focus_a)?;
    tournament.record_game(g5)?;
    // Now among active focus decks:
    // - Focus Gamma: 1G (fewest games), last played #4
    // - Focus Beta:  2G, last played #3 (longest break)
    // - Focus Alpha: 2G, last played #5

    let mut model = TournamentModel::default();
    model.update(
        TournamentMessage::File(FileModelMsg::OpenNew(Box::new(tournament))),
        (),
    )?;

    let mut state = PlayState::default();
    state.update(PlayMsg::SetMode(PodMode::FocusDecks), &model)?;

    // Under LeastGames, Focus Gamma (1G) should be previewed.
    state.update(PlayMsg::SetNextMode(NextPlayerMode::LeastGames), &model)?;
    {
        let mut ui = simulator(state.view(&model));
        assert!(
            ui.find("3 focus").is_ok(),
            "Focus Deck Practice should display active focus deck count badge"
        );
        assert!(
            ui.find("Focus Gamma").is_ok(),
            "LeastGames in Focus Deck Practice should preview Focus Gamma"
        );
    }

    // Under LongestBreak, Focus Beta (#3) should be previewed.
    state.update(PlayMsg::SetNextMode(NextPlayerMode::LongestBreak), &model)?;
    {
        let mut ui = simulator(state.view(&model));
        assert!(
            ui.find("Focus Beta").is_ok(),
            "LongestBreak in Focus Deck Practice should preview Focus Beta"
        );
        assert!(
            ui.find("Focus Gamma").is_err(),
            "LongestBreak in Focus Deck Practice should no longer preview Focus Gamma"
        );
    }

    // Generating a pod succeeds and highlights Focus Beta in the pod.
    state.update(PlayMsg::GeneratePod, &model)?;
    {
        let mut ui = simulator(state.view(&model));
        assert!(
            ui.find("Focus Beta").is_ok(),
            "Generated focus pod should contain Focus Beta"
        );
    }

    Ok(())
}

#[test]
fn focus_deck_practice_mode_shows_hint_when_no_focus_decks() -> anyhow::Result<()> {
    let _guard = SIMULATOR_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    let mut tournament = Tournament::new();
    for name in ["Deck A", "Deck B", "Deck C", "Deck D"] {
        tournament.register_player(PlayerInfo::new(name.to_owned()))?;
    }

    let mut model = TournamentModel::default();
    model.update(
        TournamentMessage::File(FileModelMsg::OpenNew(Box::new(tournament))),
        (),
    )?;

    let mut state = PlayState::default();
    state.update(PlayMsg::SetMode(PodMode::FocusDecks), &model)?;
    {
        let mut ui = simulator(state.view(&model));
        assert!(
            ui.find("0 focus").is_ok(),
            "Focus Deck Practice should show 0 focus badge when none are marked"
        );
        assert!(
            ui.find("Mark decks as Focus in the Decks tab").is_ok(),
            "Focus Deck Practice should show guidance hint when no focus decks exist"
        );
    }

    state.update(PlayMsg::GeneratePod, &model)?;
    {
        let mut ui = simulator(state.view(&model));
        assert!(
            ui.find("No active focus decks available. Mark one or more decks as Focus first.")
                .is_ok(),
            "Generating a focus pod without focus decks should show an error message"
        );
    }

    Ok(())
}
