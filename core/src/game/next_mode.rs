use crate::{
    player::{PlayerId, RegisteredPlayer},
    tournament::Tournament,
};

#[derive(Debug, Copy, Clone, PartialEq, Eq, derive_more::Display, Default, strum::VariantArray)]
pub enum NextPlayerMode {
    #[display("Default")]
    #[default]
    /// Default:
    /// - If there are players in calibration, selects the player with the least games
    /// - Otherwise grabs the player who has not played the longest
    Default,
    /// Least number of games played
    #[display("Least Games")]
    LeastGames,
    /// Player who has not played the longest
    #[display("Longest Break")]
    LongestBreak,
}

impl NextPlayerMode {
    #[must_use]
    pub fn next_player(self, tourn: &Tournament) -> Option<PlayerId> {
        self.next_player_with_filter(tourn, |player| {
            !(player.info().is_archived()) && !(player.info().is_precon())
        })
    }

    pub fn next_player_with_filter<F>(self, tourn: &Tournament, pool: F) -> Option<PlayerId>
    where
        F: Fn(&RegisteredPlayer<'_>) -> bool,
    {
        let pool = tourn
            .registered_players()
            .filter(pool)
            .map(|p| p.id())
            .collect::<Vec<_>>();
        self.next_from_pool(tourn, &pool)
    }

    #[must_use]
    pub fn next_from_pool(self, tourn: &Tournament, pool: &[PlayerId]) -> Option<PlayerId> {
        match self {
            Self::Default => {
                if let Some((games, id)) = pool
                    .iter()
                    .map(|id| (tourn.get_player_or_default_stats(*id).games(), *id))
                    .min()
                    && games < tourn.game_config().calibration_games
                {
                    return Some(id);
                }

                longest_break(tourn, pool)
            }
            Self::LongestBreak => longest_break(tourn, pool),
            Self::LeastGames => Some(
                pool.iter()
                    .map(|id| (tourn.get_player_or_default_stats(*id).games(), *id))
                    .min()?
                    .1,
            ),
        }
    }
}

fn longest_break(tourn: &Tournament, pool: &[PlayerId]) -> Option<PlayerId> {
    let mut pool = pool.iter().copied().collect::<im::HashSet<_>>();

    if pool.len() <= 1 {
        return pool.into_iter().next();
    }

    let games = tourn.games().iter().rev();

    for game in games {
        for player in game.players() {
            pool.remove(&player.id());
            if pool.len() <= 1 {
                return pool.into_iter().next();
            }
        }
    }

    pool.into_iter().min()
}
