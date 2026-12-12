use core::cmp::Reverse;

use crate::{
    game::POD_SIZE,
    player::{PlayerId, RegisteredPlayer},
};

#[allow(clippy::cast_possible_truncation, reason = "POD_SIZE is always small")]
const U32_POD_SIZE: u32 = POD_SIZE as u32;

struct PlayerEntry {
    id: PlayerId,
    orig_idx: usize,
    seats: [u32; POD_SIZE],
}

struct BestPick {
    score: u32,
    active_idx: usize,
    orig_idx: usize,
    seat: usize,
}

pub(super) fn reorder_players(players: [RegisteredPlayer<'_>; POD_SIZE]) -> [PlayerId; POD_SIZE] {
    let mut orig_idx = 0usize;
    let mut entries = players.map(|p| {
        let stats = p.stats();
        let games = stats.games();
        let played = stats.seats_played();
        let entry = PlayerEntry {
            id: p.id(),
            orig_idx,
            seats: played.map(|c| {
                let sub = U32_POD_SIZE * c;
                games.saturating_sub(sub)
            }),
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
            for (seat, &score) in entry.seats.iter().enumerate() {
                if claimed.get(seat).copied().unwrap_or(true) {
                    continue;
                }

                let candidate = BestPick {
                    score,
                    active_idx,
                    orig_idx: entry.orig_idx,
                    seat,
                };

                if best.as_ref().is_none_or(|current| {
                    (Reverse(candidate.score), candidate.orig_idx, candidate.seat)
                        < (Reverse(current.score), current.orig_idx, current.seat)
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
