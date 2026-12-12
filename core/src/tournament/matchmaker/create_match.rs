use ordered_float::NotNan;

use crate::{
    config::matchmaker::MatchmakerConfig,
    error::TournamentError,
    game::{POD_SIZE, matchup::Matchup, record::GameRecord},
    player::{LazyRegisteredPlayer, PlayerId, RegisteredPlayer},
    tournament::{
        Tournament,
        matchmaker::{
            pool::{Candidate, CandidatePool},
            reorder::reorder_players,
        },
    },
};

pub(super) fn create_match<'a>(
    tourn: &'a Tournament,
    id: PlayerId,
    config: &MatchmakerConfig,
    player_filter: Option<&dyn Fn(LazyRegisteredPlayer<'a>) -> bool>,
) -> Result<Matchup, TournamentError> {
    #[allow(clippy::cast_possible_truncation, reason = "POD_SIZE is always small")]
    const U32_POD_SIZE: u32 = POD_SIZE as u32;

    let player = tourn.require_registered_player(id)?;

    // 1. Gather eligible opponents within `elo_range` (or nearest outliers up to `min_pool_size`).
    let candidates = build_candidates(tourn, &player, config, player_filter);
    if candidates.len() < POD_SIZE - 1 {
        return Err(TournamentError::NotEnoughPlayers);
    }

    // 2. Index candidates for O(1) repeat-game tallying and count matches already played with seat 0.
    let mut pool = CandidatePool::from_candidates(candidates);
    record_played_games(tourn.games(), &mut pool, player.id());

    let mut elo_sum = player.stats().elo();
    let mut count = 1u32;
    let mut game_players = [player; POD_SIZE];

    let mut count_unranked = usize::from(player.stats().is_unranked());
    let mut count_precon = usize::from(player.info().is_precon());
    let max_unranked = config.max_unranked * count_unranked * usize::from(config.strict_calibrate);

    // 3. Greedily pick remaining seats, updating repeat counts after each pick except the last seat.
    let [_, remaining_slots @ ..] = &mut game_players;
    for slot in remaining_slots {
        let avg_elo = elo_sum / f64::from(count);

        let best_idx = next_candidate_idx(
            pool.as_slice(),
            avg_elo,
            count_unranked >= max_unranked,
            count_precon >= config.max_precon,
            config.repeat_penalty,
        )?;

        let chosen = pool.swap_remove(best_idx);
        *slot = chosen.entry;

        if count + 1 < U32_POD_SIZE {
            record_played_games(tourn.games(), &mut pool, chosen.entry.id());
            elo_sum += chosen.elo;
            count += 1;
            count_precon += usize::from(chosen.is_precon);
            count_unranked += usize::from(!chosen.is_precon && chosen.is_unranked);
        }
    }

    // 4. Optionally balance seat order and build the Matchup directly from the resolved players.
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

    let valid_players = tourn
        .lazy_registered_players()
        .filter(|player| {
            player.id() != target_id
                && !player.info().is_archived()
                && player_filter.is_none_or(|filter| filter(*player))
        })
        .map(RegisteredPlayer::from)
        .map(Candidate::new);

    for candidate in valid_players {
        let diff = (candidate.elo - elo).abs();
        if diff <= config.elo_range {
            candidates.push(candidate);
        } else if candidates.len() < config.min_pool_size {
            outliers.push(((NotNan::new(diff).ok(), candidate.entry.id()), candidate));
        }
    }

    let needed = config.min_pool_size.saturating_sub(candidates.len());
    if needed > 0 && !outliers.is_empty() {
        let nth = needed.min(outliers.len()).saturating_sub(1);
        outliers.select_nth_unstable_by_key(nth, |&(key, _)| key);

        // candidates is already sized up to min, so .extend() adds overhead cost
        for (_, candidate) in outliers.into_iter().take(needed) {
            candidates.push(candidate);
        }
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
        .filter_map(|(idx, candidate)| {
            let elo_diff = (candidate.elo - avg_elo).abs();
            let penalty = candidate.played as f64 * repeat_penalty;
            let score = NotNan::new(elo_diff + penalty).ok()?;

            let key = (
                deprioritize_unranked && candidate.is_unranked,
                deprioritize_precon && candidate.is_precon,
                score,
                candidate.entry.id(),
            );

            Some((key, idx))
        })
        .min_by_key(|&(key, _)| key)
        .map(|(_, idx)| idx)
        .ok_or(TournamentError::NotEnoughPlayers)
}

/// Adds how many times each remaining candidate in `pool` has shared a pod with `picked`.
fn record_played_games(games: &[GameRecord], pool: &mut CandidatePool<'_>, picked: PlayerId) {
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
                && let Some(candidate) = pool.get_mut(id)
            {
                candidate.played += occurrences;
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
}
