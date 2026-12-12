mod analytics;
mod config;
mod matches;
mod matchmaker;
mod players;
mod serialize;
mod stats;

use std::collections::BTreeMap;

use self::serialize::SerializedTournament;
use crate::{
    config::{game::GameConfig, matchmaker::MatchmakerConfig},
    error::TournamentError,
    game::{POD_SIZE, entry::GameEntry, record::GameRecord},
    player::{PlayerId, info::PlayerInfo, stats::PlayerStats},
    tournament::matches::MatchCalcParams,
    utils::FastMap,
};
use backwards_compat::backwards_compat;

#[derive(
    Debug, Clone, PartialEq, getset::Getters, getset::MutGetters, getset::Setters, getset::WithSetters,
)]
#[backwards_compat(via(SerializedTournament), try_from)]
pub struct Tournament {
    stats: FastMap<PlayerId, PlayerStats>,
    default_stats: PlayerStats,
    players: BTreeMap<PlayerId, PlayerInfo>,
    player_names: FastMap<String, PlayerId>,
    games: Vec<GameRecord>,
    #[getset(get = "pub")]
    game_config: GameConfig,
    match_calc_params: MatchCalcParams<POD_SIZE>,
    #[getset(get = "pub", set = "pub", set_with = "pub", get_mut = "pub")]
    matchmaker_config: MatchmakerConfig,
}

impl Default for Tournament {
    fn default() -> Self {
        Self::new()
    }
}

impl Tournament {
    #[must_use]
    pub fn new() -> Self {
        let game_config = GameConfig::default();
        let match_calc_params = MatchCalcParams::new(&game_config);
        Self {
            stats: FastMap::default(),
            default_stats: PlayerStats::new(game_config.initial_elo),
            players: BTreeMap::new(),
            player_names: FastMap::default(),
            games: Vec::new(),
            game_config,
            match_calc_params,
            matchmaker_config: MatchmakerConfig::default(),
        }
    }

    pub fn reload(&mut self) -> Result<(), TournamentError> {
        self.update_player_names();
        self.recalculate_stats()?;
        Ok(())
    }

    pub fn union(mut self, other: &Self) -> Result<Self, TournamentError> {
        self.merge(other)?;
        Ok(self)
    }

    pub fn merge(&mut self, other: &Self) -> Result<(), TournamentError> {
        let id_map = self.merge_players_from_tournament(other)?;
        self.games.reserve(other.games.len());

        for game in &other.games {
            self.record_entry(GameEntry::from(game).map_ids(&id_map)?)?;
        }

        Ok(())
    }

    pub fn into_fresh(&self) -> Result<Self, TournamentError> {
        let mut tourn = Self {
            game_config: self.game_config.clone(),
            match_calc_params: self.match_calc_params,
            matchmaker_config: self.matchmaker_config.clone(),
            default_stats: self.default_stats.clone(),
            ..Self::new()
        };
        tourn.merge(self)?;
        Ok(tourn)
    }
}
