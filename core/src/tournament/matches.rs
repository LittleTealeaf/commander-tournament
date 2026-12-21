use core::array;

use crate::{
    config::game::GameConfig,
    error::TournamentError,
    game::{POD_SIZE, entry::GameEntry, match_player::MatchPlayer, matchup::Matchup, record::GameRecord},
    player::{PlayerId, RegisteredPlayer, stats::PlayerStats},
    tournament::Tournament,
};

impl Tournament {
    pub fn update_record(&self, record: GameRecord) -> Result<GameRecord, TournamentError> {
        let (matchup, winner) = record.decompose();
        self.create_match(matchup.ids())?.record(winner)
    }

    pub fn update_match(&self, matchup: &Matchup) -> Result<Matchup, TournamentError> {
        self.create_match(matchup.ids())
    }

    pub(crate) fn create_match_players_from_registered(
        &self,
        players: [RegisteredPlayer<'_>; POD_SIZE],
    ) -> Matchup {
        Matchup(build_match_players(
            self.game_config(),
            players.map(|p| p.id()),
            players.map(|p| p.stats()),
        ))
    }

    #[must_use]
    pub(crate) fn create_match_players(&self, players: [PlayerId; POD_SIZE]) -> [MatchPlayer; POD_SIZE] {
        let config = self.game_config();
        let stats = players.map(|id| self.get_player_or_default_stats(id));
        build_match_players(config, players, stats)
    }

    pub fn create_match(&self, ids: [PlayerId; POD_SIZE]) -> Result<Matchup, TournamentError> {
        // First check registration
        for id in &ids {
            if !self.is_id_registered(id) {
                return Err(TournamentError::InvalidPlayerId(*id));
            }
        }

        Ok(Matchup(self.create_match_players(ids)))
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
        let mom_alpha = self.game_config().momentum_alpha();
        let calibration = self.game_config().calibration_games();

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

#[allow(clippy::indexing_slicing, reason = "Hard-coded array indexes")]
fn build_match_players(
    config: &GameConfig,
    players: [PlayerId; POD_SIZE],
    stats: [&PlayerStats; POD_SIZE],
) -> [MatchPlayer; POD_SIZE] {
    let expected = expected_scores(config, stats);
    array::from_fn(|i| {
        let k = calibration_k(config, stats[i].games());
        let exp = expected[i];
        let elo_loss = k * exp;
        let elo_win = k - elo_loss;
        MatchPlayer::new(players[i], stats[i].clone(), exp, elo_win, elo_loss)
    })
}

fn expected_scores(config: &GameConfig, stats: [&PlayerStats; POD_SIZE]) -> [f64; POD_SIZE] {
    let max_elo = stats
        .iter()
        .map(|stats| stats.elo())
        .fold(f64::NEG_INFINITY, f64::max);

    let gamma: [f64; POD_SIZE] = stats.map(|s| {
        let diff = s.elo() - max_elo;
        if diff >= 0.0 {
            1.0
        } else {
            (diff * config.exponential_scale()).exp()
        }
    });

    let total_gamma: f64 = gamma.iter().sum();

    if total_gamma >= 0.0 {
        gamma.map(|g| g / total_gamma)
    } else {
        #[allow(clippy::cast_precision_loss, reason = "Precision not necessary")]
        [1.0 / POD_SIZE as f64; POD_SIZE]
    }
}

fn calibration_k(config: &GameConfig, games: u32) -> f64 {
    if config.calibration_games() == 0 || games >= config.calibration_games() {
        config.base_k()
    } else {
        let progress = f64::from(games) / f64::from(config.calibration_games());
        progress.mul_add(-(config.initial_k() - config.base_k()), config.initial_k())
    }
}
