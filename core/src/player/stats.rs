use crate::game::POD_SIZE;

const MINIMUM_ELO: f64 = 1.0;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, getset::CopyGetters)]
#[getset(get_copy = "pub")]
pub struct PlayerStats {
    elo: f64,
    games: u32,
    wins: u32,
    elo_peak: f64,
    momentum: f64,
    is_unranked: bool,
    seats_played: [u32; POD_SIZE],
}

impl PlayerStats {
    #[must_use]
    pub const fn new(elo: f64) -> Self {
        Self {
            elo: elo.max(MINIMUM_ELO),
            games: 0,
            wins: 0,
            elo_peak: elo,
            momentum: 0.0,
            is_unranked: true,
            seats_played: [0; POD_SIZE],
        }
    }

    #[must_use]
    pub fn wr(&self) -> Option<f64> {
        (self.games > 0).then(|| f64::from(self.wins) / f64::from(self.games))
    }

    #[must_use]
    pub fn wr_unwrap(&self) -> f64 {
        self.wr().unwrap_or(0.0)
    }

    pub(crate) fn add_win(&mut self, seat: usize, elo_change: f64, momentum_change: f64) {
        self.momentum = (self.momentum + momentum_change).clamp(-1.0, 1.0);
        self.games += 1;
        self.wins += 1;
        self.elo += elo_change.abs();
        if self.elo > self.elo_peak {
            self.elo_peak = self.elo;
        }
        if let Some(count) = self.seats_played.get_mut(seat) {
            *count += 1;
        }
    }

    pub(crate) fn add_loss(&mut self, seat: usize, elo_change: f64, momentum_change: f64) {
        self.momentum = (self.momentum + momentum_change).clamp(-1.0, 1.0);
        self.games += 1;
        self.elo -= elo_change.abs();
        if self.elo < MINIMUM_ELO {
            self.elo = MINIMUM_ELO;
        }
        if self.wins == 0 {
            self.elo_peak = self.elo;
        }
        if let Some(count) = self.seats_played.get_mut(seat) {
            *count += 1;
        }
    }

    pub(crate) const fn check_unranked(&mut self, games: u32) {
        if self.is_unranked && self.games >= games {
            self.is_unranked = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;

    #[test]
    fn elo_has_minimum() {
        assert_relative_eq!(MINIMUM_ELO, PlayerStats::new(0.0).elo());
        let mut stats = PlayerStats::new(1500.0);
        stats.add_loss(0, 1600.0, 0.0);
        assert_relative_eq!(MINIMUM_ELO, stats.elo());
    }

    #[test]
    fn loss_with_negative_elo() {
        let mut stats = PlayerStats::new(1500.0);
        stats.add_loss(0, -500.0, 0.0);
        assert_relative_eq!(1000.0, stats.elo());
    }

    #[test]
    fn win_with_negative_elo() {
        let mut stats = PlayerStats::new(1500.0);
        stats.add_win(0, -500.0, 0.0);
        assert_relative_eq!(2000.0, stats.elo());
    }

    #[test]
    fn wr_only_when_games() {
        let mut stats = PlayerStats::new(1500.0);
        assert!(stats.wr().is_none());
        stats.add_loss(0, 100.0, 0.0);
        assert!(stats.wr().is_some());
        stats.add_win(0, 100.0, 0.0);
        assert!(stats.wr().is_some());
    }

    #[test]
    fn add_win_increases_counts() {
        let mut stats = PlayerStats::new(1500.0);
        stats.add_win(0, 500.0, 0.0);
        assert_eq!(1, stats.games());
        assert_eq!(1, stats.wins());
    }

    #[test]
    fn add_loss_increases_counts() {
        let mut stats = PlayerStats::new(1500.0);
        stats.add_loss(0, 500.0, 0.0);
        assert_eq!(1, stats.games());
        assert_eq!(0, stats.wins());
    }

    #[test]
    fn add_win_increases_elo() {
        let elo = 2000.0;
        let mut stats = PlayerStats::new(elo);
        stats.add_win(0, 100.0, 0.0);
        assert_relative_eq!(2100.0, stats.elo());
    }

    #[test]
    fn add_loss_decreases_elo() {
        let elo = 2000.0;
        let mut stats = PlayerStats::new(elo);
        stats.add_loss(0, 100.0, 0.0);
        assert_relative_eq!(1900.0, stats.elo());
    }

    #[test]
    fn peak_elo_starts_at_elo() {
        const ELO: f64 = 2000.0;
        let stats = PlayerStats::new(ELO);
        assert_relative_eq!(ELO, stats.elo_peak());
    }

    #[test]
    fn peak_elo_increases_with_win() {
        let mut stats = PlayerStats::new(1500.0);
        stats.add_win(0, 500.0, 0.0);
        assert_relative_eq!(2000.0, stats.elo_peak());
    }

    #[test]
    fn peak_elo_drops_with_loss_before_first_win() {
        let mut stats = PlayerStats::new(1500.0);
        stats.add_loss(0, 400.0, 0.0);
        assert_relative_eq!(1100.0, stats.elo_peak());
    }

    #[test]
    fn peak_elo_remains_with_loss_after_first_win() {
        let mut stats = PlayerStats::new(1500.0);
        stats.add_win(0, 100.0, 0.0);
        stats.add_loss(0, 400.0, 0.0);
        assert_relative_eq!(1600.0, stats.elo_peak());
    }

    #[test]
    fn peak_elo_remains_when_winning_below() {
        let mut stats = PlayerStats::new(1500.0);
        stats.add_win(0, 500.0, 0.0); // establishes peak at 2000
        stats.add_loss(0, 500.0, 0.0);
        stats.add_win(0, 400.0, 0.0);
        assert_relative_eq!(1900.0, stats.elo());
        assert_relative_eq!(2000.0, stats.elo_peak());
    }

    #[test]
    fn wr_unwraps_to_zero() {
        let stats = PlayerStats::new(1500.0);
        assert_relative_eq!(stats.wr_unwrap(), 0.0);
    }

    #[test]
    fn wr_unwraps_to_wr() {
        let mut stats = PlayerStats::new(1500.0);
        stats.add_win(0, 25.0, 0.0);
        stats.add_loss(0, 25.0, 0.0);
        assert_relative_eq!(stats.wr_unwrap(), 0.5);
    }

    #[test]
    fn momentum_starts_at_zero() {
        let stats = PlayerStats::new(1500.0);
        assert_relative_eq!(0.0, stats.momentum());
    }

    #[test]
    fn add_win_updates_momentum() {
        let mut stats = PlayerStats::new(1500.0);
        stats.add_win(0, 25.0, 0.35);
        assert_relative_eq!(0.35, stats.momentum());
        stats.add_win(0, 25.0, -0.10);
        assert_relative_eq!(0.25, stats.momentum());
    }

    #[test]
    fn add_loss_updates_momentum() {
        let mut stats = PlayerStats::new(1500.0);
        stats.add_loss(0, 25.0, -0.20);
        assert_relative_eq!(-0.20, stats.momentum());
        stats.add_loss(0, 25.0, 0.05);
        assert_relative_eq!(-0.15, stats.momentum());
    }

    #[test]
    fn momentum_clamps_to_upper_bound() {
        let mut stats = PlayerStats::new(1500.0);
        stats.add_win(0, 25.0, 1.5);
        assert_relative_eq!(1.0, stats.momentum());

        let mut stats = PlayerStats::new(1500.0);
        stats.add_loss(0, 25.0, 1.5);
        assert_relative_eq!(1.0, stats.momentum());
    }

    #[test]
    fn momentum_clamps_to_lower_bound() {
        let mut stats = PlayerStats::new(1500.0);
        stats.add_loss(0, 25.0, -1.5);
        assert_relative_eq!(-1.0, stats.momentum());

        let mut stats = PlayerStats::new(1500.0);
        stats.add_win(0, 25.0, -1.5);
        assert_relative_eq!(-1.0, stats.momentum());
    }
}
