use ordered_float::NotNan;

use crate::{
    config::matchmaker::MatchmakerConfig,
    error::TournamentError,
    game::{POD_SIZE, matchup::Matchup, record::GameRecord},
    player::{LazyRegisteredPlayer, PlayerId, RegisteredPlayer},
    tournament::{Tournament, matchmaker::reorder::reorder_players},
    utils::{DeterministicHasher, FastMap},
};

const DENSE_POOL_ID_LIMIT: usize = 4096;

#[derive(Debug, Clone, Copy)]
struct Candidate<'a> {
    played: u32,
    elo: f64,
    is_unranked: bool,
    is_precon: bool,
    entry: RegisteredPlayer<'a>,
}

enum PoolIndex {
    Dense(Vec<u32>),
    Sparse(FastMap<PlayerId, usize>),
}

impl PoolIndex {
    fn new(candidates: &[Candidate<'_>]) -> Self {
        let max_id = candidates
            .iter()
            .map(|c| c.entry.id().0 as usize)
            .max()
            .unwrap_or(0);
        if max_id < DENSE_POOL_ID_LIMIT {
            let mut indices = vec![u32::MAX; max_id + 1];
            for (idx, c) in candidates.iter().enumerate() {
                if let Some(slot) = indices.get_mut(c.entry.id().0 as usize)
                    && let Ok(idx_u32) = u32::try_from(idx)
                {
                    *slot = idx_u32;
                }
            }
            Self::Dense(indices)
        } else {
            let mut map = FastMap::with_capacity_and_hasher(candidates.len(), DeterministicHasher);
            for (idx, c) in candidates.iter().enumerate() {
                map.insert(c.entry.id(), idx);
            }
            Self::Sparse(map)
        }
    }

    #[inline]
    fn get(&self, id: PlayerId) -> Option<usize> {
        match self {
            Self::Dense(indices) => indices
                .get(id.0 as usize)
                .copied()
                .filter(|&idx| idx != u32::MAX)
                .map(|idx| idx as usize),
            Self::Sparse(map) => map.get(&id).copied(),
        }
    }

    #[inline]
    fn swap_remove(&mut self, removed_id: PlayerId, swapped_into: Option<(PlayerId, usize)>) {
        match self {
            Self::Dense(indices) => {
                if let Some(slot) = indices.get_mut(removed_id.0 as usize) {
                    *slot = u32::MAX;
                }
                if let Some((moved_id, new_idx)) = swapped_into
                    && let Some(slot) = indices.get_mut(moved_id.0 as usize)
                    && let Ok(idx_u32) = u32::try_from(new_idx)
                {
                    *slot = idx_u32;
                }
            }
            Self::Sparse(map) => {
                map.remove(&removed_id);
                if let Some((moved_id, new_idx)) = swapped_into {
                    map.insert(moved_id, new_idx);
                }
            }
        }
    }
}

pub(super) fn create_match<'a>(
    tourn: &'a Tournament,
    id: PlayerId,
    config: &MatchmakerConfig,
    player_filter: Option<&dyn Fn(LazyRegisteredPlayer<'a>) -> bool>,
) -> Result<Matchup, TournamentError> {
    #[allow(clippy::cast_possible_truncation, reason = "POD_SIZE is always small")]
    const U32_POD_SIZE: u32 = POD_SIZE as u32;

    let player = tourn.require_registered_player(id)?;
    let mut candidates = build_candidates(tourn, &player, config, player_filter);
    if candidates.len() < POD_SIZE - 1 {
        return Err(TournamentError::NotEnoughPlayers);
    }

    let mut pool_index = PoolIndex::new(&candidates);
    record_played_games(tourn.games(), &mut candidates, &pool_index, player.id());

    let mut elo_sum = player.stats().elo();
    let mut count = 1u32;
    let mut game_players = [player; POD_SIZE];

    let mut count_unranked = usize::from(player.stats().is_unranked());
    let mut count_precon = usize::from(player.info().is_precon());
    let max_unranked = config.max_unranked * count_unranked * usize::from(config.strict_calibrate);

    let [_, remaining_slots @ ..] = &mut game_players;
    for slot in remaining_slots {
        let avg_elo = elo_sum / f64::from(count);

        let best_idx = next_candidate_idx(
            &candidates,
            avg_elo,
            count_unranked >= max_unranked,
            count_precon >= config.max_precon,
            config.repeat_penalty,
        )?;

        let chosen = candidates.swap_remove(best_idx);
        *slot = chosen.entry;

        if count + 1 < U32_POD_SIZE {
            pool_index.swap_remove(
                chosen.entry.id(),
                candidates.get(best_idx).map(|c| (c.entry.id(), best_idx)),
            );
            record_played_games(tourn.games(), &mut candidates, &pool_index, chosen.entry.id());
            elo_sum += chosen.elo;
            count += 1;
            count_precon += usize::from(chosen.is_precon);
            count_unranked += usize::from(!chosen.is_precon && chosen.is_unranked);
        }
    }

    let ordered_players = if config.reorder_players {
        reorder_players(game_players)
    } else {
        game_players
    };

    Ok(tourn.create_match_from_registered(ordered_players))
}

fn build_candidates<'a>(
    tourn: &'a Tournament,
    player: &RegisteredPlayer<'a>,
    config: &MatchmakerConfig,
    player_filter: Option<&dyn Fn(LazyRegisteredPlayer<'a>) -> bool>,
) -> Vec<Candidate<'a>> {
    let target_id = player.id();
    let elo = player.stats().elo();

    let mut candidates = Vec::with_capacity(config.min_pool_size);
    let mut outliers = Vec::new();

    for lazy in tourn.lazy_registered_players() {
        if lazy.id() == target_id
            || lazy.info().is_archived()
            || !player_filter.is_none_or(|filter| filter(lazy))
        {
            continue;
        }

        let entry = RegisteredPlayer::from(lazy);
        let stats = entry.stats();
        let cand_elo = stats.elo();
        let candidate = Candidate {
            played: 0,
            elo: cand_elo,
            is_unranked: stats.is_unranked(),
            is_precon: entry.info().is_precon(),
            entry,
        };

        let diff = (cand_elo - elo).abs();
        if diff <= config.elo_range {
            candidates.push(candidate);
        } else if candidates.len() < config.min_pool_size {
            outliers.push(((NotNan::new(diff).ok(), entry.id()), candidate));
        }
    }

    let needed = config.min_pool_size.saturating_sub(candidates.len());
    if needed > 0 && !outliers.is_empty() {
        if outliers.len() > needed {
            outliers.select_nth_unstable_by_key(needed - 1, |&(key, _)| key);
            outliers.truncate(needed);
        }
        candidates.extend(outliers.into_iter().map(|(_, candidate)| candidate));
    }

    candidates
}

#[allow(clippy::cast_lossless, reason = "accuracy not needed")]
fn next_candidate_idx(
    candidates: &[Candidate<'_>],
    avg_elo: f64,
    deprioritize_unranked: bool,
    deprioritize_precon: bool,
    repeat_penalty: f64,
) -> Result<usize, TournamentError> {
    candidates
        .iter()
        .enumerate()
        .filter_map(|(idx, cand)| {
            let elo_diff = (cand.elo - avg_elo).abs();
            let penalty = cand.played as f64 * repeat_penalty;
            let score = NotNan::new(elo_diff + penalty).ok()?;

            let key = (
                deprioritize_unranked && cand.is_unranked,
                deprioritize_precon && cand.is_precon,
                score,
                cand.entry.id(),
            );

            Some((key, idx))
        })
        .min_by(|(a, _), (b, _)| a.cmp(b))
        .map(|(_, idx)| idx)
        .ok_or(TournamentError::NotEnoughPlayers)
}

fn record_played_games(
    games: &[GameRecord],
    candidates: &mut [Candidate<'_>],
    pool_index: &PoolIndex,
    picked: PlayerId,
) {
    for game in games {
        let players = game.players();
        let occurrences = players.iter().filter(|p| p.id() == picked).count();
        if occurrences == 0 {
            continue;
        }

        #[allow(clippy::cast_possible_truncation, reason = "POD_SIZE is small")]
        let occurrences = occurrences as u32;

        for player in players {
            let id = player.id();
            if id != picked
                && let Some(idx) = pool_index.get(id)
                && let Some(cand) = candidates.get_mut(idx)
            {
                cand.played += occurrences;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{config::game::GameConfig, game::entry::GameEntry};

    use super::*;

    #[test]
    fn create_match_errors_when_not_enough_players() {
        let mut tourn = Tournament::new();
        let [id_a, _id_b, _id_c] = tourn.register_debug_players().unwrap();
        let err = tourn.matchmaker().create_match(id_a).unwrap_err();
        assert!(
            matches!(err, TournamentError::NotEnoughPlayers),
            "should fail with NotEnoughPlayers when fewer than POD_SIZE players exist: {err:?}"
        );
    }

    #[test]
    fn create_match_applies_repeat_penalty_and_duplicate_pod_counts() {
        let mut tourn = Tournament::new()
            .with_game_config(GameConfig {
                calibration_games: 0,
                initial_k: 0.0,
                base_k: 0.0,
                initial_elo: 1500.0,
                momentum_k: 0.0,
                momentum_alpha: 0.0,
                ..Default::default()
            })
            .unwrap()
            .with_matchmaker_config(MatchmakerConfig {
                elo_range: 100.0,
                min_pool_size: 5,
                repeat_penalty: 20.0,
                reorder_players: false,
                ..Default::default()
            });

        let [id_a, id_b, id_c, id_d, id_e] = tourn.register_debug_players().unwrap();

        // Play solo mirror games for d and e so all players exit calibration (is_unranked = false) at 1500 Elo.
        tourn
            .record_entry(GameEntry::new([id_d, id_d, id_d, id_d], id_d).unwrap())
            .unwrap();
        tourn
            .record_entry(GameEntry::new([id_e, id_e, id_e, id_e], id_e).unwrap())
            .unwrap();
        tourn
            .record_entry(GameEntry::new([id_a, id_b, id_b, id_c], id_a).unwrap())
            .unwrap();

        let matchup = tourn.matchmaker().create_match(id_a).unwrap();
        let ids = matchup.ids();
        assert!(ids.contains(&id_a), "target player must be included");
        assert!(ids.contains(&id_d), "fresh player d must be preferred");
        assert!(ids.contains(&id_e), "fresh player e must be preferred");
        assert!(
            ids.contains(&id_c),
            "1-repeat player c must be preferred over 2-repeat player b"
        );
        assert!(
            !ids.contains(&id_b),
            "2-repeat player b should be excluded when 3 lower-penalty players exist"
        );
    }

    #[test]
    fn pool_index_dense_and_sparse_swap_remove() {
        let mut tourn = Tournament::new();
        let [id_a, id_b, id_c] = tourn.register_debug_players().unwrap();
        let make_cand = |id: PlayerId| Candidate {
            played: 0,
            elo: 1500.0,
            is_unranked: true,
            is_precon: false,
            entry: RegisteredPlayer::new(id, tourn.get_player_info(&id_a).unwrap(), tourn.default_stats()),
        };

        let mut cands = vec![make_cand(id_a), make_cand(id_b), make_cand(id_c)];
        let mut dense = PoolIndex::new(&cands);
        assert!(
            matches!(dense, PoolIndex::Dense(_)),
            "small IDs should use dense index"
        );
        assert_eq!(dense.get(id_b), Some(1), "dense lookup before removal");
        cands.swap_remove(0);
        dense.swap_remove(id_a, cands.first().map(|c| (c.entry.id(), 0)));
        assert_eq!(dense.get(id_a), None, "removed ID should return None");
        assert_eq!(dense.get(id_c), Some(0), "swapped ID should move to index 0");

        let base = u32::try_from(DENSE_POOL_ID_LIMIT).unwrap();
        let high_a = PlayerId(base + 1);
        let high_b = PlayerId(base + 2);
        let mut sparse_cands = vec![make_cand(high_a), make_cand(high_b)];
        let mut sparse = PoolIndex::new(&sparse_cands);
        assert!(
            matches!(sparse, PoolIndex::Sparse(_)),
            "high IDs should use sparse index"
        );
        assert_eq!(sparse.get(high_b), Some(1), "sparse lookup before removal");
        sparse_cands.swap_remove(0);
        sparse.swap_remove(high_a, sparse_cands.first().map(|c| (c.entry.id(), 0)));
        assert_eq!(sparse.get(high_a), None, "removed sparse ID should return None");
        assert_eq!(
            sparse.get(high_b),
            Some(0),
            "swapped sparse ID should move to index 0"
        );
    }
}
