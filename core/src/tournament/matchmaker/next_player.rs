use crate::{
    game::next_mode::NextPlayerMode,
    player::{LazyRegisteredPlayer, PlayerId},
    tournament::Tournament,
    utils::{DeterministicHasher, FastSet},
};

pub(super) fn next_player<'a>(
    tourn: &'a Tournament,
    mode: NextPlayerMode,
    player_filter: Option<&dyn Fn(LazyRegisteredPlayer<'a>) -> bool>,
) -> Option<PlayerId> {
    match mode {
        NextPlayerMode::Default => {
            if let Some((id, games)) = min_games_filtered(tourn, player_filter)
                && games < tourn.game_config().calibration_games
            {
                Some(id)
            } else {
                longest_break_filtered(tourn, player_filter)
            }
        }
        NextPlayerMode::LeastGames => min_games_filtered(tourn, player_filter).map(|(id, _)| id),
        NextPlayerMode::LongestBreak => longest_break_filtered(tourn, player_filter),
    }
}

pub(super) fn next_from_pool<'a>(
    tourn: &'a Tournament,
    mode: NextPlayerMode,
    pool: &[PlayerId],
    player_filter: Option<&dyn Fn(LazyRegisteredPlayer<'a>) -> bool>,
) -> Option<PlayerId> {
    match mode {
        NextPlayerMode::Default => {
            if let Some((id, games)) = min_games_from_pool(tourn, pool, player_filter)
                && games < tourn.game_config().calibration_games
            {
                Some(id)
            } else {
                longest_break_from_pool(tourn, pool, player_filter)
            }
        }
        NextPlayerMode::LeastGames => min_games_from_pool(tourn, pool, player_filter).map(|(id, _)| id),
        NextPlayerMode::LongestBreak => longest_break_from_pool(tourn, pool, player_filter),
    }
}

fn is_eligible<'a>(
    player: LazyRegisteredPlayer<'a>,
    player_filter: Option<&dyn Fn(LazyRegisteredPlayer<'a>) -> bool>,
) -> bool {
    !player.info().is_archived()
        && !player.info().is_precon()
        && player_filter.is_none_or(|filter| filter(player))
}

fn min_games_filtered<'a>(
    tourn: &'a Tournament,
    player_filter: Option<&dyn Fn(LazyRegisteredPlayer<'a>) -> bool>,
) -> Option<(PlayerId, u32)> {
    let (games, id) = tourn
        .lazy_registered_players()
        .filter(|&p| is_eligible(p, player_filter))
        .map(|p| (p.stats().games(), p.id()))
        .min()?;
    Some((id, games))
}

const DENSE_POOL_ID_LIMIT: usize = 4096;

fn longest_break_filtered<'a>(
    tourn: &'a Tournament,
    player_filter: Option<&dyn Fn(LazyRegisteredPlayer<'a>) -> bool>,
) -> Option<PlayerId> {
    let max_id = tourn.players().keys().next_back().map_or(0, |id| id.0 as usize);
    if max_id < DENSE_POOL_ID_LIMIT {
        let mut present = vec![false; max_id + 1];
        let mut remaining = 0_usize;
        for player in tourn.lazy_registered_players() {
            if is_eligible(player, player_filter)
                && let Some(slot) = present.get_mut(player.id().0 as usize)
                && !*slot
            {
                *slot = true;
                remaining += 1;
            }
        }
        longest_break_dense(tourn, &mut present, remaining)
    } else {
        let mut pool = FastSet::with_capacity_and_hasher(tourn.players().len(), DeterministicHasher);
        for player in tourn.lazy_registered_players() {
            if is_eligible(player, player_filter) {
                pool.insert(player.id());
            }
        }
        longest_break_set(tourn, pool)
    }
}

fn matches_pool_filter<'a>(
    tourn: &'a Tournament,
    id: PlayerId,
    filter: &dyn Fn(LazyRegisteredPlayer<'a>) -> bool,
) -> bool {
    tourn
        .get_player_info(&id)
        .is_some_and(|info| filter(LazyRegisteredPlayer::new(id, info, tourn)))
}

fn min_games_from_pool<'a>(
    tourn: &'a Tournament,
    pool: &[PlayerId],
    player_filter: Option<&dyn Fn(LazyRegisteredPlayer<'a>) -> bool>,
) -> Option<(PlayerId, u32)> {
    let (games, id) = if let Some(filter) = player_filter {
        pool.iter()
            .copied()
            .filter(|&id| matches_pool_filter(tourn, id, filter))
            .map(|id| (tourn.get_player_or_default_stats(id).games(), id))
            .min()?
    } else {
        pool.iter()
            .copied()
            .map(|id| (tourn.get_player_or_default_stats(id).games(), id))
            .min()?
    };
    Some((id, games))
}

fn longest_break_from_pool<'a>(
    tourn: &'a Tournament,
    pool: &[PlayerId],
    player_filter: Option<&dyn Fn(LazyRegisteredPlayer<'a>) -> bool>,
) -> Option<PlayerId> {
    if player_filter.is_none() {
        if pool.is_empty() {
            return None;
        }
        if let &[only] = pool {
            return Some(only);
        }
    }

    let max_id = pool.iter().map(|id| id.0 as usize).max().unwrap_or(0);
    if max_id < DENSE_POOL_ID_LIMIT {
        let mut present = vec![false; max_id + 1];
        let mut remaining = 0_usize;
        if let Some(filter) = player_filter {
            for &id in pool {
                if matches_pool_filter(tourn, id, filter)
                    && let Some(slot) = present.get_mut(id.0 as usize)
                    && !*slot
                {
                    *slot = true;
                    remaining += 1;
                }
            }
        } else {
            for &id in pool {
                if let Some(slot) = present.get_mut(id.0 as usize)
                    && !*slot
                {
                    *slot = true;
                    remaining += 1;
                }
            }
        }
        longest_break_dense(tourn, &mut present, remaining)
    } else {
        let mut set = FastSet::with_capacity_and_hasher(pool.len(), DeterministicHasher);
        if let Some(filter) = player_filter {
            for &id in pool {
                if matches_pool_filter(tourn, id, filter) {
                    set.insert(id);
                }
            }
        } else {
            set.extend(pool.iter().copied());
        }
        longest_break_set(tourn, set)
    }
}

fn first_present(present: &[bool]) -> Option<PlayerId> {
    present
        .iter()
        .position(|&b| b)
        .and_then(|i| u32::try_from(i).ok())
        .map(PlayerId)
}

fn longest_break_dense(tourn: &Tournament, present: &mut [bool], mut remaining: usize) -> Option<PlayerId> {
    if remaining <= 1 {
        return first_present(present);
    }

    for game in tourn.games().iter().rev() {
        for player in game.players() {
            if let Some(slot) = present.get_mut(player.id().0 as usize)
                && *slot
            {
                *slot = false;
                remaining -= 1;
                if remaining <= 1 {
                    return first_present(present);
                }
            }
        }
    }

    first_present(present)
}

fn longest_break_set(tourn: &Tournament, mut pool: FastSet<PlayerId>) -> Option<PlayerId> {
    if pool.len() <= 1 {
        return pool.into_iter().next();
    }

    for game in tourn.games().iter().rev() {
        for player in game.players() {
            if pool.remove(&player.id()) && pool.len() <= 1 {
                return pool.into_iter().next();
            }
        }
    }

    pool.into_iter().min()
}

#[cfg(test)]
mod tests {
    use crate::game::entry::GameEntry;

    use super::*;

    #[test]
    fn longest_break_empty_single_and_duplicate_pools() {
        let mut tourn = Tournament::new();
        let [a, b, c, d] = tourn.register_debug_players().unwrap();

        assert_eq!(
            longest_break_from_pool(&tourn, &[], None),
            None,
            "empty pool returns None"
        );
        assert_eq!(
            longest_break_from_pool(&tourn, &[b], None),
            Some(b),
            "single player pool returns that player"
        );
        assert_eq!(
            longest_break_from_pool(&tourn, &[c, c], None),
            Some(c),
            "duplicate single player returns that player"
        );

        let entry = GameEntry::new([a, b, c, d], a).unwrap();
        tourn.record_entry(entry).unwrap();
        assert_eq!(
            longest_break_from_pool(&tourn, &[a, b, c, d], None),
            Some(d),
            "last seat in single game has longest break"
        );
        assert_eq!(
            longest_break_filtered(&tourn, None),
            Some(d),
            "filtered longest break selects last seat in single game"
        );
    }

    #[test]
    fn longest_break_sparse_high_ids() {
        let mut tourn = Tournament::new();
        let [a, b, c, d] = tourn.register_debug_players().unwrap();
        let entry = GameEntry::new([a, b, c, d], a).unwrap();
        tourn.record_entry(entry).unwrap();

        let base = u32::try_from(DENSE_POOL_ID_LIMIT).unwrap();
        let high_a = PlayerId(base + 10);
        let high_b = PlayerId(base + 20);
        let pool = [a, b, high_b, high_a];

        assert_eq!(
            longest_break_from_pool(&tourn, &pool, None),
            Some(high_a),
            "sparse fallback returns minimum unplayed PlayerId"
        );
    }
}
