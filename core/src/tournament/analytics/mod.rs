use std::collections::BTreeMap;

use crate::{
    analytics::{aggregate::AggregateStats, winloss::MatchPerformance},
    error::TournamentError,
    player::{
        PlayerId, RegisteredPlayer,
        color::{ColorIdentity, MtgColor},
    },
    tournament::Tournament,
};

mod aggregates;
mod winloss;

#[derive(Debug, Clone, Copy, Default)]
pub struct NoFilter;

pub trait PoolFilter {
    fn matches(&self, id: PlayerId) -> bool;

    fn as_dyn(&self) -> Option<&dyn Fn(PlayerId) -> bool>;
}

impl PoolFilter for NoFilter {
    #[inline]
    fn matches(&self, _id: PlayerId) -> bool {
        true
    }

    #[inline]
    fn as_dyn(&self) -> Option<&dyn Fn(PlayerId) -> bool> {
        None
    }
}

impl<F> PoolFilter for F
where
    F: Fn(PlayerId) -> bool,
{
    #[inline]
    fn matches(&self, id: PlayerId) -> bool {
        self(id)
    }

    #[inline]
    fn as_dyn(&self) -> Option<&dyn Fn(PlayerId) -> bool> {
        Some(self)
    }
}

#[derive(Debug, Clone)]
pub struct Analytics<'a, F = NoFilter>
where
    F: PoolFilter,
{
    tourn: &'a Tournament,
    pool: F,
}

impl Tournament {
    #[must_use]
    pub const fn analytics(&self) -> Analytics<'_> {
        Analytics {
            tourn: self,
            pool: NoFilter,
        }
    }
}

impl<'a, F> Analytics<'a, F>
where
    F: PoolFilter,
{
    pub fn with_pool<F2>(self, pool: F2) -> Analytics<'a, F2>
    where
        F2: Fn(PlayerId) -> bool,
    {
        Analytics {
            tourn: self.tourn,
            pool,
        }
    }

    pub fn filter_pool<F2>(self, filter: F2) -> Analytics<'a, impl Fn(PlayerId) -> bool>
    where
        F2: Fn(PlayerId) -> bool,
    {
        Analytics {
            tourn: self.tourn,
            pool: move |id| self.pool.matches(id) && filter(id),
        }
    }

    pub fn validated_pool(&self) -> impl Iterator<Item = PlayerId> {
        self.tourn
            .players()
            .keys()
            .copied()
            .filter(|i| self.pool.matches(*i))
    }

    #[must_use]
    pub fn aggregated_identity_stats(&self) -> BTreeMap<ColorIdentity, AggregateStats> {
        aggregates::aggregated_identity_stats(self.tourn, self.pool.as_dyn())
    }

    #[must_use]
    pub fn aggregated_color_stats(&self) -> BTreeMap<MtgColor, AggregateStats> {
        aggregates::aggregated_color_stats(self.tourn, self.pool.as_dyn())
    }

    pub fn player_vs_player_performance(
        &self,
        id: PlayerId,
    ) -> Result<impl Iterator<Item = (RegisteredPlayer<'a>, MatchPerformance)> + use<'a, F>, TournamentError>
    {
        winloss::player_vs_player_performance(self.tourn, id, self.pool.as_dyn())
    }

    pub fn player_vs_identity_performance(
        &self,
        id: PlayerId,
    ) -> Result<BTreeMap<ColorIdentity, MatchPerformance>, TournamentError> {
        winloss::player_vs_identity_performance(self.tourn, id, self.pool.as_dyn())
    }

    pub fn player_vs_color_performance(
        &self,
        id: PlayerId,
    ) -> Result<BTreeMap<MtgColor, MatchPerformance>, TournamentError> {
        winloss::player_vs_color_performance(self.tourn, id, self.pool.as_dyn())
    }

    #[must_use]
    pub fn identity_vs_identity_performance(
        &self,
        identity: ColorIdentity,
    ) -> BTreeMap<ColorIdentity, MatchPerformance> {
        winloss::identity_vs_identity_performance(self.tourn, identity, self.pool.as_dyn())
    }

    #[must_use]
    pub fn identity_vs_color_performance(
        &self,
        identity: ColorIdentity,
    ) -> BTreeMap<MtgColor, MatchPerformance> {
        winloss::identity_vs_color_performance(self.tourn, identity, self.pool.as_dyn())
    }

    #[must_use]
    pub fn color_vs_color_performance(&self, color: MtgColor) -> BTreeMap<MtgColor, MatchPerformance> {
        winloss::color_vs_color_performance(self.tourn, color, self.pool.as_dyn())
    }
}
