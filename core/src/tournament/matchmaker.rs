use core::cmp::Reverse;
use std::collections::HashMap;

use ordered_float::NotNan;

use crate::{
    analytics::winloss::MatchPerformance,
    config::matchmaker::MatchmakerConfig,
    error::TournamentError,
    game::{POD_SIZE, matchup::Matchup},
    player::PlayerId,
    tournament::{Tournament, analytics::Analytics},
};

use super::super::player::info::PlayerInfo;

#[derive(Debug, Clone, getset::WithSetters)]
pub struct Matchmaker<'a, F>
where
    F: Fn(PlayerId, &PlayerInfo) -> bool,
{
    tourn: &'a Tournament,
    player_filter: F,
    config: Option<MatchmakerConfig>,
}

impl Tournament {
    #[must_use]
    pub fn matchmaker(&self) -> Matchmaker<'_, impl Fn(PlayerId, &PlayerInfo) -> bool> {
        Matchmaker {
            tourn: self,
            player_filter: |_, info| !info.is_archived(),
            config: None,
        }
    }
}

impl<'a, F> Matchmaker<'a, F>
where
    F: Fn(PlayerId, &PlayerInfo) -> bool,
{
    pub fn with_filter<F2>(self, filter: F2) -> Matchmaker<'a, impl Fn(PlayerId, &PlayerInfo) -> bool>
    where
        F2: Fn(PlayerId, &PlayerInfo) -> bool,
    {
        Matchmaker {
            tourn: self.tourn,
            player_filter: move |id, info| (self.player_filter)(id, info) && filter(id, info),
            config: self.config,
        }
    }

    pub fn with_config(self, config: MatchmakerConfig) -> Self {
        Self {
            config: Some(config),
            ..self
        }
    }

    pub fn create_match(&self, player: PlayerId) -> Result<Matchup, TournamentError> {
        // Get Player Info
        let info = self.tourn.require_player_info(player)?;
        let stats = self.tourn.get_player_or_default_stats(player);
        let config = self.config();
        let game_config = self.tourn.game_config();

        let pool = self.build_pool(player, stats.elo(), config);
        let analytics = self.tourn.analytics().with_pool(|id| pool.contains_key(&id));
        let mut candidates = build_candidates(&analytics, &pool, player)?;

        let mut elo_sum = stats.elo();
        let mut count = 1u32;
        let mut game_players = [player; POD_SIZE];

        let is_unranked = stats.games() < game_config.calibration_games;
        let mut count_unranked = usize::from(is_unranked);
        let mut count_precon = usize::from(info.is_precon());
        let max_unranked = usize::from(!(is_unranked && config.strict_calibrate)) * config.max_unranked;

        for (i, slot) in game_players.iter_mut().enumerate().skip(1) {
            let avg_elo = elo_sum / f64::from(count);

            let (id, picked) = next_player(
                &candidates,
                avg_elo,
                count_unranked >= max_unranked,
                count_precon >= config.max_precon,
                config.repeat_penalty,
            )?;

            *slot = id;

            if i + 1 < POD_SIZE {
                record_picked_player(&analytics, &mut candidates, id);
                elo_sum += picked.entry.elo;
                count += 1;
                count_precon += usize::from(picked.entry.is_precon);
                count_unranked += usize::from(!picked.entry.is_precon && picked.entry.is_unranked);
            }
        }

        let game_players = if config.reorder_players {
            self.reorder_players(game_players)
        } else {
            game_players
        };

        self.tourn.create_match(game_players)
    }

    fn config(&self) -> &MatchmakerConfig {
        self.config
            .as_ref()
            .map_or_else(|| self.tourn.matchmaker_config(), |config| config)
    }

    fn build_pool(
        &self,
        player: PlayerId,
        target_elo: f64,
        config: &MatchmakerConfig,
    ) -> HashMap<PlayerId, PoolEntry> {
        let calibrate_games = self.tourn.game_config().calibration_games;

        let valid_players = self
            .tourn
            .players()
            .iter()
            .filter(|(id, info)| **id != player && (self.player_filter)(**id, info));

        let pool_candidates = valid_players.map(|(&id, info)| {
            let stats = self.tourn.get_player_or_default_stats(id);
            (
                id,
                PoolEntry {
                    elo: stats.elo(),
                    is_unranked: stats.games() < calibrate_games,
                    is_precon: info.is_precon(),
                },
            )
        });

        let (pool, mut outliers): (Vec<_>, Vec<_>) =
            pool_candidates.partition(|(_, entry)| (entry.elo - target_elo).abs() <= config.elo_range);

        let needed = config.min_pool_size.saturating_sub(pool.len());
        if needed > 0 && !outliers.is_empty() {
            let nth = needed.min(outliers.len()).saturating_sub(1);
            outliers.select_nth_unstable_by_key(nth, |(_, entry)| {
                NotNan::new((entry.elo - target_elo).abs()).ok()
            });
        }

        pool.into_iter()
            .chain(outliers.into_iter().take(needed))
            .collect()
    }

    fn reorder_players(&self, players: [PlayerId; POD_SIZE]) -> [PlayerId; POD_SIZE] {
        struct PlayerSeats {
            id: PlayerId,
            orig_idx: usize,
            counts: [u32; POD_SIZE],
        }

        struct BestPick {
            count: u32,
            active_idx: usize,
            orig_idx: usize,
            seat: usize,
        }

        impl BestPick {
            fn beats(&self, other: &Self) -> bool {
                (self.count, Reverse(self.orig_idx), Reverse(self.seat))
                    > (other.count, Reverse(other.orig_idx), Reverse(other.seat))
            }
        }

        let mut orig_idx = 0usize;
        let mut entries = players.map(|id| {
            let entry = PlayerSeats {
                id,
                orig_idx,
                counts: [0; POD_SIZE],
            };
            orig_idx += 1;
            entry
        });

        for game in self.tourn.games() {
            for (pos, id) in game.ids().into_iter().enumerate() {
                if let Some(entry) = entries.iter_mut().find(|e| e.id == id)
                    && let Some(cell) = entry.counts.get_mut(pos)
                {
                    *cell += 1;
                }
            }
        }

        let mut seats = players;
        let mut claimed = [false; POD_SIZE];

        for remaining in (1..=POD_SIZE).rev() {
            let Some(active) = entries.get_mut(..remaining) else {
                break;
            };
            let mut best: Option<BestPick> = None;

            for (active_idx, entry) in active.iter().enumerate() {
                for (seat, &count) in entry.counts.iter().enumerate() {
                    if claimed.get(seat).copied().unwrap_or(true) {
                        continue;
                    }

                    let candidate = BestPick {
                        count,
                        active_idx,
                        orig_idx: entry.orig_idx,
                        seat,
                    };

                    if best.as_ref().is_none_or(|current| candidate.beats(current)) {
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
}

#[derive(Debug, Clone, Copy)]
struct PoolEntry {
    elo: f64,
    is_unranked: bool,
    is_precon: bool,
}

#[derive(Debug, Clone, Copy)]
struct Candidate<'a> {
    played: u32,
    entry: &'a PoolEntry,
}

fn build_candidates<'a, F>(
    analytics: &Analytics<F>,
    pool: &'a HashMap<PlayerId, PoolEntry>,
    player: PlayerId,
) -> Result<HashMap<PlayerId, Candidate<'a>>, TournamentError>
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
                    played: u32::try_from(initial_perfs.get(id).map_or(0, MatchPerformance::played)).ok()?,
                    entry,
                },
            ))
        })
        .collect();

    Ok(candidates)
}

#[allow(clippy::cast_lossless, reason = "accuracy not needed")]
fn next_player<'a>(
    candidates: &HashMap<PlayerId, Candidate<'a>>,
    avg_elo: f64,
    deprioritize_unranked: bool,
    deprioritize_precon: bool,
    repeat_penalty: f64,
) -> Result<(PlayerId, Candidate<'a>), TournamentError> {
    candidates
        .iter()
        .filter_map(|(&id, &cand)| {
            let elo_diff = (cand.entry.elo - avg_elo).abs();
            let penalty = cand.played as f64 * repeat_penalty;
            let score = NotNan::new(elo_diff + penalty).ok()?;

            let key = (
                deprioritize_unranked && cand.entry.is_unranked,
                deprioritize_precon && cand.entry.is_precon,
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
    candidates: &mut HashMap<PlayerId, Candidate<'_>>,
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
