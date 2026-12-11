mod create_match;
mod next_player;
mod reorder;

use crate::{
    config::matchmaker::MatchmakerConfig,
    error::TournamentError,
    game::{matchup::Matchup, next_mode::NextPlayerMode},
    player::{LazyRegisteredPlayer, PlayerId},
    tournament::Tournament,
};

#[derive(Debug, Clone, Copy, Default)]
pub struct NoFilter;

pub trait PlayerFilter {
    fn matches(&self, player: LazyRegisteredPlayer<'_>) -> bool;

    fn as_dyn(&self) -> Option<&dyn Fn(LazyRegisteredPlayer<'_>) -> bool>;
}

impl PlayerFilter for NoFilter {
    #[inline]
    fn matches(&self, _player: LazyRegisteredPlayer<'_>) -> bool {
        true
    }

    #[inline]
    fn as_dyn(&self) -> Option<&dyn Fn(LazyRegisteredPlayer<'_>) -> bool> {
        None
    }
}

impl<F> PlayerFilter for F
where
    F: Fn(LazyRegisteredPlayer<'_>) -> bool,
{
    #[inline]
    fn matches(&self, player: LazyRegisteredPlayer<'_>) -> bool {
        self(player)
    }

    #[inline]
    fn as_dyn(&self) -> Option<&dyn Fn(LazyRegisteredPlayer<'_>) -> bool> {
        Some(self)
    }
}

#[derive(Debug, Clone)]
pub struct Matchmaker<'a, F = NoFilter>
where
    F: PlayerFilter,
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
    F: PlayerFilter,
{
    pub fn filter_pool<F2>(self, filter: F2) -> Matchmaker<'a, impl Fn(LazyRegisteredPlayer<'_>) -> bool>
    where
        F2: Fn(LazyRegisteredPlayer<'_>) -> bool,
    {
        Matchmaker {
            tourn: self.tourn,
            config: self.config,
            player_filter: move |player: LazyRegisteredPlayer<'_>| {
                self.player_filter.matches(player) && filter(player)
            },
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
