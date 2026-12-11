use std::collections::BTreeMap;

use strum::VariantArray;

use crate::{
    analytics::winloss::MatchPerformance,
    error::TournamentError,
    game::POD_SIZE,
    player::{
        PlayerId, RegisteredPlayer,
        color::{ColorIdentity, MtgColor},
    },
    tournament::Tournament,
    utils::{DeterministicHasher, FastMap},
};

const ABSENT: u8 = u8::MAX;

#[derive(Clone, Copy)]
enum TargetFilter {
    Identity(ColorIdentity),
    Color(MtgColor),
}

impl TargetFilter {
    #[inline]
    const fn matches(self, identity: ColorIdentity) -> bool {
        match self {
            Self::Identity(target) => identity.bits() == target.bits(),
            Self::Color(color) => identity.has_color(color),
        }
    }
}

enum IdentityLookup {
    Dense(Vec<u8>),
    Sparse(FastMap<PlayerId, ColorIdentity>),
}

impl IdentityLookup {
    fn build(
        tourn: &Tournament,
        pool: Option<&dyn Fn(PlayerId) -> bool>,
        target: TargetFilter,
    ) -> Option<Self> {
        let players = tourn.players();
        if players.is_empty() {
            return None;
        }

        let max_id = players.keys().next_back().map_or(0, |id| id.0 as usize);
        let use_dense = max_id <= 1024 || max_id <= players.len().saturating_mul(4);

        let mut has_target = false;
        if use_dense {
            let mut table = vec![ABSENT; max_id + 1];
            for (&id, info) in players {
                if pool.is_some_and(|f| !f(id)) {
                    continue;
                }
                let ci = info.color_identity();
                if target.matches(ci) {
                    has_target = true;
                }
                if let Some(slot) = table.get_mut(id.0 as usize) {
                    *slot = ci.bits();
                }
            }
            has_target.then_some(Self::Dense(table))
        } else {
            let mut map = FastMap::with_capacity_and_hasher(players.len(), DeterministicHasher);
            for (&id, info) in players {
                if pool.is_some_and(|f| !f(id)) {
                    continue;
                }
                let ci = info.color_identity();
                if target.matches(ci) {
                    has_target = true;
                }
                map.insert(id, ci);
            }
            has_target.then_some(Self::Sparse(map))
        }
    }

    #[inline]
    fn get(&self, id: PlayerId) -> Option<ColorIdentity> {
        match self {
            Self::Dense(table) => table
                .get(id.0 as usize)
                .copied()
                .filter(|&b| b != ABSENT)
                .and_then(|b| ColorIdentity::IDENTITIES.get(usize::from(b)).copied()),
            Self::Sparse(map) => map.get(&id).copied(),
        }
    }
}

fn player_performance(
    tourn: &Tournament,
    id: PlayerId,
    pool: Option<&dyn Fn(PlayerId) -> bool>,
) -> Result<FastMap<PlayerId, MatchPerformance>, TournamentError> {
    tourn.require_id_registered(id)?;

    let cap = tourn
        .players()
        .len()
        .min(tourn.games().len().saturating_mul(POD_SIZE - 1));
    let mut map: FastMap<PlayerId, MatchPerformance> =
        FastMap::with_capacity_and_hasher(cap, DeterministicHasher);

    for game in tourn.games() {
        let seats = game.players();
        if !seats.iter().any(|p| p.id() == id) {
            continue;
        }

        let winner = game.winner();
        let index_winner = seats.iter().position(|p| p.id() == winner).unwrap_or(0);

        for (i, p_i) in seats.iter().enumerate() {
            if p_i.id() != id {
                continue;
            }
            for (j, p_j) in seats.iter().enumerate() {
                if i == j {
                    continue;
                }
                let opp = p_j.id();
                if pool.is_some_and(|f| !f(opp)) {
                    continue;
                }
                let perf = if i == index_winner {
                    MatchPerformance::WIN
                } else if j == index_winner {
                    MatchPerformance::LOSS
                } else {
                    MatchPerformance::DRAW
                };
                *map.entry(opp).or_default() += perf;
            }
        }
    }

    Ok(map)
}

pub(super) fn player_vs_player_performance<'a>(
    tourn: &'a Tournament,
    id: PlayerId,
    pool: Option<&dyn Fn(PlayerId) -> bool>,
) -> Result<impl Iterator<Item = (RegisteredPlayer<'a>, MatchPerformance)> + use<'a>, TournamentError> {
    let mut map = player_performance(tourn, id, pool)?;
    map.remove(&id);
    Ok(map
        .into_iter()
        .filter_map(|(opp, perf)| Some((tourn.get_registered_player(opp)?, perf))))
}

fn player_vs_identity_buckets(
    tourn: &Tournament,
    id: PlayerId,
    pool: Option<&dyn Fn(PlayerId) -> bool>,
) -> Result<[MatchPerformance; 32], TournamentError> {
    let mut buckets = [MatchPerformance::default(); 32];
    for (opp, perf) in player_performance(tourn, id, pool)? {
        if let Some(info) = tourn.get_player_info(&opp)
            && let Some(slot) = buckets.get_mut(usize::from(info.color_identity().bits()))
        {
            *slot += perf;
        }
    }
    Ok(buckets)
}

pub(super) fn player_vs_identity_performance(
    tourn: &Tournament,
    id: PlayerId,
    pool: Option<&dyn Fn(PlayerId) -> bool>,
) -> Result<BTreeMap<ColorIdentity, MatchPerformance>, TournamentError> {
    Ok(identities_to_btree(&player_vs_identity_buckets(tourn, id, pool)?))
}

pub(super) fn player_vs_color_performance(
    tourn: &Tournament,
    id: PlayerId,
    pool: Option<&dyn Fn(PlayerId) -> bool>,
) -> Result<BTreeMap<MtgColor, MatchPerformance>, TournamentError> {
    Ok(identities_to_color_btree(&player_vs_identity_buckets(
        tourn, id, pool,
    )?))
}

pub(super) fn identity_vs_identity_performance(
    tourn: &Tournament,
    identity: ColorIdentity,
    pool: Option<&dyn Fn(PlayerId) -> bool>,
) -> BTreeMap<ColorIdentity, MatchPerformance> {
    identities_to_btree(&accumulate_vs_identities(
        tourn,
        pool,
        TargetFilter::Identity(identity),
    ))
}

pub(super) fn identity_vs_color_performance(
    tourn: &Tournament,
    identity: ColorIdentity,
    pool: Option<&dyn Fn(PlayerId) -> bool>,
) -> BTreeMap<MtgColor, MatchPerformance> {
    identities_to_color_btree(&accumulate_vs_identities(
        tourn,
        pool,
        TargetFilter::Identity(identity),
    ))
}

pub(super) fn color_vs_color_performance(
    tourn: &Tournament,
    color: MtgColor,
    pool: Option<&dyn Fn(PlayerId) -> bool>,
) -> BTreeMap<MtgColor, MatchPerformance> {
    identities_to_color_btree(&accumulate_vs_identities(tourn, pool, TargetFilter::Color(color)))
}

fn accumulate_vs_identities(
    tourn: &Tournament,
    pool: Option<&dyn Fn(PlayerId) -> bool>,
    target: TargetFilter,
) -> [MatchPerformance; 32] {
    let mut buckets = [MatchPerformance::default(); 32];
    let Some(lookup) = IdentityLookup::build(tourn, pool, target) else {
        return buckets;
    };

    for game in tourn.games() {
        let seats = game.players();
        let seat_ci = seats.each_ref().map(|p| lookup.get(p.id()));
        if !seat_ci.iter().any(|ci| ci.is_some_and(|c| target.matches(c))) {
            continue;
        }

        let winner = game.winner();
        let index_winner = seats.iter().position(|p| p.id() == winner).unwrap_or(0);

        for (i, ci_i) in seat_ci.iter().enumerate() {
            let Some(c_i) = ci_i else {
                continue;
            };
            if !target.matches(*c_i) {
                continue;
            }
            for (j, ci_j) in seat_ci.iter().enumerate() {
                if i == j {
                    continue;
                }
                let Some(opp_ci) = ci_j else {
                    continue;
                };
                let perf = if i == index_winner {
                    MatchPerformance::WIN
                } else if j == index_winner {
                    MatchPerformance::LOSS
                } else {
                    MatchPerformance::DRAW
                };
                if let Some(slot) = buckets.get_mut(usize::from(opp_ci.bits())) {
                    *slot += perf;
                }
            }
        }
    }

    buckets
}

fn identities_to_btree(buckets: &[MatchPerformance; 32]) -> BTreeMap<ColorIdentity, MatchPerformance> {
    ColorIdentity::IDENTITIES
        .into_iter()
        .zip(buckets.iter().copied())
        .filter(|(_, perf)| perf.played() > 0)
        .collect()
}

fn identities_to_color_btree(buckets: &[MatchPerformance; 32]) -> BTreeMap<MtgColor, MatchPerformance> {
    let mut color_buckets = [MatchPerformance::default(); 5];

    for (identity, &perf) in ColorIdentity::IDENTITIES.into_iter().zip(buckets.iter()) {
        if perf.played() == 0 {
            continue;
        }
        for (&color, slot) in MtgColor::VARIANTS.iter().zip(color_buckets.iter_mut()) {
            if identity.has_color(color) {
                *slot += perf;
            }
        }
    }

    MtgColor::VARIANTS
        .iter()
        .copied()
        .zip(color_buckets)
        .filter(|(_, perf)| perf.played() > 0)
        .collect()
}
