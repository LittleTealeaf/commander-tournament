use approx::assert_relative_eq;
use commander_tournament_core::tournament::Tournament;

#[test]
fn new_has_no_players() {
    let new_tourn = Tournament::new();
    assert_eq!(0, new_tourn.players().len());
}

#[test]
fn unregister_removes_players_games() {
    let sample = Tournament::sample_game();
    for id in sample.players().keys() {
        let mut tourn = sample.clone();
        tourn.unregister_player(*id).unwrap();
        for game in tourn.games() {
            assert!(!game.has_player(*id));
            assert_ne!(game.winner(), *id);
        }
    }
}

#[test]
fn unregister_invalid_id_returns_err() {
    let mut tourn = Tournament::new();
    let id = tourn.register_debug_player().unwrap();
    tourn.unregister_player(id).unwrap();
    tourn.unregister_player(id).unwrap_err();
}

#[test]
fn into_fresh_same_players() -> anyhow::Result<()> {
    let game = Tournament::generate_tournament(35, 20)?;
    let new_game = game.into_fresh()?;
    let new_game_players = new_game.players().values().collect::<Vec<_>>();
    for player in game.players().values() {
        assert!(new_game_players.contains(&player));
    }
    assert_eq!(game.players().len(), new_game_players.len());

    Ok(())
}

#[test]
fn into_fresh_same_stats() {
    let game = Tournament::generate_tournament(50, 100).unwrap();
    let new_game = game.into_fresh().unwrap();
    for (id, info) in game.players() {
        let stats = game.get_player_stats(*id);
        let new_id = new_game.get_player_id(info.name()).unwrap();
        let new_stats = new_game.get_player_stats(new_id);
        assert_eq!(stats.is_some(), new_stats.is_some());
        let (Some(stats), Some(new_stats)) = (stats, new_stats) else {
            continue;
        };

        assert_relative_eq!(stats.elo(), new_stats.elo());
    }
}

#[test]
fn into_fresh_resets_ids() {
    // or your specific Result type
    // use commander_tournament_core::player::PlayerId; // Not strictly needed if we convert to u32
    use itertools::Itertools;

    let mut tourn = Tournament::generate_tournament(100, 0).unwrap();

    let ids_to_delete = tourn
        .players()
        .keys()
        .sorted()
        .take(40)
        .copied()
        .collect::<Vec<_>>();
    for id in ids_to_delete {
        tourn.unregister_player(id).unwrap();
    }

    assert_eq!(60, tourn.players().len());

    let new_game = tourn.into_fresh().unwrap();

    assert_eq!(60, new_game.players().len());

    assert_ne!(new_game.players().keys().max(), tourn.players().keys().max());
    assert_ne!(new_game.players().keys().min(), tourn.players().keys().min());
}

#[test]
fn merge_tournaments() {
    let players = ["a", "b", "c", "d"];
    let mut tournament_a = Tournament::new();
    for p in &players {
        tournament_a.register_player(p.to_string()).unwrap();
    }
    for _ in 0..4 {
        tournament_a
            .record_entry(tournament_a.random_game().unwrap())
            .unwrap();
    }
    let mut tournament_b = Tournament::new();
    for p in &players {
        tournament_b.register_player(p.to_string()).unwrap();
    }
    for _ in 0..4 {
        tournament_b
            .record_entry(tournament_b.random_game().unwrap())
            .unwrap();
    }

    tournament_a.merge(&tournament_b).unwrap();

    assert_eq!(4, tournament_a.players().len());
    assert_eq!(8, tournament_a.games().len());
}

#[test]
fn union_tournaments() {
    let players = ["a", "b", "c", "d"];
    let mut tournament_a = Tournament::new();
    for p in &players {
        tournament_a.register_player(p.to_string()).unwrap();
    }
    for _ in 0..4 {
        tournament_a
            .record_entry(tournament_a.random_game().unwrap())
            .unwrap();
    }
    let mut tournament_b = Tournament::new();
    for p in &players {
        tournament_b.register_player(p.to_string()).unwrap();
    }
    for _ in 0..4 {
        tournament_b
            .record_entry(tournament_b.random_game().unwrap())
            .unwrap();
    }

    let tourn = tournament_a.union(&tournament_b).unwrap();

    assert_eq!(4, tourn.players().len());
    assert_eq!(8, tourn.games().len());
}

mod tags {
    use std::collections::BTreeSet;

    use commander_tournament_core::{player::info::PlayerInfo, tournament::Tournament};

    fn tournament_with_tagged_players() -> anyhow::Result<Tournament> {
        let mut tourn = Tournament::new();
        tourn.register_player(PlayerInfo::new("Urza".to_owned()).with_tags(["Artifacts", "Combo"]))?;
        tourn.register_player(PlayerInfo::new("Kinnan".to_owned()).with_tags(["Combo", "Ramp"]))?;
        tourn.register_player(
            PlayerInfo::new("Grand Arbiter".to_owned())
                .with_is_archived(true)
                .with_tags(["Stax"]),
        )?;
        tourn.register_player(PlayerInfo::new("Untagged".to_owned()))?;
        Ok(tourn)
    }

    #[test]
    fn all_tags_empty_on_new_tournament() {
        let tourn = Tournament::new();
        assert!(tourn.all_tags().is_empty(), "new tournament should have no tags");
    }

    #[test]
    fn all_tags_collects_across_active_and_archived_players() -> anyhow::Result<()> {
        let tourn = tournament_with_tagged_players()?;
        let expected = BTreeSet::from([
            "Artifacts".to_owned(),
            "Combo".to_owned(),
            "Ramp".to_owned(),
            "Stax".to_owned(),
        ]);
        assert_eq!(
            tourn.all_tags(),
            expected,
            "all_tags should collect unique sorted tags across all players including archived"
        );
        Ok(())
    }

    #[test]
    fn all_tags_reflects_updates_and_removals() -> anyhow::Result<()> {
        let mut tourn = tournament_with_tagged_players()?;
        let urza_id = tourn
            .get_player_id(&"Urza".to_owned())
            .ok_or_else(|| anyhow::anyhow!("Urza should be registered"))?;
        let arbiter_id = tourn
            .get_player_id(&"Grand Arbiter".to_owned())
            .ok_or_else(|| anyhow::anyhow!("Grand Arbiter should be registered"))?;

        tourn.update_player_info(&urza_id, |mut info| {
            info.remove_tag("Artifacts");
            info.add_tag("Control");
            info
        })?;
        assert_eq!(
            tourn.all_tags(),
            BTreeSet::from([
                "Combo".to_owned(),
                "Control".to_owned(),
                "Ramp".to_owned(),
                "Stax".to_owned(),
            ]),
            "all_tags should reflect tag additions and removals after player update"
        );

        tourn.unregister_player(arbiter_id)?;
        assert_eq!(
            tourn.all_tags(),
            BTreeSet::from(["Combo".to_owned(), "Control".to_owned(), "Ramp".to_owned(),]),
            "all_tags should no longer include tags unique to an unregistered player"
        );
        Ok(())
    }
}
