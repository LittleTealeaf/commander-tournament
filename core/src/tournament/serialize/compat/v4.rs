use std::collections::HashMap;

use serde::Deserialize;

use crate::game::entry::GameEntry;
use crate::player::PlayerId;
use crate::player::info::PlayerInfo;
use crate::tournament::serialize::compat::{
    v5::{V5GameConfig, V5MatchmakerConfig, V5Tournament, V5TournamentConfig},
    v7::player_info_deserialize,
};

#[derive(Debug, Deserialize)]
pub struct V4Tournament {
    #[serde(alias = "cfg")]
    config: V4TournamentConfig,
    #[serde(deserialize_with = "player_info_deserialize", alias = "pls")]
    players: HashMap<PlayerId, PlayerInfo>,
    #[serde(alias = "gms")]
    games: Vec<GameEntry>,
}

#[derive(Debug, Deserialize)]
struct V4TournamentConfig {
    #[serde(default)]
    game: V5GameConfig,
    #[serde(default)]
    matchmaker: V4MatchmakerConfig,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct V4MatchmakerConfig {
    player_least_played: usize,
    player_lost_with: usize,
    player_nemesis: usize,
    elo_neighbor: usize,
    wr_neighbor: usize,
    expected_neighbor: usize,
    #[serde(alias = "exclude_precons")]
    include_precons: bool,
    outlier_include_extremes: bool,
}

impl From<V4Tournament> for V5Tournament {
    fn from(value: V4Tournament) -> Self {
        Self {
            config: V5TournamentConfig {
                game: value.config.game,
                matchmaker: V5MatchmakerConfig::default(),
            },
            players: value.players,
            games: value.games,
        }
    }
}
