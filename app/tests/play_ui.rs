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
fn target_badge_follows_target_deck_after_seat_reordering() -> anyhow::Result<()> {
    let _guard = SIMULATOR_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (model, [id_a, ..]) = setup_tournament_with_history()?;
    let mut state = PlayState::default();

    state.update(PlayMsg::PracticeDeck(id_a), &model)?;

    let mut ui = simulator(state.view(&model));
    let seat1_bounds = ui
        .find("Seat 1")
        .map_err(|err| anyhow::anyhow!("Seat 1 label missing: {err:?}"))?
        .bounds();
    let seat2_bounds = ui
        .find("Seat 2")
        .map_err(|err| anyhow::anyhow!("Seat 2 label missing: {err:?}"))?
        .bounds();
    let seat3_bounds = ui
        .find("Seat 3")
        .map_err(|err| anyhow::anyhow!("Seat 3 label missing: {err:?}"))?
        .bounds();
    let target_bounds = ui
        .find("Target")
        .map_err(|err| anyhow::anyhow!("Target badge missing: {err:?}"))?
        .bounds();

    // Aerith already played Seat 1, so seat reordering places Aerith in Seat 2.
    // The "Target" badge should be horizontally inside Seat 2's card, not Seat 1's.
    assert!(
        target_bounds.x >= seat2_bounds.x && target_bounds.x < seat3_bounds.x,
        "Target badge (x={}) should be in Seat 2 (x={}..{}), not Seat 1 (x={})",
        target_bounds.x,
        seat2_bounds.x,
        seat3_bounds.x,
        seat1_bounds.x,
    );

    Ok(())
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
    let beta =
        tournament.register_player(PlayerInfo::new("Beta".to_owned()).with_bracket(Some(Bracket::Core)))?;
    let gamma = tournament
        .register_player(PlayerInfo::new("Gamma".to_owned()).with_bracket(Some(Bracket::Optimized)))?;
    let delta = tournament
        .register_player(PlayerInfo::new("Delta".to_owned()).with_bracket(Some(Bracket::Exhibition)))?;
    // Epsilon has 0 games so the Auto-Next "Next target:" preview always points to Epsilon,
    // leaving Alpha, Beta, Gamma, and Delta unique inside the pool list.
    let _epsilon = tournament
        .register_player(PlayerInfo::new("Epsilon".to_owned()).with_bracket(Some(Bracket::Cedh)))?;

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
