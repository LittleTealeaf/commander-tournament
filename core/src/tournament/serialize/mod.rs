mod v7;
mod v8;

use std::collections::BTreeMap;

use backwards_compat::backwards_compat;
use itertools::Itertools;

use crate::{
    config::{game::GameConfig, matchmaker::MatchmakerConfig},
    error::TournamentError,
    game::{POD_SIZE, entry::GameEntry},
    player::{PlayerId, info::PlayerInfo, stats::PlayerStats},
    tournament::{
        Tournament,
        matches::MatchParams,
        serialize::{v7::V7Tournament, v8::V8Tournament},
    },
    utils::{DeterministicHasher, FastMap},
};

#[derive(Debug)]
#[backwards_compat(
    cold,
    versions(
        _ | 7: V7Tournament => Self,
        8: V8Tournament,
        9: Self
    )
)]
pub struct SerializedTournament {
    #[serde(rename = "pls", alias = "players")]
    #[backwards_compat(versions(1: Self))]
    players: Vec<(PlayerId, PlayerInfo)>,
    #[serde(rename = "gms", alias = "games")]
    #[backwards_compat(
        versions(
            1: Self => Self,
            #[serialize(with=serialize_game_entries)]
            #[migrate(try_with=parse_serialized_game_entries)]
            2: Vec<PlayerId>,
        )
    )]
    games: Vec<GameEntry>,
    #[serde(rename = "gc")]
    game_config: GameConfig,
    #[serde(rename = "mc")]
    matchmaker_config: MatchmakerConfig,
}

impl From<&Tournament> for SerializedTournament {
    fn from(value: &Tournament) -> Self {
        Self {
            game_config: value.game_config.clone(),
            matchmaker_config: value.matchmaker_config.clone(),
            players: value.players.iter().map(|(a, b)| (*a, b.clone())).collect(),
            games: value.games.iter().map(GameEntry::from).collect(),
        }
    }
}

impl TryFrom<SerializedTournament> for Tournament {
    type Error = TournamentError;
    fn try_from(value: SerializedTournament) -> Result<Self, Self::Error> {
        let default_stats = PlayerStats::new(value.game_config.initial_elo);
        let match_params = MatchParams::new(&value.game_config);
        let players = BTreeMap::from_iter(value.players);
        let mut tournament = Self {
            stats: FastMap::with_capacity_and_hasher(players.len(), DeterministicHasher),
            default_stats,
            players,
            player_names: FastMap::default(),
            games: Vec::with_capacity(value.games.len()),
            game_config: value.game_config,
            match_params,
            matchmaker_config: value.matchmaker_config,
        };
        tournament.update_player_names();
        for game in value.games {
            tournament.record_entry(game)?;
        }

        Ok(tournament)
    }
}

fn serialize_game_entries(entries: &[GameEntry]) -> Vec<PlayerId> {
    entries
        .iter()
        .flat_map(|entry| {
            entry
                .players()
                .iter()
                .copied()
                .chain(core::iter::once(entry.winner()))
        })
        .collect()
}

fn parse_serialized_game_entries(entries: Vec<PlayerId>) -> Result<Vec<GameEntry>, TournamentError> {
    if !entries.len().is_multiple_of(POD_SIZE + 1) {
        return Err(TournamentError::InvalidFormat);
    }
    let mut iter = entries.into_iter();
    let mut games = Vec::new();
    while let Some(ids) = iter.next_array::<5>() {
        let [players @ .., winner] = ids;
        games.push(GameEntry::new(players, winner)?);
    }
    Ok(games)
}

#[cfg(test)]
mod tests {
    use crate::tournament::Tournament;

    use rstest::rstest;

    #[rstest]
    fn deserialize(
        #[base_dir = "tests/fixtures/saves"]
        #[files("*.ron")]
        #[mode=str]
        data: &str,
    ) {
        let _: Tournament = ron::from_str(data).unwrap();
    }

    #[test]
    fn ron_serialize_loop() {
        let mut tournament = Tournament::generate_tournament(15, 100).unwrap();
        for _ in 0..10 {
            let ser = ron::ser::to_string(&tournament).unwrap();
            let deser: Tournament = ron::from_str(&ser).unwrap();
            assert_eq!(tournament.games().len(), deser.games().len());
            assert_eq!(tournament.players().len(), deser.players().len());

            tournament = deser;
            tournament.register_debug_player().unwrap();
            tournament
                .record_entry(tournament.random_game().unwrap())
                .unwrap();
        }
    }

    #[test]
    fn json_serialize_loop() {
        let mut tournament = Tournament::generate_tournament(15, 100).unwrap();
        for _ in 0..10 {
            let ser = serde_json::to_string(&tournament).unwrap();
            let deser: Tournament = serde_json::from_str(&ser).unwrap();
            assert_eq!(tournament.games().len(), deser.games().len());
            assert_eq!(tournament.players().len(), deser.players().len());

            tournament = deser;
            tournament.register_debug_player().unwrap();
            tournament
                .record_entry(tournament.random_game().unwrap())
                .unwrap();
        }
    }

    #[test]
    fn toml_serialize_loop() {
        let mut tournament = Tournament::generate_tournament(15, 100).unwrap();
        for _ in 0..10 {
            let ser = toml::to_string(&tournament).unwrap();
            let deser: Tournament = toml::from_str(&ser).unwrap();
            assert_eq!(tournament.games().len(), deser.games().len());
            assert_eq!(tournament.players().len(), deser.players().len());

            tournament = deser;
            tournament.register_debug_player().unwrap();
            tournament
                .record_entry(tournament.random_game().unwrap())
                .unwrap();
        }
    }

    #[test]
    fn deserialize_populates_player_table() {
        let mut tourn = Tournament::sample_game();
        let id = tourn.register_player(String::from("Test String")).unwrap();

        let serialized = ron::to_string(&tourn).unwrap();
        let de_tourn: Tournament = ron::from_str(&serialized).unwrap();

        assert_eq!(id, de_tourn.get_player_id(&String::from("Test String")).unwrap());
    }

    #[test]
    fn deserialize_configures_default_stats() {
        let mut tourn = Tournament::sample_game();
        let mut config = tourn.game_config().clone();
        config.initial_elo += 1500.0;
        tourn.set_game_config(config).unwrap();
        let starting_elo = tourn.default_stats().elo();

        let serialized = ron::to_string(&tourn).unwrap();
        let de_tourn: Tournament = ron::from_str(&serialized).unwrap();
        assert!((starting_elo - de_tourn.default_stats().elo()) <= 1e-9);
    }
}
