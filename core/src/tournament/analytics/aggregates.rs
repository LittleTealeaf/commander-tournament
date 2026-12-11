use std::collections::BTreeMap;

use strum::VariantArray;

use crate::{
    analytics::aggregate::AggregateStats,
    player::{
        PlayerId,
        color::{ColorIdentity, MtgColor},
    },
    tournament::Tournament,
};

pub(super) fn aggregated_identity_stats(
    tourn: &Tournament,
    pool: Option<&dyn Fn(PlayerId) -> bool>,
) -> BTreeMap<ColorIdentity, AggregateStats> {
    let mut buckets = [const { AggregateStats::empty() }; 32];

    for (&id, info) in tourn.players() {
        if pool.is_some_and(|f| !f(id)) {
            continue;
        }
        if let Some(bucket) = buckets.get_mut(usize::from(info.color_identity().bits())) {
            bucket.add_player_stats(tourn.get_player_or_default_stats(id));
        }
    }

    ColorIdentity::IDENTITIES
        .into_iter()
        .zip(buckets)
        .filter(|(_, stats)| stats.count() > 0)
        .collect()
}

pub(super) fn aggregated_color_stats(
    tourn: &Tournament,
    pool: Option<&dyn Fn(PlayerId) -> bool>,
) -> BTreeMap<MtgColor, AggregateStats> {
    let mut buckets = [const { AggregateStats::empty() }; 5];

    for (&id, info) in tourn.players() {
        if pool.is_some_and(|f| !f(id)) {
            continue;
        }
        let identity = info.color_identity();
        if identity.is_colorless() {
            continue;
        }
        let stats = tourn.get_player_or_default_stats(id);
        for (&color, slot) in MtgColor::VARIANTS.iter().zip(buckets.iter_mut()) {
            if identity.has_color(color) {
                slot.add_player_stats(stats);
            }
        }
    }

    MtgColor::VARIANTS
        .iter()
        .copied()
        .zip(buckets)
        .filter(|(_, stats)| stats.count() > 0)
        .collect()
}
