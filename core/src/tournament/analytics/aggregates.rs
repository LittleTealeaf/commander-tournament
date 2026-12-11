use std::collections::BTreeMap;

use crate::{
    analytics::aggregate::AggregateStats,
    player::{
        PlayerId, RegisteredPlayer,
        color::{ColorIdentity, MtgColor},
    },
    tournament::analytics::Analytics,
    utils::sum_into_btree,
};

impl<'a, F> Analytics<'a, F>
where
    F: Fn(PlayerId) -> bool,
{
    #[must_use]
    pub fn aggregated_identity_stats(&self) -> BTreeMap<ColorIdentity, AggregateStats> {
        sum_into_btree(
            self.aggregated_player_stats()
                .map(|(player, stats)| (player.info().color_identity(), stats)),
        )
    }

    #[must_use]
    pub fn aggregated_color_stats(&self) -> BTreeMap<MtgColor, AggregateStats> {
        sum_into_btree(self.aggregated_player_stats().flat_map(|(player, stats)| {
            player
                .info()
                .color_identity()
                .colors()
                .map(move |color| (color, stats.clone()))
        }))
    }

    fn aggregated_player_stats(&self) -> impl Iterator<Item = (RegisteredPlayer<'a>, AggregateStats)> {
        self.tourn
            .registered_players()
            .filter(move |player| (self.pool)(player.id()))
            .map(|player| (player, player.stats().into()))
    }
}
