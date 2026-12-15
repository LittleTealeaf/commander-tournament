use core::{array, f64::consts::LN_10};

use crate::{
    config::game::GameConfig,
    error::TournamentError,
    game::{POD_SIZE, entry::GameEntry, match_player::MatchPlayer, matchup::Matchup, record::GameRecord},
    player::{PlayerId, RegisteredPlayer, stats::PlayerStats},
    tournament::Tournament,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct MatchParams<const T: usize> {
    m_ref_win: f64,
    m_ref_loss: f64,
    exp_scale: f64,
}

impl<const T: usize> MatchParams<T> {
    #[must_use]
    #[allow(clippy::cast_precision_loss, reason = "Generic Type to f64")]
    pub(super) fn new(config: &GameConfig) -> Self {
        let alpha = config.momentum_alpha.clamp(0.0, 1.0);
        let p_even = 1.0 / T as f64;
        let decay = 1.0 - alpha;

        Self {
            m_ref_win: (1.0 - p_even) * (1.0 - decay.powi(config.momentum_wins)),
            m_ref_loss: p_even * (1.0 - decay.powi(config.momentum_losses)),
            exp_scale: LN_10 / config.logistic_scale,
        }
    }

    fn calibration_k(config: &GameConfig, games: u32) -> f64 {
        if config.calibration_games == 0 || games >= config.calibration_games {
            config.base_k
        } else {
            let progress = f64::from(games) / f64::from(config.calibration_games);
            progress.mul_add(-(config.initial_k - config.base_k), config.initial_k)
        }
    }

    fn momentum_k(&self, config: &GameConfig, momentum: f64) -> f64 {
        let m_ref = if momentum >= 0.0 {
            self.m_ref_win
        } else {
            self.m_ref_loss
        };
        let x = if m_ref >= 0.0 {
            (momentum.abs() / m_ref).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let t = x * x;
        t.mul_add(config.momentum_k - config.base_k, config.base_k)
    }

    fn k_factor(&self, config: &GameConfig, stats: &PlayerStats) -> f64 {
        Self::calibration_k(config, stats.games()).max(self.momentum_k(config, stats.momentum()))
    }

    #[allow(clippy::cast_precision_loss, reason = "Generic Type to f64")]
    fn expected_scores(&self, stats: [&PlayerStats; T]) -> [f64; T] {
        let max_elo = stats
            .iter()
            .map(|stats| stats.elo())
            .fold(f64::NEG_INFINITY, f64::max);

        // 10^(diff / scale) == exp(diff * ln(10) / scale)
        let gamma: [f64; T] = stats.map(|s| {
            let diff = s.elo() - max_elo;
            if diff >= 0.0 {
                1.0
            } else {
                (diff * self.exp_scale).exp()
            }
        });

        let total_gamma: f64 = gamma.iter().sum();
        if total_gamma > 0.0 {
            gamma.map(|g| g / total_gamma)
        } else {
            [1.0 / T as f64; T]
        }
    }

    #[allow(clippy::indexing_slicing, reason = "Static T-constant range")]
    pub(super) fn build_match_players(
        &self,
        config: &GameConfig,
        players: [PlayerId; T],
        stats: [&PlayerStats; T],
    ) -> [MatchPlayer; T] {
        let expected = self.expected_scores(stats);
        array::from_fn(|i| {
            let k = self.k_factor(config, stats[i]);
            let exp = expected[i];
            let elo_loss = k * exp;
            let elo_win = k - elo_loss;
            MatchPlayer::new(players[i], stats[i].clone(), exp, elo_win, elo_loss)
        })
    }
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
    pub(crate) fn create_match_players<const T: usize>(&self, players: [PlayerId; T]) -> [MatchPlayer; T] {
        let config = self.game_config();
        let params = MatchParams::<T>::new(config);
        let stats = players.map(|id| self.get_player_or_default_stats(id));
        params.build_match_players(config, players, stats)
    }

    #[must_use]
    pub(crate) fn create_match_from_registered(&self, players: [RegisteredPlayer<'_>; POD_SIZE]) -> Matchup {
        Matchup(self.match_params.build_match_players(
            self.game_config(),
            players.map(|p| p.id()),
            players.map(|p| p.stats()),
        ))
    }

    pub fn create_match(&self, ids: [PlayerId; 4]) -> Result<Matchup, TournamentError> {
        // First check registration
        for id in &ids {
            if !self.is_id_registered(id) {
                return Err(TournamentError::InvalidPlayerId(*id));
            }
        }

        let stats = ids.map(|id| self.get_player_or_default_stats(id));
        Ok(Matchup(self.match_params.build_match_players(
            self.game_config(),
            ids,
            stats,
        )))
    }

    pub fn record_entry(&mut self, entry: GameEntry) -> Result<(), TournamentError> {
        let matchup = self.create_match(*entry.players())?;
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

    #[test]
    #[allow(clippy::indexing_slicing, reason = "tests")]
    fn expected_scores_match_powf_formula() {
        let mut tourn = Tournament::new();
        let [a, b, c, d] = tourn.register_debug_players().unwrap();

        tourn
            .record_entry(GameEntry::new([a, b, c, d], a).unwrap())
            .unwrap();
        tourn
            .record_entry(GameEntry::new([a, b, c, d], a).unwrap())
            .unwrap();
        tourn
            .record_entry(GameEntry::new([a, b, c, d], b).unwrap())
            .unwrap();

        let matchup = tourn.create_match([a, b, c, d]).unwrap();
        let scale = tourn.game_config().logistic_scale;
        let elos = [a, b, c, d].map(|id| tourn.get_player_or_default_stats(id).elo());
        let max_elo = elos.into_iter().fold(f64::NEG_INFINITY, f64::max);
        let gammas = elos.map(|elo| 10.0_f64.powf((elo - max_elo) / scale));
        let sum: f64 = gammas.iter().sum();

        for (idx, player) in matchup.players().iter().enumerate() {
            assert_relative_eq!(*player.expected(), gammas[idx] / sum, epsilon = 1e-12);
        }
    }

    #[test]
    fn calibration_k_linearly_decays() {
        let config = GameConfig {
            initial_k: 24.0,
            base_k: 12.0,
            calibration_games: 4,
            ..Default::default()
        };

        assert_relative_eq!(MatchParams::<4>::calibration_k(&config, 0), 24.0);
        assert_relative_eq!(MatchParams::<4>::calibration_k(&config, 2), 18.0);
        assert_relative_eq!(MatchParams::<4>::calibration_k(&config, 4), 12.0);
        assert_relative_eq!(MatchParams::<4>::calibration_k(&config, 10), 12.0);

        let no_cal = GameConfig {
            calibration_games: 0,
            ..config
        };
        assert_relative_eq!(MatchParams::<4>::calibration_k(&no_cal, 0), 12.0);
    }

    #[test]
    fn momentum_k_scales_and_handles_zero_alpha() {
        let config = GameConfig {
            base_k: 12.0,
            calibration_games: 0,
            momentum_alpha: 0.25,
            momentum_k: 20.0,
            momentum_wins: 4,
            momentum_losses: 7,
            ..Default::default()
        };
        let params = MatchParams::<4>::new(&config);

        assert_relative_eq!(params.momentum_k(&config, 0.0), 12.0);
        assert_relative_eq!(params.momentum_k(&config, 1.0), 20.0);

        let zero_alpha_config = GameConfig {
            momentum_alpha: 0.0,
            ..config
        };
        let zero_alpha = MatchParams::<4>::new(&zero_alpha_config);
        let stats = PlayerStats::new(1500.0);
        for player in zero_alpha.build_match_players(&zero_alpha_config, [PlayerId(0); 4], [&stats; 4]) {
            assert!(
                player.elo_win().is_finite() && player.elo_loss().is_finite(),
                "zero momentum_alpha should still produce finite Elo deltas"
            );
            assert_relative_eq!(*player.elo_win() + *player.elo_loss(), 12.0);
        }
    }

    #[test]
    fn set_game_config_updates_match_params() {
        let mut tourn = Tournament::new();
        let [a, b, c, d] = tourn.register_debug_players().unwrap();

        let initial_match = tourn.create_match([a, b, c, d]).unwrap();
        let [initial_first, ..] = initial_match.players();
        assert_relative_eq!(
            initial_first.elo_win() + initial_first.elo_loss(),
            tourn.game_config().initial_k
        );

        let mut updated = tourn.game_config().clone();
        updated.initial_k = 40.0;
        updated.base_k = 20.0;
        updated.logistic_scale = 200.0;
        tourn.set_game_config(updated).unwrap();

        let updated_match = tourn.create_match([a, b, c, d]).unwrap();
        let [updated_first, ..] = updated_match.players();
        assert_relative_eq!(updated_first.elo_win() + updated_first.elo_loss(), 40.0);
    }
}
