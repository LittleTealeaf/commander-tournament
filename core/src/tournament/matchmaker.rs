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
            self.reorder_players(game_players, config.prioritize_seat_imbalance)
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

    fn reorder_players(
        &self,
        players: [PlayerId; POD_SIZE],
        prioritize_seat_imbalance: bool,
    ) -> [PlayerId; POD_SIZE] {
        let mut player_seats = players.map(|player| (player, [0usize; POD_SIZE]));

        for game in self.tourn.games() {
            for (pos, id) in game.ids().into_iter().enumerate() {
                if let Some((_, player_counts)) = player_seats.iter_mut().find(|(p, _)| *p == id)
                    && let Some(cell) = player_counts.get_mut(pos)
                {
                    *cell += 1;
                }
            }
        }

        if prioritize_seat_imbalance {
            player_seats.sort_by_key(|&(_, player_counts)| core::cmp::Reverse(seat_imbalance(player_counts)));
        }

        let mut order = players;
        let mut occupied = [false; POD_SIZE];

        for (player, player_counts) in player_seats {
            let best_slot = order
                .iter_mut()
                .zip(&mut occupied)
                .zip(player_counts)
                .filter(|((_, occ), _)| !**occ)
                .min_by_key(|(_, count)| *count);

            if let Some(((ord, occ), _)) = best_slot {
                *ord = player;
                *occ = true;
            }
        }

        order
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

fn seat_imbalance(counts: [usize; POD_SIZE]) -> usize {
    let (min, max) = counts.into_iter().fold((usize::MAX, 0), |(min, max), count| {
        (min.min(count), max.max(count))
    });
    max.saturating_sub(min)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::entry::GameEntry;

    fn setup_imbalance_tournament() -> Result<(Tournament, [PlayerId; POD_SIZE]), TournamentError> {
        let mut tourn = Tournament::new();
        let p0 = tourn.register_player(PlayerInfo::new("Player 0".to_owned()))?;
        let p1 = tourn.register_player(PlayerInfo::new("Player 1".to_owned()))?;
        let p2 = tourn.register_player(PlayerInfo::new("Player 2".to_owned()))?;
        let p3 = tourn.register_player(PlayerInfo::new("Player 3".to_owned()))?;

        let f0 = tourn.register_player(PlayerInfo::new("Filler 0".to_owned()).with_is_archived(true))?;
        let f1 = tourn.register_player(PlayerInfo::new("Filler 1".to_owned()).with_is_archived(true))?;
        let f2 = tourn.register_player(PlayerInfo::new("Filler 2".to_owned()).with_is_archived(true))?;
        let fillers = [f0, f1, f2];

        // p0: [1, 1, 1, 1] -> imbalance 0, least played seat 0
        record_seat_counts(&mut tourn, fillers, p0, [1, 1, 1, 1])?;
        // p1: [0, 3, 3, 3] -> imbalance 3, least played seat 0
        record_seat_counts(&mut tourn, fillers, p1, [0, 3, 3, 3])?;
        // p2: [2, 0, 2, 2] -> imbalance 2, least played seat 1
        record_seat_counts(&mut tourn, fillers, p2, [2, 0, 2, 2])?;
        // p3: [4, 4, 0, 4] -> imbalance 4, least played seat 2
        record_seat_counts(&mut tourn, fillers, p3, [4, 4, 0, 4])?;

        Ok((tourn, [p0, p1, p2, p3]))
    }

    fn record_seat_counts(
        tourn: &mut Tournament,
        fillers: [PlayerId; 3],
        player: PlayerId,
        counts: [usize; POD_SIZE],
    ) -> Result<(), TournamentError> {
        let [f0, f1, f2] = fillers;
        for (seat, count) in counts.into_iter().enumerate() {
            for _ in 0..count {
                let seats = match seat {
                    0 => [player, f0, f1, f2],
                    1 => [f0, player, f1, f2],
                    2 => [f0, f1, player, f2],
                    3 => [f0, f1, f2, player],
                    _ => unreachable!("seat index within POD_SIZE"),
                };
                tourn.record_entry(GameEntry::new(seats, player)?)?;
            }
        }
        Ok(())
    }

    #[test]
    fn seat_imbalance_computes_max_minus_min() {
        assert_eq!(
            seat_imbalance([0, 0, 0, 0]),
            0,
            "all-zero seat counts should have 0 imbalance"
        );
        assert_eq!(
            seat_imbalance([3, 3, 3, 3]),
            0,
            "uniform seat counts should have 0 imbalance"
        );
        assert_eq!(
            seat_imbalance([4, 1, 2, 1]),
            3,
            "imbalance should equal max minus min across seats"
        );
        assert_eq!(
            seat_imbalance([0, 5, 0, 0]),
            5,
            "single-seat skew should yield imbalance equal to max count"
        );
        assert_eq!(
            seat_imbalance([1, 0, 2, 0]),
            2,
            "imbalance should reflect max 2 minus min 0"
        );
    }

    #[test]
    fn reorder_players_prioritizes_larger_imbalance() -> Result<(), TournamentError> {
        let (tourn, players) = setup_imbalance_tournament()?;
        let [p0, p1, p2, p3] = players;
        let matchmaker = tourn.matchmaker();

        assert_eq!(
            matchmaker.reorder_players(players, false),
            [p0, p1, p2, p3],
            "without prioritize_seat_imbalance, players should pick seats in original order"
        );
        assert_eq!(
            matchmaker.reorder_players(players, true),
            [p1, p2, p3, p0],
            "with prioritize_seat_imbalance, selection order p3 -> p1 -> p2 -> p0 should assign [p1, p2, p3, p0]"
        );

        Ok(())
    }

    #[test]
    fn reorder_players_preserves_original_order_on_imbalance_ties() -> Result<(), TournamentError> {
        let mut tourn = Tournament::new();
        let p0 = tourn.register_player(PlayerInfo::new("Player 0".to_owned()))?;
        let p1 = tourn.register_player(PlayerInfo::new("Player 1".to_owned()))?;
        let p2 = tourn.register_player(PlayerInfo::new("Player 2".to_owned()))?;
        let p3 = tourn.register_player(PlayerInfo::new("Player 3".to_owned()))?;

        let f0 = tourn.register_player(PlayerInfo::new("Filler 0".to_owned()).with_is_archived(true))?;
        let f1 = tourn.register_player(PlayerInfo::new("Filler 1".to_owned()).with_is_archived(true))?;
        let f2 = tourn.register_player(PlayerInfo::new("Filler 2".to_owned()).with_is_archived(true))?;
        let fillers = [f0, f1, f2];

        // p0 and p1 tie at imbalance 2 (both want seat 0); p2 and p3 tie at imbalance 0.
        record_seat_counts(&mut tourn, fillers, p0, [0, 2, 2, 2])?;
        record_seat_counts(&mut tourn, fillers, p1, [0, 2, 2, 2])?;
        record_seat_counts(&mut tourn, fillers, p2, [1, 1, 1, 1])?;
        record_seat_counts(&mut tourn, fillers, p3, [1, 1, 1, 1])?;

        let players = [p0, p1, p2, p3];
        assert_eq!(
            tourn.matchmaker().reorder_players(players, true),
            [p0, p1, p2, p3],
            "tied imbalances should preserve original player order when selecting seats"
        );

        Ok(())
    }

    #[test]
    fn create_match_respects_reorder_and_imbalance_config() -> Result<(), TournamentError> {
        let (tourn, [p0, p1, p2, p3]) = setup_imbalance_tournament()?;

        let no_reorder_with_imbalance = tourn
            .matchmaker()
            .with_config(MatchmakerConfig {
                reorder_players: false,
                prioritize_seat_imbalance: true,
                ..Default::default()
            })
            .create_match(p0)?;
        let no_reorder_no_imbalance = tourn
            .matchmaker()
            .with_config(MatchmakerConfig {
                reorder_players: false,
                prioritize_seat_imbalance: false,
                ..Default::default()
            })
            .create_match(p0)?;

        assert_eq!(
            no_reorder_with_imbalance.ids().first().copied(),
            Some(p0),
            "prioritize_seat_imbalance must not reorder seats when reorder_players is false"
        );
        assert_eq!(
            no_reorder_with_imbalance.ids(),
            no_reorder_no_imbalance.ids(),
            "prioritize_seat_imbalance must have no effect when reorder_players is false"
        );

        let reorder_no_imbalance = tourn
            .matchmaker()
            .with_config(MatchmakerConfig {
                reorder_players: true,
                prioritize_seat_imbalance: false,
                ..Default::default()
            })
            .create_match(p0)?;
        assert_eq!(
            reorder_no_imbalance.ids().first().copied(),
            Some(p0),
            "with reorder_players=true and prioritize_seat_imbalance=false, target player picks first and gets seat 0"
        );

        let reorder_with_imbalance = tourn
            .matchmaker()
            .with_config(MatchmakerConfig {
                reorder_players: true,
                prioritize_seat_imbalance: true,
                ..Default::default()
            })
            .create_match(p0)?;
        assert_eq!(
            reorder_with_imbalance.ids(),
            [p1, p2, p3, p0],
            "with reorder_players=true and prioritize_seat_imbalance=true, seats should reflect imbalance-prioritized order"
        );

        Ok(())
    }
}
