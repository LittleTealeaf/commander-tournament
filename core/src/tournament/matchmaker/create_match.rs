use ordered_float::NotNan;

use crate::{
    config::matchmaker::MatchmakerConfig,
    error::TournamentError,
    game::{POD_SIZE, matchup::Matchup, record::GameRecord},
    player::{LazyRegisteredPlayer, PlayerId, RegisteredPlayer},
    tournament::{Tournament, matchmaker::reorder::reorder_players},
    utils::FastMap,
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
    let mut candidates = build_candidates(tourn, &player, config, player_filter);
    let mut ranked_candidates = candidates
        .iter()
        .filter(|(_, c)| !c.entry.stats().is_unranked())
        .count();
    let mut non_precon_candidates = candidates
        .iter()
        .filter(|(_, c)| !c.entry.info().is_precon())
        .count();

    let mut elo_sum = player.stats().elo();
    let mut count = 1u32;
    let mut game_players = [player; POD_SIZE];

    let mut count_unranked = usize::from(player.stats().is_unranked());
    let mut count_precon = usize::from(player.info().is_precon());
    let max_unranked = config.max_unranked * count_unranked * usize::from(config.strict_calibrate);

    let [_, remaining_slots @ ..] = &mut game_players;
    for (i, slot) in remaining_slots.iter_mut().enumerate() {
        let candidates_len = candidates.len();
        let deprioritize_unranked = count_unranked >= max_unranked && ranked_candidates < candidates_len;
        // if deprioritize_unranked
        //     && ranked_candidates >= POD_SIZE - i
        //     && should_trim_candidates(candidates_len, ranked_candidates, POD_SIZE - i)
        // {
        //     candidates.retain(|_, c| !c.entry.stats().is_unranked());
        // }
        let deprioritize_precon = count_precon >= config.max_precon && non_precon_candidates < candidates_len;
        if deprioritize_precon
            && non_precon_candidates >= POD_SIZE - i
            && should_trim_candidates(candidates_len, non_precon_candidates, POD_SIZE - i)
        {
            candidates.retain(|_, c| !c.entry.info().is_precon());
        }

        let avg_elo = elo_sum / f64::from(count);

        let candidate = next_candidate(
            &candidates,
            avg_elo,
            deprioritize_unranked,
            deprioritize_precon,
            config.repeat_penalty,
        )?;

        *slot = candidate.entry;

        if count + 1 < U32_POD_SIZE {
            candidates.remove(&candidate.entry.id());
            record_played_games(tourn.games(), &mut candidates, candidate.entry.id());
            elo_sum += candidate.entry.stats().elo();
            count += 1;
            let is_precon = candidate.entry.info().is_precon();
            let is_unranked = candidate.entry.stats().is_unranked();
            count_precon += usize::from(is_precon);
            count_unranked += usize::from(!is_precon && is_unranked);
            if !is_unranked {
                ranked_candidates -= 1;
            }
            if !is_precon {
                non_precon_candidates -= 1;
            }
        }
    }

    let game_players = if config.reorder_players {
        reorder_players(game_players)
    } else {
        game_players
    };

    Ok(tourn.create_match_players_from_registered(game_players))
}

fn build_candidates<'a>(
    tourn: &'a Tournament,
    player: &RegisteredPlayer<'a>,
    config: &MatchmakerConfig,
    player_filter: Option<&dyn Fn(LazyRegisteredPlayer<'a>) -> bool>,
) -> FastMap<PlayerId, Candidate<'a>> {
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

    let mut candidates = FastMap::from_iter(
        pool.into_iter()
            .map(|entry| (entry.id(), Candidate { played: 0, entry })),
    );

    record_played_games(tourn.games(), &mut candidates, target_id);
    candidates
}

#[allow(clippy::cast_lossless, reason = "accuracy not needed")]
fn next_candidate<'a>(
    candidates: &FastMap<PlayerId, Candidate<'a>>,
    avg_elo: f64,
    deprioritize_unranked: bool,
    deprioritize_precon: bool,
    repeat_penalty: f64,
) -> Result<Candidate<'a>, TournamentError> {
    candidates
        .iter()
        .filter_map(|(&id, &cand)| {
            let stats = cand.entry.stats();
            let elo_diff = (stats.elo() - avg_elo).abs();
            let penalty = cand.played as f64 * repeat_penalty;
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

fn record_played_games(
    games: &[GameRecord],
    candidates: &mut FastMap<PlayerId, Candidate<'_>>,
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
                && let Some(cand) = candidates.get_mut(&id)
            {
                cand.played += occurrences;
            }
        }
    }
}

const fn should_trim_candidates(total: usize, filtered: usize, left: usize) -> bool {
    //left * (total + total - left) > 2 * total + left * (filtered + filtered - left)
    // left * (2 * total / left + 2 * filtered - left)
    // left * (2 * (total / left + filtered) - left)
    total * left > total + filtered * left
}
