use std::collections::BTreeMap;

use crate::{
    analytics::aggregate::AggregateStats,
    player::{
        PlayerId, RegisteredPlayer,
        color::{ColorIdentity, MtgColor},
    },
    tournament::Tournament,
    utils::sum_into_btree,
};

pub(super) fn aggregated_identity_stats(
    tourn: &Tournament,
    pool: Option<&dyn Fn(PlayerId) -> bool>,
) -> BTreeMap<ColorIdentity, AggregateStats> {
    sum_into_btree(
        aggregated_player_stats(tourn, pool).map(|(player, stats)| (player.info().color_identity(), stats)),
    )
}

pub(super) fn aggregated_color_stats(
    tourn: &Tournament,
    pool: Option<&dyn Fn(PlayerId) -> bool>,
) -> BTreeMap<MtgColor, AggregateStats> {
    sum_into_btree(aggregated_player_stats(tourn, pool).flat_map(|(player, stats)| {
        player
            .info()
            .color_identity()
            .colors()
            .map(move |color| (color, stats.clone()))
    }))
}

fn aggregated_player_stats<'a>(
    tourn: &'a Tournament,
    pool: Option<&'a dyn Fn(PlayerId) -> bool>,
) -> impl Iterator<Item = (RegisteredPlayer<'a>, AggregateStats)> {
    tourn
        .registered_players()
        .filter(move |player| pool.is_none_or(|f| f(player.id())))
        .map(|player| (player, player.stats().into()))
}
