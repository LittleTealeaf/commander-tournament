use std::collections::HashMap;

use serde::Deserializer;

use crate::{
    config::{game::GameConfig, matchmaker::MatchmakerConfig},
    game::entry::GameEntry,
    player::{PlayerId, info::PlayerInfo},
    tournament::serialize::SerializedTournament,
    utils::DeserializableMap,
};

use backwards_compat::backwards_compat;

#[derive(Debug)]
#[backwards_compat(
    serialize=false,
    versions(
        #[cold]
        "3" | "4" | "5": PreV6Tournament => Self
        #[cold]
        "6": V6Tournament,
        #[cold]
        "7" | _: Self
    )
)]
pub struct V7Tournament {
    #[serde(deserialize_with = "player_info_deserialize", alias = "pls")]
    pub players: HashMap<PlayerId, PlayerInfo>,
    #[serde(alias = "gms")]
    pub games: Vec<GameEntry>,
    #[serde(alias = "gc")]
    pub game_config: GameConfig,
    #[serde(alias = "mc")]
    pub matchmaker_config: MatchmakerConfig,
}

impl From<V7Tournament> for SerializedTournament {
    fn from(value: V7Tournament) -> Self {
        Self {
            players: FromIterator::from_iter(value.players),
            games: value.games,
            game_config: value.game_config,
            matchmaker_config: value.matchmaker_config,
        }
    }
}

// V6 Config

#[derive(Debug, serde::Deserialize)]
struct V6Tournament {
    #[serde(alias = "cfg")]
    config: TournamentConfig,
    #[serde(deserialize_with = "player_info_deserialize", alias = "pls")]
    players: HashMap<PlayerId, PlayerInfo>,
    #[serde(alias = "gms")]
    games: Vec<GameEntry>,
}

#[derive(Debug, serde::Deserialize)]
struct TournamentConfig {
    game: GameConfig,
    matchmaker: MatchmakerConfig,
}

impl From<V6Tournament> for V7Tournament {
    fn from(value: V6Tournament) -> Self {
        Self {
            games: value.games,
            players: value.players,
            game_config: value.config.game,
            matchmaker_config: value.config.matchmaker,
        }
    }
}

// Prior-V6 Configs

#[derive(Debug, serde::Deserialize)]
struct PreV6Tournament {
    #[serde(deserialize_with = "player_info_deserialize", alias = "pls")]
    pub players: HashMap<PlayerId, PlayerInfo>,
    #[serde(alias = "gms")]
    pub games: Vec<GameEntry>,
}

impl From<PreV6Tournament> for V7Tournament {
    fn from(value: PreV6Tournament) -> Self {
        Self {
            players: value.players,
            games: value.games,
            game_config: GameConfig::default(),
            matchmaker_config: MatchmakerConfig::default(),
        }
    }
}

fn player_info_deserialize<'de, D>(deserializer: D) -> Result<HashMap<PlayerId, PlayerInfo>, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(DeserializableMap::<PlayerInfo>::deserialize_to_map(deserializer)?
        .into_iter()
        .map(|(id, info)| (PlayerId(id), info))
        .collect())
}
