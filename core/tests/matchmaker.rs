use commander_tournament_core::{
    config::matchmaker::MatchmakerConfig,
    error::TournamentError,
    game::{POD_SIZE, next_mode::NextPlayerMode},
    player::{PlayerId, info::PlayerInfo},
    tournament::Tournament,
};

fn register_players<const N: usize>(tourn: &mut Tournament, names: [&str; N]) -> [PlayerId; N] {
    names.map(|name| {
        tourn
            .register_player(PlayerInfo::new(name.to_owned()))
            .expect("register player")
    })
}

#[test]
fn create_match_respects_filter_pool_and_excludes_archived() -> anyhow::Result<()> {
    let mut tourn = Tournament::new();
    let [target, _, _, _, _] = register_players(&mut tourn, ["A", "B", "C", "D", "E"]);
    let archived = tourn.register_player(PlayerInfo::new("Archived".to_owned()).with_is_archived(true))?;
    let precon = tourn.register_player(PlayerInfo::new("Precon".to_owned()).with_is_precon(true))?;

    let matchup = tourn
        .matchmaker()
        .filter_pool(|p| !p.info().is_precon())
        .create_match(target)?;

    let pod = matchup.ids();
    assert_eq!(pod.len(), POD_SIZE, "pod must have POD_SIZE players");
    assert!(pod.contains(&target), "pod must contain target player");
    assert!(!pod.contains(&archived), "archived players must be excluded");
    assert!(!pod.contains(&precon), "filtered-out precons must be excluded");

    Ok(())
}

#[test]
fn create_match_returns_not_enough_players_when_pool_too_small() {
    let mut tourn = Tournament::new();
    let [target, _, _] = register_players(&mut tourn, ["A", "B", "C"]);

    let err = tourn
        .matchmaker()
        .create_match(target)
        .expect_err("fewer than 4 players should fail");
    assert!(
        matches!(err, TournamentError::NotEnoughPlayers),
        "expected NotEnoughPlayers, got {err:?}"
    );
}

#[test]
fn create_match_with_config_disables_seat_reordering() -> anyhow::Result<()> {
    let mut tourn = Tournament::new();
    let [p1, p2, p3, p4] = register_players(&mut tourn, ["A", "B", "C", "D"]);

    // Record a game with p2 in seat 0 and p1 in seat 1 so seat reordering moves p1 out of seat 0.
    let g1 = tourn.create_match([p2, p1, p3, p4])?.record(p1)?;
    tourn.record_game(g1)?;

    let reordered = tourn
        .matchmaker()
        .with_config(MatchmakerConfig {
            reorder_players: true,
            ..MatchmakerConfig::default()
        })
        .create_match(p1)?;
    assert_ne!(
        reordered.ids()[0],
        p1,
        "with reorder_players enabled, seat 0 should rotate away from p1"
    );

    let preserved = tourn
        .matchmaker()
        .with_config(MatchmakerConfig {
            reorder_players: false,
            ..MatchmakerConfig::default()
        })
        .create_match(p1)?;
    assert_eq!(
        preserved.ids()[0],
        p1,
        "with reorder_players disabled, target player should remain in seat 0"
    );

    Ok(())
}

#[test]
fn next_player_excludes_archived_and_precons_and_respects_modes() -> anyhow::Result<()> {
    let mut tourn = Tournament::new();
    let [p1, p2, p3, p4, p5, p6] = register_players(&mut tourn, ["A", "B", "C", "D", "E", "F"]);
    let _archived = tourn.register_player(PlayerInfo::new("Archived".to_owned()).with_is_archived(true))?;
    let _precon = tourn.register_player(PlayerInfo::new("Precon".to_owned()).with_is_precon(true))?;

    // Game 1: p1, p2, p3, p4. Games 2 & 3: p5, p2, p3, p4. Game 4: p6, p2, p3, p4. Game 5: p1, p2, p3, p4.
    // Games played: p6=1, p1=2, p5=2, p2=5, p3=5, p4=5.
    // Last played: p5 (Game 3) < p6 (Game 4) < p1,p2,p3,p4 (Game 5).
    for (pod, winner) in [
        ([p1, p2, p3, p4], p1),
        ([p5, p2, p3, p4], p5),
        ([p5, p2, p3, p4], p2),
        ([p6, p2, p3, p4], p6),
        ([p1, p2, p3, p4], p1),
    ] {
        let rec = tourn.create_match(pod)?.record(winner)?;
        tourn.record_game(rec)?;
    }

    assert_eq!(
        tourn.matchmaker().next_player(NextPlayerMode::LeastGames),
        Some(p6),
        "LeastGames should pick p6 (1 game) and ignore archived/precon"
    );
    assert_eq!(
        tourn.matchmaker().next_player(NextPlayerMode::Default),
        Some(p6),
        "Default should pick calibrating player p6 with fewest games"
    );
    assert_eq!(
        tourn.matchmaker().next_player(NextPlayerMode::LongestBreak),
        Some(p5),
        "LongestBreak should pick p5 (last played Game 3)"
    );

    Ok(())
}

#[test]
fn next_player_and_next_from_pool_respect_filter_pool() -> anyhow::Result<()> {
    let mut tourn = Tournament::new();
    let league_a = tourn.register_player(PlayerInfo::new("League A".to_owned()).with_tags(["league"]))?;
    let league_b = tourn.register_player(PlayerInfo::new("League B".to_owned()).with_tags(["league"]))?;
    let casual = tourn.register_player(PlayerInfo::new("Casual".to_owned()).with_tags(["casual"]))?;
    let precon = tourn.register_player(PlayerInfo::new("Precon".to_owned()).with_is_precon(true))?;

    let g1 = tourn
        .create_match([league_a, league_b, casual, precon])?
        .record(league_a)?;
    tourn.record_game(g1)?;

    // Filtered next_player picks among league decks only.
    let picked = tourn
        .matchmaker()
        .filter_pool(|p| p.info().has_tag("league"))
        .next_player(NextPlayerMode::LeastGames);
    assert_eq!(
        picked,
        Some(league_a),
        "filtered next_player should pick lowest-ID league deck"
    );

    // Unfiltered next_from_pool allows explicit precons.
    let from_precon_pool = tourn
        .matchmaker()
        .next_from_pool(NextPlayerMode::Default, &[precon]);
    assert_eq!(
        from_precon_pool,
        Some(precon),
        "next_from_pool without filter should allow explicit precons"
    );

    // Filtered next_from_pool applies filter_pool to the explicit pool.
    let filtered_pool = tourn
        .matchmaker()
        .filter_pool(|p| !p.info().is_precon())
        .next_from_pool(NextPlayerMode::Default, &[precon, casual]);
    assert_eq!(
        filtered_pool,
        Some(casual),
        "filtered next_from_pool should exclude precons when filtered"
    );

    Ok(())
}
