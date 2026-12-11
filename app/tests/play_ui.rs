use std::sync::Mutex;

use commander_tournament::{
    Component, Model,
    models::{
        file::FileModelMsg,
        tournament::{TournamentMessage, TournamentModel},
    },
    screens::play::{PlayMsg, PlayState, PodMode},
};
use commander_tournament_core::{
    game::next_mode::NextPlayerMode,
    player::{PlayerId, info::PlayerInfo},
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
