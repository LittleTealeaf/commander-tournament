use core::{array, f64::consts::LN_10};

use crate::{
    config::game::GameConfig,
    error::TournamentError,
    game::{POD_SIZE, entry::GameEntry, match_player::MatchPlayer, matchup::Matchup, record::GameRecord},
    player::{PlayerId, RegisteredPlayer, stats::PlayerStats},
    tournament::Tournament,
};

#[derive(Debug, Clone, Copy)]
pub struct MatchCalcParams<const T: usize> {
    base_k: f64,
    initial_k: f64,
    calibration_games: u32,
    k_calibration_slope: f64,
    k_momentum_delta: f64,
    p_even: f64,
    m_ref_win: f64,
    m_ref_loss: f64,
    inv_m_ref_win: f64,
    inv_m_ref_loss: f64,
    inv_scale_ln10: f64,
}

impl<const T: usize> MatchCalcParams<T> {
    #[must_use]
    #[allow(clippy::cast_precision_loss, reason = "Generic Type to f64")]
    pub fn new(config: &GameConfig) -> Self {
        let alpha = config.momentum_alpha.clamp(0.0, 1.0);
        let p_even = 1.0 / T as f64;
        let decay = 1.0 - alpha;

        let m_ref_win = (1.0 - p_even) * (1.0 - decay.powi(config.momentum_wins));
        let m_ref_loss = p_even * (1.0 - decay.powi(config.momentum_losses));
        let inv_m_ref_win = if m_ref_win > 0.0 { 1.0 / m_ref_win } else { 0.0 };
        let inv_m_ref_loss = if m_ref_loss > 0.0 { 1.0 / m_ref_loss } else { 0.0 };

        let k_calibration_slope = if config.calibration_games > 0 {
            -(config.initial_k - config.base_k) / f64::from(config.calibration_games)
        } else {
            0.0
        };

        Self {
            base_k: config.base_k,
            initial_k: config.initial_k,
            calibration_games: config.calibration_games,
            k_calibration_slope,
            k_momentum_delta: config.momentum_k - config.base_k,
            p_even,
            m_ref_win,
            m_ref_loss,
            inv_m_ref_win,
            inv_m_ref_loss,
            inv_scale_ln10: LN_10 / config.logistic_scale,
        }
    }
}

#[allow(clippy::indexing_slicing, reason = "Static T-constant range")]
fn create_match_players_from_stats<const T: usize>(
    players: [PlayerId; T],
    stats: [&PlayerStats; T],
    params: &MatchCalcParams<T>,
) -> [MatchPlayer; T] {
    let max_elo = stats
        .iter()
        .map(|stats| stats.elo())
        .fold(f64::NEG_INFINITY, f64::max);

    let gamma: [f64; T] = array::from_fn(|i| {
        let diff = stats[i].elo() - max_elo;
        if diff >= 0.0 {
            1.0
        } else {
            (diff * params.inv_scale_ln10).exp()
        }
    });

    let total_gamma: f64 = gamma.iter().sum();
    let (inv_total_gamma, use_even) = if total_gamma > 0.0 {
        (1.0 / total_gamma, false)
    } else {
        (0.0, true)
    };

    array::from_fn(|i| {
        let games = stats[i].games();
        let calibration_k = if params.calibration_games == 0 || games >= params.calibration_games {
            params.base_k
        } else {
            f64::from(games).mul_add(params.k_calibration_slope, params.initial_k)
        };

        let m = stats[i].momentum();
        let (m_ref, inv_m_ref) = if m >= 0.0 {
            (params.m_ref_win, params.inv_m_ref_win)
        } else {
            (params.m_ref_loss, params.inv_m_ref_loss)
        };
        let x = if m_ref > 0.0 {
            (m.abs() * inv_m_ref).clamp(0.0, 1.0)
        } else if m_ref >= 0.0 {
            (m.abs() / m_ref).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let t = x * x;
        let momentum_k = t.mul_add(params.k_momentum_delta, params.base_k);

        let k = calibration_k.max(momentum_k);
        let expected = if use_even {
            params.p_even
        } else {
            gamma[i] * inv_total_gamma
        };
        let elo_loss = k * expected;
        let elo_win = k - elo_loss;
        MatchPlayer::new(players[i], stats[i].clone(), expected, elo_win, elo_loss)
    })
}

impl Tournament {
    pub fn update_record(&self, record: GameRecord) -> Result<GameRecord, TournamentError> {
        let (matchup, winner) = record.decompose();
        self.create_match(matchup.ids())?.record(winner)
    }

    pub fn update_match(&self, matchup: &Matchup) -> Result<Matchup, TournamentError> {
        self.create_match(matchup.ids())
    }

    #[must_use]
    #[allow(clippy::indexing_slicing, reason = "Static T-constant range")]
    pub(crate) fn create_match_players<const T: usize>(&self, players: [PlayerId; T]) -> [MatchPlayer; T] {
        let params = MatchCalcParams::new(self.game_config());
        self.create_match_players_with_params(players, &params)
    }

    #[must_use]
    #[allow(clippy::indexing_slicing, reason = "Static T-constant range")]
    pub(crate) fn create_match_players_with_params<const T: usize>(
        &self,
        players: [PlayerId; T],
        params: &MatchCalcParams<T>,
    ) -> [MatchPlayer; T] {
        let stats: [&PlayerStats; T] = array::from_fn(|i| self.get_player_or_default_stats(players[i]));
        create_match_players_from_stats(players, stats, params)
    }

    #[must_use]
    pub(crate) fn create_match_from_registered(&self, players: [RegisteredPlayer<'_>; POD_SIZE]) -> Matchup {
        let params = MatchCalcParams::new(self.game_config());
        Matchup(create_match_players_from_stats(
            players.map(|p| p.id()),
            players.map(|p| p.stats()),
            &params,
        ))
    }

    pub fn create_match(&self, ids: [PlayerId; 4]) -> Result<Matchup, TournamentError> {
        // First check registration
        for id in &ids {
            if !self.is_id_registered(id) {
                return Err(TournamentError::InvalidPlayerId(*id));
            }
        }

        Ok(Matchup(self.create_match_players(ids)))
    }

    pub fn record_entry(&mut self, entry: GameEntry) -> Result<(), TournamentError> {
        let params = MatchCalcParams::new(self.game_config());
        self.record_entry_with_params(entry, &params)
    }

    pub(crate) fn record_entry_with_params(
        &mut self,
        entry: GameEntry,
        params: &MatchCalcParams<POD_SIZE>,
    ) -> Result<(), TournamentError> {
        let ids = *entry.players();
        for id in &ids {
            if !self.is_id_registered(id) {
                return Err(TournamentError::InvalidPlayerId(*id));
            }
        }

        let matchup = Matchup(self.create_match_players_with_params(ids, params));
        let record = matchup.record(entry.winner())?;
        self.insert_game_record(record);
        Ok(())
    }

    pub fn record_game(&mut self, record: GameRecord) -> Result<(), TournamentError> {
        self.insert_game_record(self.update_record(record)?);
        Ok(())
    }

    pub(super) fn insert_game_record(&mut self, record: GameRecord) {
        let mut winner_tracked = false;
        let mom_alpha = self.game_config().momentum_alpha;
        let calibration = self.game_config().calibration_games;

        for (seat, player) in record.matchup().players().iter().enumerate() {
            let stats = self
                .stats
                .entry(player.id())
                .or_insert_with(|| self.default_stats.clone());

            if !winner_tracked && player.id() == record.winner() {
                let momentum = mom_alpha * ((1.0 - player.expected()) - stats.momentum());
                stats.add_win(seat, *player.elo_win(), momentum);
                winner_tracked = true;
            } else {
                let momentum = mom_alpha * (-player.expected() - stats.momentum());
                stats.add_loss(seat, *player.elo_loss(), momentum);
            }
            stats.check_unranked(calibration);
        }

        self.games.push(record);
    }

    #[must_use]
    pub const fn games(&self) -> &Vec<GameRecord> {
        &self.games
    }

    pub fn get_player_games(
        &self,
        id: PlayerId,
    ) -> Result<impl Iterator<Item = &GameRecord>, TournamentError> {
        if !self.is_id_registered(&id) {
            return Err(TournamentError::InvalidPlayerId(id));
        }

        Ok(self.games().iter().filter(move |game| game.has_player(id)))
    }

    pub fn delete_game(&mut self, gid: usize) -> Result<(), TournamentError> {
        if gid >= self.games.len() {
            return Err(TournamentError::GameNotFound(gid));
        }
        self.games.remove(gid);
        self.reload()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use approx::assert_relative_eq;

    use super::*;

    #[test]
    fn expected_adds_up_to_1() {
        #[allow(clippy::needless_pass_by_value, reason = "testing")]
        fn assert_sums_up_to_one<const T: usize>(players: [MatchPlayer; T]) {
            assert_relative_eq!(1.0, players.iter().map(|p| { p.expected() }).sum::<f64>());
        }
        let mut t = Tournament::new();
        let id = t.register_debug_player().unwrap();

        assert_sums_up_to_one(t.create_match_players([id, id]));
        assert_sums_up_to_one(t.create_match_players([id, id, id]));
        assert_sums_up_to_one(t.create_match_players([id, id, id, id]));
        assert_sums_up_to_one(t.create_match_players([id, id, id, id, id]));
        assert_sums_up_to_one(t.create_match_players([id, id, id, id, id, id]));
    }
}
