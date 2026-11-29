use std::collections::HashMap;

use crate::{
    game::entry::GameEntry,
    player::{PlayerId, info::PlayerInfo},
    tournament::serialize::compat::v7::{V7Tournament, player_info_deserialize},
};

#[derive(Debug, serde::Deserialize)]
pub struct V5Tournament {
    #[serde(alias = "cfg")]
    pub config: V5TournamentConfig,
    #[serde(deserialize_with = "player_info_deserialize", alias = "pls")]
    pub players: HashMap<PlayerId, PlayerInfo>,
    #[serde(alias = "gms")]
    pub games: Vec<GameEntry>,
}

impl From<V5Tournament> for V7Tournament {
    fn from(value: V5Tournament) -> Self {
        Self {
            players: value.players,
            games: value.games,
            ..Default::default()
        }
    }
}

#[derive(Debug, serde::Deserialize)]
pub struct V5TournamentConfig {
    #[serde(default)]
    pub game: V5GameConfig,
    #[serde(default)]
    pub matchmaker: V5MatchmakerConfig,
}

#[derive(Debug, serde::Deserialize, Default)]
pub struct V5GameConfig {
    starting_elo: f64,
    game_points: f64,
    game_elo_pow_scale: f64,
    game_wr_pow_scale: f64,
    game_elo_weight: f64,
    game_wr_weight: f64,
}

#[derive(Debug, serde::Deserialize, Default)]
pub struct V5MatchmakerConfig {
    elo_range: f64,
    min_pool_size: usize,
}
