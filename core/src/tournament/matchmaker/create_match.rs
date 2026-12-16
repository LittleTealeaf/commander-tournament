use ordered_float::NotNan;

use crate::{
    config::matchmaker::MatchmakerConfig,
    error::TournamentError,
    game::{POD_SIZE, matchup::Matchup, record::GameRecord},
    player::{LazyRegisteredPlayer, PlayerId, RegisteredPlayer},
    tournament::{Tournament, matchmaker::reorder::reorder_players},
    utils::PlayerIdMap,
};

#[derive(Debug, Clone, Copy)]
struct Candidate<'a> {
    played: u32,
    entry: RegisteredPlayer<'a>,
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
    let mut candidates = build_candidates(tourn, &player, config, player_filter)?;

    let mut elo_sum = player.stats().elo();
    let mut count = 1u32;
    let mut game_players = [player; POD_SIZE];

    let mut count_unranked = usize::from(player.stats().is_unranked());
    let mut count_precon = usize::from(player.info().is_precon());
    let max_unranked = config.max_unranked * count_unranked * usize::from(config.strict_calibrate);

    let [_, remaining_slots @ ..] = &mut game_players;
    for slot in remaining_slots {
        let avg_elo = elo_sum / f64::from(count);

        let candidate = next_candidate(
            &candidates,
            avg_elo,
            count_unranked >= max_unranked,
            count_precon >= config.max_precon,
            config.repeat_penalty,
        )?;

        *slot = candidate.entry;

        if count + 1 < U32_POD_SIZE {
            candidates.remove(candidate.entry.id());
            record_played_games(tourn.games(), &mut candidates, candidate.entry.id());
            elo_sum += candidate.entry.stats().elo();
            count += 1;
            let is_precon = candidate.entry.info().is_precon();
            count_precon += usize::from(is_precon);
            count_unranked += usize::from(!is_precon && candidate.entry.stats().is_unranked());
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
) -> Result<PlayerIdMap<Candidate<'a>>, TournamentError> {
    let target_id = player.id();
    let elo = player.stats().elo();

    let mut pool = Vec::with_capacity(config.min_pool_size);
    let mut outliers = Vec::new();

    let valid_players = tourn
        .lazy_registered_players()
        .filter(|player| {
            player.id() != target_id
                && !player.info().is_archived()
                && player_filter.is_none_or(|filter| filter(*player))
        })
        .map(RegisteredPlayer::from);

    for entry in valid_players {
        if (entry.stats().elo() - elo).abs() <= config.elo_range {
            pool.push(entry);
        } else if pool.len() < config.min_pool_size {
            outliers.push(entry);
        }
    }

    let needed = config.min_pool_size.saturating_sub(pool.len());
    if needed > 0 && !outliers.is_empty() {
        let nth = needed.min(outliers.len()).saturating_sub(1);
        outliers.select_nth_unstable_by_key(nth, |entry| {
            (NotNan::new((entry.stats().elo() - elo).abs()).ok(), entry.id())
        });
        pool.extend(outliers.into_iter().take(needed));
    }

    if pool.len() < POD_SIZE - 1 {
        return Err(TournamentError::NotEnoughPlayers);
    }

    let max_id = pool.iter().map(|entry| entry.id().0 as usize).max().unwrap_or(0);
    let mut candidates = PlayerIdMap::new(max_id, pool.len());
    candidates.extend(
        pool.into_iter()
            .map(|entry| (entry.id(), Candidate { played: 0, entry })),
    );

    record_played_games(tourn.games(), &mut candidates, target_id);
    Ok(candidates)
}

fn next_candidate<'a>(
    candidates: &PlayerIdMap<Candidate<'a>>,
    avg_elo: f64,
    deprioritize_unranked: bool,
    deprioritize_precon: bool,
    repeat_penalty: f64,
) -> Result<Candidate<'a>, TournamentError> {
    candidates
        .iter()
        .filter_map(|(id, &cand)| {
            let stats = cand.entry.stats();
            let elo_diff = (stats.elo() - avg_elo).abs();
            let penalty = f64::from(cand.played) * repeat_penalty;
            let score = NotNan::new(elo_diff + penalty).ok()?;

            let key = (
                deprioritize_unranked && stats.is_unranked(),
                deprioritize_precon && cand.entry.info().is_precon(),
                score,
                id,
            );

            Some((key, cand))
        })
        .min_by_key(|&(key, _)| key)
        .map(|(_, cand)| cand)
        .ok_or(TournamentError::NotEnoughPlayers)
}

fn record_played_games(games: &[GameRecord], candidates: &mut PlayerIdMap<Candidate<'_>>, picked: PlayerId) {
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
                && let Some(cand) = candidates.get_mut(id)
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
    fn errors_when_not_enough_players() {
        let mut tourn = Tournament::new();
        let [id_a, _, _] = tourn.register_debug_players().unwrap();
        let err = tourn.matchmaker().create_match(id_a).unwrap_err();
        assert!(
            matches!(err, TournamentError::NotEnoughPlayers),
            "expected NotEnoughPlayers, got {err:?}"
        );
    }

    #[test]
    fn applies_repeat_penalty_for_shared_games() {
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

        tourn
            .record_entry(GameEntry::new([id_d, id_d, id_d, id_d], id_d).unwrap())
            .unwrap();
        tourn
            .record_entry(GameEntry::new([id_e, id_e, id_e, id_e], id_e).unwrap())
            .unwrap();
        tourn
            .record_entry(GameEntry::new([id_a, id_b, id_b, id_c], id_a).unwrap())
            .unwrap();

        let ids = tourn.matchmaker().create_match(id_a).unwrap().ids();
        assert!(ids.contains(&id_a), "pod should include target player");
        assert!(ids.contains(&id_d), "pod should include fresh player d");
        assert!(ids.contains(&id_e), "pod should include fresh player e");
        assert!(
            ids.contains(&id_c),
            "pod should prefer 1-repeat player c over 2-repeat player b"
        );
        assert!(
            !ids.contains(&id_b),
            "pod should exclude higher-penalty 2-repeat player b"
        );
    }
}
