use crate::{
    game::next_mode::NextPlayerMode,
    player::{LazyRegisteredPlayer, PlayerId},
    tournament::Tournament,
    utils::PlayerIdSet,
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

fn longest_break_filtered<'a>(
    tourn: &'a Tournament,
    player_filter: Option<&dyn Fn(LazyRegisteredPlayer<'a>) -> bool>,
) -> Option<PlayerId> {
    let max_id = tourn.players().keys().next_back().map_or(0, |id| id.0 as usize);
    let mut pool = PlayerIdSet::new(max_id, tourn.players().len());
    pool.extend(
        tourn
            .lazy_registered_players()
            .filter(|&player| is_eligible(player, player_filter))
            .map(|player| player.id()),
    );
    longest_break(tourn, pool)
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
    if pool.is_empty() {
        return None;
    }
    if player_filter.is_none()
        && let &[only] = pool
    {
        return Some(only);
    }

    let max_id = pool.iter().map(|id| id.0 as usize).max().unwrap_or(0);
    let mut set = PlayerIdSet::new(max_id, pool.len());
    set.extend(
        pool.iter()
            .copied()
            .filter(|&id| player_filter.is_none_or(|filter| matches_pool_filter(tourn, id, filter))),
    );
    longest_break(tourn, set)
}

fn longest_break(tourn: &Tournament, mut pool: PlayerIdSet) -> Option<PlayerId> {
    if pool.len() <= 1 {
        return pool.min();
    }

    for game in tourn.games().iter().rev() {
        for player in game.players() {
            if pool.remove(player.id()) && pool.len() <= 1 {
                return pool.min();
            }
        }
    }

    pool.min()
}

#[cfg(test)]
mod tests {
    use crate::game::entry::GameEntry;

    use super::*;

    #[test]
    fn longest_break_empty_and_single_pools() {
        let mut tourn = Tournament::new();
        let [a, b, c, d] = tourn.register_debug_players().unwrap();

        assert_eq!(longest_break_from_pool(&tourn, &[], None), None);
        assert_eq!(longest_break_from_pool(&tourn, &[b], None), Some(b));
        assert_eq!(longest_break_from_pool(&tourn, &[c, c], None), Some(c));

        tourn
            .record_entry(GameEntry::new([a, b, c, d], a).unwrap())
            .unwrap();
        assert_eq!(longest_break_from_pool(&tourn, &[a, b, c, d], None), Some(d));
        assert_eq!(longest_break_filtered(&tourn, None), Some(d));
    }

    #[test]
    fn longest_break_sparse_high_ids() {
        let mut tourn = Tournament::new();
        let [a, b, c, d] = tourn.register_debug_players().unwrap();
        tourn
            .record_entry(GameEntry::new([a, b, c, d], a).unwrap())
            .unwrap();

        let high_a = PlayerId(10_000);
        let high_b = PlayerId(10_010);
        assert_eq!(
            longest_break_from_pool(&tourn, &[a, b, high_b, high_a], None),
            Some(high_a)
        );
    }

    #[test]
    fn longest_break_respects_filter() {
        let mut tourn = Tournament::new();
        let [a, b, c, d] = tourn.register_debug_players().unwrap();
        tourn
            .record_entry(GameEntry::new([a, b, c, d], a).unwrap())
            .unwrap();

        let exclude_d = |player: LazyRegisteredPlayer<'_>| player.id() != d;
        assert_eq!(longest_break_filtered(&tourn, Some(&exclude_d)), Some(c));
        assert_eq!(
            longest_break_from_pool(&tourn, &[a, b, c, d], Some(&exclude_d)),
            Some(c)
        );
    }
}
