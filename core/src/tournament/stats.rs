use crate::{
    error::TournamentError,
    game::POD_SIZE,
    player::{PlayerId, stats::PlayerStats},
    tournament::{Tournament, matches::MatchCalcParams},
    utils::{DeterministicHasher, FastMap},
};

impl Tournament {
    pub fn recalculate_stats(&mut self) -> Result<(), TournamentError> {
        self.default_stats = PlayerStats::new(self.game_config().initial_elo);

        let mut stats = FastMap::with_capacity_and_hasher(self.players.len(), DeterministicHasher);
        let mut games = Vec::with_capacity(self.games.len());

        core::mem::swap(&mut self.stats, &mut stats);
        core::mem::swap(&mut self.games, &mut games);

        let params = MatchCalcParams::<POD_SIZE>::new(self.game_config());

        (|| {
            for record in &games {
                self.record_entry_with_params(record.into(), &params)?;
            }
            Ok(())
        })()
        .inspect_err(|_| {
            core::mem::swap(&mut self.games, &mut games);
            core::mem::swap(&mut self.stats, &mut stats);
        })
    }

    #[must_use]
    pub fn get_player_or_default_stats(&self, player: PlayerId) -> &PlayerStats {
        self.get_player_stats(player).unwrap_or(&self.default_stats)
    }

    #[must_use]
    pub const fn default_stats(&self) -> &PlayerStats {
        &self.default_stats
    }

    #[must_use]
    pub fn get_player_stats(&self, player: PlayerId) -> Option<&PlayerStats> {
        self.stats.get(&player)
    }
}
