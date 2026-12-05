use std::collections::HashMap;

use serde::Deserializer;

use crate::{
    config::{game::GameConfig, matchmaker::MatchmakerConfig},
    game::entry::GameEntry,
    player::{PlayerId, info::PlayerInfo},
    tournament::serialize::SerializedTournament,
    utils::DeserializableMap,
};

#[derive(Debug, serde::Deserialize)]
pub struct V7Tournament {
    #[serde(deserialize_with = "player_info_deserialize", alias = "pls")]
    players: HashMap<PlayerId, PlayerInfo>,
    #[serde(alias = "gms")]
    games: Vec<GameEntry>,
    #[serde(default, alias = "gc", flatten)]
    game_config: Option<GameConfig>,
    #[serde(default, alias = "mc", flatten)]
    matchmaker_config: Option<MatchmakerConfig>,
    #[serde(flatten, default)]
    config: Option<TournamentConfig>,
}

#[derive(Debug, serde::Deserialize)]
struct TournamentConfig {
    game: GameConfig,
    matchmaker: MatchmakerConfig,
}

impl From<V7Tournament> for SerializedTournament {
    fn from(value: V7Tournament) -> Self {
        let config = value.config.unwrap_or_else(|| TournamentConfig {
            game: value.game_config.unwrap_or_default(),
            matchmaker: value.matchmaker_config.unwrap_or_default(),
        });

        Self {
            players: FromIterator::from_iter(value.players),
            games: value.games,
            game_config: config.game,
            matchmaker_config: config.matchmaker,
        }
    }
}

#[cold]
fn player_info_deserialize<'de, D>(deserializer: D) -> Result<HashMap<PlayerId, PlayerInfo>, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(DeserializableMap::<PlayerInfo>::deserialize_to_map(deserializer)?
        .into_iter()
        .map(|(id, info)| (PlayerId(id), info))
        .collect())
}
