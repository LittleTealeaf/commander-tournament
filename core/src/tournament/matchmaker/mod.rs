mod create_match;
mod next_player;
mod reorder;

use crate::{
    config::matchmaker::MatchmakerConfig,
    error::TournamentError,
    game::{matchup::Matchup, next_mode::NextPlayerMode},
    player::{LazyRegisteredPlayer, PlayerId},
    tournament::Tournament,
    utils::{Filter, NoFilter},
};

#[derive(Debug, Clone)]
pub struct Matchmaker<'a, F = NoFilter>
where
    F: Filter<LazyRegisteredPlayer<'a>>,
{
    tourn: &'a Tournament,
    player_filter: F,
    config: Option<MatchmakerConfig>,
}

impl Tournament {
    #[must_use]
    pub const fn matchmaker(&self) -> Matchmaker<'_> {
        Matchmaker {
            tourn: self,
            player_filter: NoFilter,
            config: None,
        }
    }
}

impl<'a, F> Matchmaker<'a, F>
where
    F: Filter<LazyRegisteredPlayer<'a>>,
{
    pub fn filter_pool<F2>(self, filter: F2) -> Matchmaker<'a, impl Fn(LazyRegisteredPlayer<'a>) -> bool>
    where
        F2: Fn(LazyRegisteredPlayer<'a>) -> bool,
    {
        Matchmaker {
            tourn: self.tourn,
            config: self.config,
            player_filter: move |player: LazyRegisteredPlayer<'a>| {
                self.player_filter.matches(player) && filter(player)
            },
        }
    }

    pub fn with_pool<F2>(self, filter: F2) -> Matchmaker<'a, F2>
    where
        F2: Fn(LazyRegisteredPlayer<'a>) -> bool,
    {
        Matchmaker {
            tourn: self.tourn,
            config: self.config,
            player_filter: filter,
        }
    }

    #[must_use]
    pub fn with_config(self, config: MatchmakerConfig) -> Self {
        Self {
            config: Some(config),
            ..self
        }
    }

    pub fn create_match(&self, id: PlayerId) -> Result<Matchup, TournamentError> {
        create_match::create_match(self.tourn, id, self.config(), self.player_filter.as_dyn())
    }

    #[must_use]
    pub fn next_player(&self, mode: NextPlayerMode) -> Option<PlayerId> {
        next_player::next_player(self.tourn, mode, self.player_filter.as_dyn())
    }

    pub fn next_match(&self, mode: NextPlayerMode) -> Result<Matchup, TournamentError> {
        let player = self.next_player(mode).ok_or(TournamentError::NotEnoughPlayers)?;
        self.create_match(player)
    }

    #[must_use]
    pub fn next_from_pool(&self, mode: NextPlayerMode, pool: &[PlayerId]) -> Option<PlayerId> {
        next_player::next_from_pool(self.tourn, mode, pool, self.player_filter.as_dyn())
    }

    fn config(&self) -> &MatchmakerConfig {
        self.config
            .as_ref()
            .unwrap_or_else(|| self.tourn.matchmaker_config())
    }
}
