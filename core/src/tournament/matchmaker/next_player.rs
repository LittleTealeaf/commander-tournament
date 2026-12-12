use crate::{
    game::next_mode::NextPlayerMode,
    player::{LazyRegisteredPlayer, PlayerId},
    tournament::Tournament,
    utils::{FastSet, Filter},
};

pub(super) fn next_player<'a, F>(tourn: &'a Tournament, mode: NextPlayerMode, filter: &F) -> Option<PlayerId>
where
    F: Filter<LazyRegisteredPlayer<'a>>,
{
    let filtered = tourn.lazy_registered_players().filter_map(move |player| {
        let id = player.id();
        (!player.info().is_archived() && !player.info().is_precon() && filter.matches(player)).then_some(id)
    });

    select_next(tourn, mode, filtered.collect())
}
//
// pub(super) fn next_player<'a>(
//     tourn: &'a Tournament,
//     mode: NextPlayerMode,
//     player_filter: Option<&dyn Fn(LazyRegisteredPlayer<'a>) -> bool>,
// ) -> Option<PlayerId> {
//     let filtered = tourn.lazy_registered_players().filter_map(|player| {
//         let id = player.id();
//         is_eligible(player, player_filter).then_some(id)
//     });
//
//     select_next(tourn, mode, filtered.collect())
// }

pub(super) fn next_from_pool<'a>(
    tourn: &'a Tournament,
    mode: NextPlayerMode,
    pool: &[PlayerId],
    player_filter: Option<&dyn Fn(LazyRegisteredPlayer<'a>) -> bool>,
) -> Option<PlayerId> {
    select_next(
        tourn,
        mode,
        pool.iter()
            .copied()
            .filter(move |&id| {
                player_filter.is_none_or(|f| tourn.get_lazy_registered_player(id).is_some_and(f))
            })
            .collect(),
    )
}

fn select_next(tourn: &Tournament, mode: NextPlayerMode, candidates: FastSet<PlayerId>) -> Option<PlayerId> {
    match mode {
        NextPlayerMode::Default => {
            if let Some((games, id)) = min_games(tourn, &candidates)
                && games < tourn.game_config().calibration_games
            {
                Some(id)
            } else {
                longest_break_set(tourn, candidates)
            }
        }
        NextPlayerMode::LongestBreak => longest_break_set(tourn, candidates),
        NextPlayerMode::LeastGames => min_games(tourn, &candidates).map(|(_, id)| id),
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

fn min_games(tourn: &Tournament, candidates: &FastSet<PlayerId>) -> Option<(u32, PlayerId)> {
    candidates
        .iter()
        .map(|&id| {
            let stats = tourn.get_player_or_default_stats(id);
            (stats.games(), id)
        })
        .min()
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

//----------------------------------
//
// fn min_games_filtered<'a>(
//     tourn: &'a Tournament,
//     player_filter: Option<&dyn Fn(LazyRegisteredPlayer<'a>) -> bool>,
// ) -> Option<(PlayerId, u32)> {
//     let (games, id) = tourn
//         .lazy_registered_players()
//         .filter(|&p| is_eligible(p, player_filter))
//         .map(|p| (p.stats().games(), p.id()))
//         .min()?;
//     Some((id, games))
// }
//
// fn longest_break_filtered<'a>(
//     tourn: &'a Tournament,
//     player_filter: Option<&dyn Fn(LazyRegisteredPlayer<'a>) -> bool>,
// ) -> Option<PlayerId> {
//     let mut pool = FastSet::with_capacity_and_hasher(tourn.players().len(), DeterministicHasher);
//     for player in tourn.lazy_registered_players() {
//         if is_eligible(player, player_filter) {
//             pool.insert(player.id());
//         }
//     }
//     longest_break_set(tourn, pool)
// }
//
// fn matches_pool_filter<'a>(
//     tourn: &'a Tournament,
//     id: PlayerId,
//     filter: &dyn Fn(LazyRegisteredPlayer<'a>) -> bool,
// ) -> bool {
//     tourn
//         .get_player_info(&id)
//         .is_some_and(|info| filter(LazyRegisteredPlayer::new(id, info, tourn)))
// }
//
// fn min_games_from_pool<'a>(
//     tourn: &'a Tournament,
//     pool: &[PlayerId],
//     player_filter: Option<&dyn Fn(LazyRegisteredPlayer<'a>) -> bool>,
// ) -> Option<(PlayerId, u32)> {
//     let (games, id) = if let Some(filter) = player_filter {
//         pool.iter()
//             .copied()
//             .filter(|&id| matches_pool_filter(tourn, id, filter))
//             .map(|id| (tourn.get_player_or_default_stats(id).games(), id))
//             .min()?
//     } else {
//         pool.iter()
//             .copied()
//             .map(|id| (tourn.get_player_or_default_stats(id).games(), id))
//             .min()?
//     };
//     Some((id, games))
// }
//
// fn longest_break_from_pool<'a>(
//     tourn: &'a Tournament,
//     pool: &[PlayerId],
//     player_filter: Option<&dyn Fn(LazyRegisteredPlayer<'a>) -> bool>,
// ) -> Option<PlayerId> {
//     let mut set = FastSet::with_capacity_and_hasher(pool.len(), DeterministicHasher);
//     if let Some(filter) = player_filter {
//         for &id in pool {
//             if matches_pool_filter(tourn, id, filter) {
//                 set.insert(id);
//             }
//         }
//     } else {
//         set.extend(pool.iter().copied());
//     }
//     longest_break_set(tourn, set)
// }
