use core::{array, f64::consts::LN_10};

use crate::{
    config::game::GameConfig,
    error::TournamentError,
    game::{POD_SIZE, entry::GameEntry, match_player::MatchPlayer, matchup::Matchup, record::GameRecord},
    player::{PlayerId, RegisteredPlayer, stats::PlayerStats},
    tournament::Tournament,
};

/// Precomputed reference momentum bound and its reciprocal.
#[derive(Debug, Clone, Copy, PartialEq)]
struct MomentumRef {
    value: f64,
    inv: f64,
}

impl MomentumRef {
    #[inline]
    const fn new(value: f64) -> Self {
        let inv = if value > 0.0 { 1.0 / value } else { 0.0 };
        Self { value, inv }
    }

    /// Normalizes `|momentum|` into `[0.0, 1.0]` relative to this reference bound.
    ///
    /// Uses multiplication by the precomputed reciprocal when `value > 0.0`, and preserves
    /// `0.0 / 0.0 = NaN` (which `f64::max` ignores in `k_factor`) and `>0 / 0.0 = inf -> 1.0`
    /// when `value == 0.0` (e.g. when `momentum_alpha == 0.0`).
    #[inline]
    fn normalize(self, abs_momentum: f64) -> f64 {
        if self.value > 0.0 {
            (abs_momentum * self.inv).clamp(0.0, 1.0)
        } else if self.value >= 0.0 {
            (abs_momentum / self.value).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

/// Precomputed constants derived from [`GameConfig`] for building matches of size `T`.
///
/// Cached on [`Tournament`] (and refreshed when [`GameConfig`] changes) so per-match
/// calculation avoids repeating `powi` calls and divisions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MatchCalcParams<const T: usize> {
    base_k: f64,
    initial_k: f64,
    calibration_games: u32,
    k_calibration_slope: f64,
    k_momentum_delta: f64,
    p_even: f64,
    m_ref_win: MomentumRef,
    m_ref_loss: MomentumRef,
    inv_scale_ln10: f64,
}

impl<const T: usize> MatchCalcParams<T> {
    /// Precomputes match calculation parameters for a pod of `T` players from `config`.
    #[must_use]
    #[allow(clippy::cast_precision_loss, reason = "Generic Type to f64")]
    pub fn new(config: &GameConfig) -> Self {
        let alpha = config.momentum_alpha.clamp(0.0, 1.0);
        let p_even = 1.0 / T as f64;
        let decay = 1.0 - alpha;

        let m_ref_win = MomentumRef::new((1.0 - p_even) * (1.0 - decay.powi(config.momentum_wins)));
        let m_ref_loss = MomentumRef::new(p_even * (1.0 - decay.powi(config.momentum_losses)));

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
            inv_scale_ln10: LN_10 / config.logistic_scale,
        }
    }

    /// Linearly decays K from `initial_k` to `base_k` over `calibration_games`.
    #[inline]
    fn calibration_k(&self, games: u32) -> f64 {
        if self.calibration_games == 0 || games >= self.calibration_games {
            self.base_k
        } else {
            f64::from(games).mul_add(self.k_calibration_slope, self.initial_k)
        }
    }

    /// Scales K quadratically toward `momentum_k` as `|momentum|` approaches its reference bound.
    #[inline]
    fn momentum_k(&self, momentum: f64) -> f64 {
        let m_ref = if momentum >= 0.0 {
            self.m_ref_win
        } else {
            self.m_ref_loss
        };
        let x = m_ref.normalize(momentum.abs());
        (x * x).mul_add(self.k_momentum_delta, self.base_k)
    }

    #[inline]
    fn k_factor(&self, stats: &PlayerStats) -> f64 {
        self.calibration_k(stats.games())
            .max(self.momentum_k(stats.momentum()))
    }

    /// Computes normalized logistic expected win probabilities for the pod.
    ///
    /// Uses `10^(diff / scale) = exp(diff * (ln(10) / scale))` relative to `max_elo` for
    /// numerical stability, skipping `exp` for any player at `max_elo` (`diff == 0.0` -> `1.0`)
    /// and multiplying by `1.0 / total_gamma` once instead of dividing `T` times.
    #[allow(clippy::indexing_slicing, reason = "Static T-constant range")]
    fn expected_scores(&self, stats: [&PlayerStats; T]) -> [f64; T] {
        let max_elo = stats
            .iter()
            .map(|stats| stats.elo())
            .fold(f64::NEG_INFINITY, f64::max);

        let gamma: [f64; T] = array::from_fn(|i| {
            let diff = stats[i].elo() - max_elo;
            if diff >= 0.0 {
                1.0
            } else {
                (diff * self.inv_scale_ln10).exp()
            }
        });

        let total_gamma: f64 = gamma.iter().sum();
        if total_gamma > 0.0 {
            let inv_total_gamma = 1.0 / total_gamma;
            array::from_fn(|i| gamma[i] * inv_total_gamma)
        } else {
            [self.p_even; T]
        }
    }

    /// Builds [`MatchPlayer`] entries from pre-resolved IDs and stats references.
    #[allow(clippy::indexing_slicing, reason = "Static T-constant range")]
    pub(crate) fn build_match_players(
        &self,
        players: [PlayerId; T],
        stats: [&PlayerStats; T],
    ) -> [MatchPlayer; T] {
        let expected = self.expected_scores(stats);
        array::from_fn(|i| {
            let k = self.k_factor(stats[i]);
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
    #[allow(clippy::indexing_slicing, reason = "Static T-constant range")]
    pub(crate) fn create_match_players<const T: usize>(&self, players: [PlayerId; T]) -> [MatchPlayer; T] {
        let params = MatchCalcParams::<T>::new(self.game_config());
        let stats: [&PlayerStats; T] = array::from_fn(|i| self.get_player_or_default_stats(players[i]));
        params.build_match_players(players, stats)
    }

    #[must_use]
    pub(crate) fn create_match_from_registered(&self, players: [RegisteredPlayer<'_>; POD_SIZE]) -> Matchup {
        Matchup(
            self.match_calc_params
                .build_match_players(players.map(|p| p.id()), players.map(|p| p.stats())),
        )
    }

    #[allow(clippy::indexing_slicing, reason = "Static POD_SIZE array")]
    pub fn create_match(&self, ids: [PlayerId; 4]) -> Result<Matchup, TournamentError> {
        // First check registration
        for id in &ids {
            if !self.is_id_registered(id) {
                return Err(TournamentError::InvalidPlayerId(*id));
            }
        }

        let stats: [&PlayerStats; POD_SIZE] = array::from_fn(|i| self.get_player_or_default_stats(ids[i]));
        Ok(Matchup(self.match_calc_params.build_match_players(ids, stats)))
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
    fn expected_scores_match_reference_powf_formula() {
        let mut tourn = Tournament::new();
        let [a, b, c, d] = tourn.register_debug_players().unwrap();

        // Record varied games so all 4 players have distinct Elos.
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
            let expected_ref = gammas[idx] / sum;
            assert_relative_eq!(*player.expected(), expected_ref, epsilon = 1e-12);
        }
    }

    #[test]
    fn calibration_and_momentum_k_behavior() {
        let config = GameConfig {
            initial_k: 24.0,
            base_k: 12.0,
            calibration_games: 4,
            momentum_alpha: 0.25,
            momentum_k: 20.0,
            momentum_wins: 4,
            momentum_losses: 7,
            ..Default::default()
        };
        let params = MatchCalcParams::<4>::new(&config);

        assert_relative_eq!(params.calibration_k(0), 24.0, epsilon = 1e-12);
        assert_relative_eq!(params.calibration_k(2), 18.0, epsilon = 1e-12);
        assert_relative_eq!(params.calibration_k(4), 12.0, epsilon = 1e-12);
        assert_relative_eq!(params.calibration_k(10), 12.0, epsilon = 1e-12);

        let no_cal = MatchCalcParams::<4>::new(&GameConfig {
            calibration_games: 0,
            ..config
        });
        assert_relative_eq!(no_cal.calibration_k(0), 12.0, epsilon = 1e-12);

        // Positive momentum above m_ref_win clamps to momentum_k.
        assert_relative_eq!(params.momentum_k(0.0), 12.0, epsilon = 1e-12);
        assert_relative_eq!(params.momentum_k(1.0), 20.0, epsilon = 1e-12);

        // Zero momentum_alpha sets m_ref == 0.0 without producing NaN K-factors.
        let zero_alpha = MatchCalcParams::<4>::new(&GameConfig {
            momentum_alpha: 0.0,
            calibration_games: 0,
            ..config
        });
        let stats = PlayerStats::new(1500.0);
        let players = zero_alpha.build_match_players([PlayerId(0); 4], [&stats; 4]);
        for p in players {
            assert!(
                p.elo_win().is_finite() && p.elo_loss().is_finite(),
                "zero momentum_alpha must produce finite Elo deltas"
            );
            assert_relative_eq!(*p.elo_win() + *p.elo_loss(), 12.0, epsilon = 1e-12);
        }
    }

    #[test]
    fn set_game_config_refreshes_cached_match_calc_params() {
        let mut tourn = Tournament::new();
        let [a, b, c, d] = tourn.register_debug_players().unwrap();

        let initial_match = tourn.create_match([a, b, c, d]).unwrap();
        let [initial_first, ..] = initial_match.players();
        let initial_k_sum = initial_first.elo_win() + initial_first.elo_loss();
        assert_relative_eq!(initial_k_sum, tourn.game_config().initial_k, epsilon = 1e-12);

        let mut updated = tourn.game_config().clone();
        updated.initial_k = 40.0;
        updated.base_k = 20.0;
        updated.logistic_scale = 200.0;
        tourn.set_game_config(updated).unwrap();

        let updated_match = tourn.create_match([a, b, c, d]).unwrap();
        let [updated_first, ..] = updated_match.players();
        let updated_k_sum = updated_first.elo_win() + updated_first.elo_loss();
        assert_relative_eq!(updated_k_sum, 40.0, epsilon = 1e-12);
    }
}
