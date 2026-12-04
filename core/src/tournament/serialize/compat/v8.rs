use std::collections::HashMap;

use itertools::Itertools;

use crate::{
    config::{game::GameConfig, matchmaker::MatchmakerConfig},
    game::entry::GameEntry,
    player::{PlayerId, info::PlayerInfo},
    tournament::serialize::SerializedTournament,
};

#[derive(Debug, serde::Deserialize)]
struct SerializedPlayerInfo {
    #[serde(alias = "players")]
    p: Vec<(PlayerId, PlayerInfo)>,
}

impl FromIterator<(PlayerId, PlayerInfo)> for SerializedPlayerInfo {
    #[cold]
    fn from_iter<T: IntoIterator<Item = (PlayerId, PlayerInfo)>>(iter: T) -> Self {
        Self {
            p: iter.into_iter().sorted_by_key(|(id, _)| *id).collect(),
        }
    }
}

impl SerializedPlayerInfo {
    #[cold]
    fn value(self) -> HashMap<PlayerId, PlayerInfo> {
        HashMap::from_iter(self.p)
    }
}

#[derive(Debug, serde::Deserialize)]
pub struct V8Tournament {
    #[serde(alias = "pls")]
    players: SerializedPlayerInfo,
    #[serde(alias = "gms")]
    games: Vec<GameEntry>,
    #[serde(alias = "gc")]
    game_config: GameConfig,
    #[serde(alias = "mc")]
    matchmaker_config: MatchmakerConfig,
}

impl From<V8Tournament> for SerializedTournament {
    #[cold]
    fn from(value: V8Tournament) -> Self {
        Self {
            players: value.players.p,
            games: value.games,
            game_config: value.game_config,
            matchmaker_config: value.matchmaker_config,
        }
    }
}
