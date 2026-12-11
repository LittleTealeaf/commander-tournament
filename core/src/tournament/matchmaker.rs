use core::cmp::Reverse;

use itertools::{Either, Itertools};
use ordered_float::NotNan;

use crate::{
    config::matchmaker::MatchmakerConfig,
    error::TournamentError,
    game::{POD_SIZE, matchup::Matchup},
    player::{PlayerId, RegisteredPlayer, stats::PlayerStats},
    tournament::{Tournament, analytics::Analytics},
    utils::FastMap,
};

#[derive(Debug, Clone, getset::WithSetters)]
pub struct Matchmaker<'a, F>
where
    F: Fn(&RegisteredPlayer<'_>) -> bool,
{
    tourn: &'a Tournament,
    player_filter: F,
    config: Option<MatchmakerConfig>,
}

impl Tournament {
    #[must_use]
    pub fn matchmaker(&self) -> Matchmaker<'_, impl Fn(&RegisteredPlayer<'_>) -> bool> {
        Matchmaker {
            tourn: self,
            config: None,
            player_filter: |player: &RegisteredPlayer<'_>| !player.info().is_archived(),
        }
    }
}

impl<'a, F> Matchmaker<'a, F>
where
    F: Fn(&RegisteredPlayer<'_>) -> bool,
{
    pub fn with_filter<F2>(self, filter: F2) -> Matchmaker<'a, impl Fn(&RegisteredPlayer<'_>) -> bool>
    where
        F2: Fn(&RegisteredPlayer<'_>) -> bool,
    {
        Matchmaker {
            tourn: self.tourn,
            config: self.config,
            player_filter: move |player| (self.player_filter)(player) && filter(player),
        }
    }

    pub fn with_config(self, config: MatchmakerConfig) -> Self {
        Self {
            config: Some(config),
            ..self
        }
    }

    pub fn create_match(&self, id: PlayerId) -> Result<Matchup, TournamentError> {
        // Get Player Info
        let player = self.tourn.require_registered_player(id)?;
        let config = self.config();

        let pool = self.build_pool(&player, config);
        let analytics = self.tourn.analytics().with_pool(|id| pool.contains_key(&id));
        let mut candidates = build_candidates(&analytics, &pool, player.id())?;

        let mut elo_sum = player.stats().elo();
        let mut count = 1u32;
        let mut game_players = [player; POD_SIZE];

        let mut count_unranked = usize::from(player.is_unranked());
        let mut count_precon = usize::from(player.info().is_precon());
        let max_unranked = config.max_unranked * count_unranked * usize::from(config.strict_calibrate);

        for (i, slot) in game_players.iter_mut().enumerate().skip(1) {
            let avg_elo = elo_sum / f64::from(count);

            let (id, picked) = next_player(
                &candidates,
                avg_elo,
                count_unranked >= max_unranked,
                count_precon >= config.max_precon,
                config.repeat_penalty,
            )?;

            *slot = *picked.entry;

            if i + 1 < POD_SIZE {
                record_picked_player(&analytics, &mut candidates, id);
                elo_sum += picked.entry.stats().elo();
                count += 1;
                let is_precon = picked.entry.info().is_precon();
                count_precon += usize::from(is_precon);
                count_unranked += usize::from(!is_precon && picked.entry.is_unranked());
            }
        }

        let player_ids = if config.reorder_players {
            reorder_players(game_players)
        } else {
            game_players.map(|p| p.id())
        };

        self.tourn.create_match(player_ids)
    }

    fn config(&self) -> &MatchmakerConfig {
        self.config
            .as_ref()
            .map_or_else(|| self.tourn.matchmaker_config(), |config| config)
    }

    fn build_pool(
        &self,
        player: &RegisteredPlayer<'_>,
        config: &MatchmakerConfig,
    ) -> FastMap<PlayerId, RegisteredPlayer<'_>> {
        let id = player.id();
        let elo = player.stats().elo();
        let valid_players = self
            .tourn
            .registered_players()
            .filter(|p| p.id() != id && (self.player_filter)(p));

        let (mut pool, mut outliers): (FastMap<_, _>, Vec<_>) = valid_players.partition_map(|entry| {
            if (entry.stats().elo() - elo).abs() <= config.elo_range {
                Either::Left((entry.id(), entry))
            } else {
                Either::Right(entry)
            }
        });

        let needed = config.min_pool_size.saturating_sub(pool.len());
        if needed > 0 && !outliers.is_empty() {
            let nth = needed.min(outliers.len()).saturating_sub(1);
            outliers
                .select_nth_unstable_by_key(nth, |entry| NotNan::new((entry.stats().elo() - elo).abs()).ok());
            for entry in outliers.into_iter().take(needed) {
                pool.insert(entry.id(), entry);
            }
        }
        pool
        // valid_players.partition_map(|entry| ((entry.stats().elo() - elo).abs() <= config.elo_range));

        // let (pool, mut outliers): (Vec<_>, Vec<_>) =
        //     valid_players.partition(|entry| (entry.stats().elo() - elo).abs() <= config.elo_range);
        //
        // let needed = config.min_pool_size.saturating_sub(pool.len());
        // if needed > 0 && !outliers.is_empty() {
        //     let nth = needed.min(outliers.len()).saturating_sub(1);
        // }
        //
        // pool.into_iter()
        //     .chain(outliers.into_iter().take(needed))
        //     .map(|player| (player.id(), player))
        //     .collect()
    }
}

#[derive(Debug, Clone, Copy)]
struct Candidate<'a> {
    played: u32,
    entry: &'a RegisteredPlayer<'a>,
}

fn build_candidates<'a, F>(
    analytics: &Analytics<F>,
    pool: &'a FastMap<PlayerId, RegisteredPlayer<'a>>,
    player: PlayerId,
) -> Result<FastMap<PlayerId, Candidate<'a>>, TournamentError>
where
    F: Fn(PlayerId) -> bool,
{
    let initial_perfs = analytics.player_performance_all_others(player)?;

    let candidates = pool
        .iter()
        .filter_map(|(id, entry)| {
            Some((
                *id,
                Candidate {
                    played: initial_perfs
                        .get(id)
                        .and_then(|perf| u32::try_from(perf.played()).ok())?,
                    entry,
                },
            ))
        })
        .collect();

    Ok(candidates)
}

#[allow(clippy::cast_lossless, reason = "accuracy not needed")]
fn next_player<'a>(
    candidates: &FastMap<PlayerId, Candidate<'a>>,
    avg_elo: f64,
    deprioritize_unranked: bool,
    deprioritize_precon: bool,
    repeat_penalty: f64,
) -> Result<(PlayerId, Candidate<'a>), TournamentError> {
    candidates
        .iter()
        .filter_map(|(&id, &cand)| {
            let elo_diff = (cand.entry.stats().elo() - avg_elo).abs();
            let penalty = cand.played as f64 * repeat_penalty;
            let score = NotNan::new(elo_diff + penalty).ok()?;

            let key = (
                deprioritize_unranked && cand.entry.is_unranked(),
                deprioritize_precon && cand.entry.info().is_precon(),
                score,
                id,
            );

            Some((key, id, cand))
        })
        .min_by_key(|&(key, _, _)| key)
        .map(|(_, id, cand)| (id, cand))
        .ok_or(TournamentError::NotEnoughPlayers)
}

fn record_picked_player<F>(
    analytics: &Analytics<F>,
    candidates: &mut FastMap<PlayerId, Candidate<'_>>,
    picked: PlayerId,
) where
    F: Fn(PlayerId) -> bool,
{
    candidates.remove(&picked);

    if let Ok(perfs) = analytics.player_performance(picked) {
        for (id, perf) in perfs {
            if let Ok(games) = u32::try_from(perf.played())
                && let Some(cand) = candidates.get_mut(&id)
            {
                cand.played += games;
            }
        }
    }
}

fn reorder_players(players: [RegisteredPlayer<'_>; POD_SIZE]) -> [PlayerId; POD_SIZE] {
    struct PlayerEntry<'a> {
        id: PlayerId,
        orig_idx: usize,
        stats: &'a PlayerStats,
    }

    struct BestPick {
        count: u32,
        active_idx: usize,
        orig_idx: usize,
        seat: usize,
    }

    let mut orig_idx = 0usize;
    let mut entries = players.map(|p| {
        let entry = PlayerEntry {
            id: p.id(),
            orig_idx,
            stats: p.stats(),
        };
        orig_idx += 1;
        entry
    });

    let mut seats = players.map(|p| p.id());
    let mut claimed = [false; POD_SIZE];

    for remaining in (1..=POD_SIZE).rev() {
        let Some(active) = entries.get_mut(..remaining) else {
            break;
        };
        let mut best: Option<BestPick> = None;

        for (active_idx, entry) in active.iter().enumerate() {
            for (seat, &count) in entry.stats.seats_played().iter().enumerate() {
                if claimed.get(seat).copied().unwrap_or(true) {
                    continue;
                }

                let candidate = BestPick {
                    count,
                    active_idx,
                    orig_idx: entry.orig_idx,
                    seat,
                };

                if best.as_ref().is_none_or(|current| {
                    (
                        candidate.count,
                        Reverse(candidate.orig_idx),
                        Reverse(candidate.seat),
                    ) > (current.count, Reverse(current.orig_idx), Reverse(current.seat))
                }) {
                    best = Some(candidate);
                }
            }
        }

        let Some(winner) = best else {
            break;
        };
        if let (Some(entry), Some(dest), Some(flag)) = (
            active.get(winner.active_idx),
            seats.get_mut(winner.seat),
            claimed.get_mut(winner.seat),
        ) {
            *dest = entry.id;
            *flag = true;
        }

        active.swap(winner.active_idx, remaining - 1);
    }

    seats
}
