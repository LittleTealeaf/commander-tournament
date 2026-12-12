use crate::{
    player::{PlayerId, RegisteredPlayer},
    utils::PlayerIdMap,
};

/// Matchmaking candidate entry with frequently scored fields cached inline
/// so selection loops scan contiguous memory without chasing pointers.
#[derive(Debug, Clone, Copy)]
pub(super) struct Candidate<'a> {
    pub(super) played: u32,
    pub(super) elo: f64,
    pub(super) is_unranked: bool,
    pub(super) is_precon: bool,
    pub(super) entry: RegisteredPlayer<'a>,
}

impl<'a> Candidate<'a> {
    #[inline]
    pub(super) fn new(entry: RegisteredPlayer<'a>) -> Self {
        let stats = entry.stats();
        Self {
            played: 0,
            elo: stats.elo(),
            is_unranked: stats.is_unranked(),
            is_precon: entry.info().is_precon(),
            entry,
        }
    }
}

/// Contiguous candidate list paired with a [`PlayerIdMap`] index so both
/// sequential scoring scans and O(1) `swap_remove` / lookup stay synchronized.
pub(super) struct CandidatePool<'a> {
    candidates: Vec<Candidate<'a>>,
    index: PlayerIdMap<usize>,
}

impl<'a> CandidatePool<'a> {
    pub(super) fn from_candidates(candidates: Vec<Candidate<'a>>) -> Self {
        let max_id = candidates
            .iter()
            .map(|c| c.entry.id().0 as usize)
            .max()
            .unwrap_or(0);
        let mut index = PlayerIdMap::new(max_id, candidates.len());
        for (idx, c) in candidates.iter().enumerate() {
            index.insert(c.entry.id(), idx);
        }
        Self { candidates, index }
    }

    #[inline]
    pub(super) const fn as_slice(&self) -> &[Candidate<'a>] {
        self.candidates.as_slice()
    }

    #[inline]
    pub(super) fn get_mut(&mut self, id: PlayerId) -> Option<&mut Candidate<'a>> {
        let &idx = self.index.get(id)?;
        self.candidates.get_mut(idx)
    }

    pub(super) fn swap_remove(&mut self, idx: usize) -> Candidate<'a> {
        let chosen = self.candidates.swap_remove(idx);
        self.index.remove(chosen.entry.id());
        if let Some(moved) = self.candidates.get(idx) {
            self.index.insert(moved.entry.id(), idx);
        }
        chosen
    }
}

#[cfg(test)]
mod tests {
    use crate::{tournament::Tournament, utils::DENSE_PLAYER_ID_LIMIT};

    use super::*;

    #[test]
    fn candidate_pool_dense_and_sparse_swap_remove() {
        let mut tourn = Tournament::new();
        let [id_a, id_b, id_c] = tourn.register_debug_players().unwrap();
        let make_cand = |id: PlayerId| {
            Candidate::new(RegisteredPlayer::new(
                id,
                tourn.get_player_info(&id_a).unwrap(),
                tourn.default_stats(),
            ))
        };

        let mut dense =
            CandidatePool::from_candidates(vec![make_cand(id_a), make_cand(id_b), make_cand(id_c)]);
        assert!(dense.index.is_dense(), "small IDs should use dense index");
        assert_eq!(dense.index.get(id_b), Some(&1), "dense lookup before removal");
        let removed = dense.swap_remove(0);
        assert_eq!(removed.entry.id(), id_a, "removed candidate should match id_a");
        assert!(dense.get_mut(id_a).is_none(), "removed ID should return None");
        assert_eq!(
            dense.index.get(id_c),
            Some(&0),
            "swapped ID should move to index 0"
        );

        let base = u32::try_from(DENSE_PLAYER_ID_LIMIT).unwrap();
        let high_a = PlayerId(base + 1);
        let high_b = PlayerId(base + 2);
        let mut sparse = CandidatePool::from_candidates(vec![make_cand(high_a), make_cand(high_b)]);
        assert!(!sparse.index.is_dense(), "high IDs should use sparse index");
        assert_eq!(sparse.index.get(high_b), Some(&1), "sparse lookup before removal");
        let removed_sparse = sparse.swap_remove(0);
        assert_eq!(
            removed_sparse.entry.id(),
            high_a,
            "removed sparse candidate should match high_a"
        );
        assert!(
            sparse.get_mut(high_a).is_none(),
            "removed sparse ID should return None"
        );
        assert_eq!(
            sparse.index.get(high_b),
            Some(&0),
            "swapped sparse ID should move to index 0"
        );
    }
}
