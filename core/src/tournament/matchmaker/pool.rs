use crate::{
    player::{PlayerId, RegisteredPlayer},
    utils::{DeterministicHasher, FastMap, FastSet},
};

pub(super) const DENSE_ID_LIMIT: usize = 4096;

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

enum PoolIndex {
    Dense(Vec<u32>),
    Sparse(FastMap<PlayerId, usize>),
}

impl PoolIndex {
    fn new(candidates: &[Candidate<'_>]) -> Self {
        let max_id = candidates
            .iter()
            .map(|c| c.entry.id().0 as usize)
            .max()
            .unwrap_or(0);

        if max_id < DENSE_ID_LIMIT {
            let mut indices = vec![u32::MAX; max_id + 1];
            for (idx, c) in candidates.iter().enumerate() {
                if let Some(slot) = indices.get_mut(c.entry.id().0 as usize)
                    && let Ok(idx_u32) = u32::try_from(idx)
                {
                    *slot = idx_u32;
                }
            }
            Self::Dense(indices)
        } else {
            let mut map = FastMap::with_capacity_and_hasher(candidates.len(), DeterministicHasher);
            for (idx, c) in candidates.iter().enumerate() {
                map.insert(c.entry.id(), idx);
            }
            Self::Sparse(map)
        }
    }

    #[inline]
    fn get(&self, id: PlayerId) -> Option<usize> {
        match self {
            Self::Dense(indices) => indices
                .get(id.0 as usize)
                .copied()
                .filter(|&idx| idx != u32::MAX)
                .map(|idx| idx as usize),
            Self::Sparse(map) => map.get(&id).copied(),
        }
    }

    #[inline]
    fn swap_remove(&mut self, removed_id: PlayerId, swapped_into: Option<(PlayerId, usize)>) {
        match self {
            Self::Dense(indices) => {
                if let Some(slot) = indices.get_mut(removed_id.0 as usize) {
                    *slot = u32::MAX;
                }
                if let Some((moved_id, new_idx)) = swapped_into
                    && let Some(slot) = indices.get_mut(moved_id.0 as usize)
                    && let Ok(idx_u32) = u32::try_from(new_idx)
                {
                    *slot = idx_u32;
                }
            }
            Self::Sparse(map) => {
                map.remove(&removed_id);
                if let Some((moved_id, new_idx)) = swapped_into {
                    map.insert(moved_id, new_idx);
                }
            }
        }
    }
}

pub(super) struct CandidatePool<'a> {
    candidates: Vec<Candidate<'a>>,
    index: PoolIndex,
}

impl<'a> CandidatePool<'a> {
    pub(super) fn from_candidates(candidates: Vec<Candidate<'a>>) -> Self {
        let index = PoolIndex::new(&candidates);
        Self { candidates, index }
    }

    #[inline]
    pub(super) const fn as_slice(&self) -> &[Candidate<'a>] {
        self.candidates.as_slice()
    }

    #[inline]
    pub(super) fn get_mut(&mut self, id: PlayerId) -> Option<&mut Candidate<'a>> {
        let idx = self.index.get(id)?;
        self.candidates.get_mut(idx)
    }

    pub(super) fn swap_remove(&mut self, idx: usize) -> Candidate<'a> {
        let chosen = self.candidates.swap_remove(idx);
        self.index.swap_remove(
            chosen.entry.id(),
            self.candidates.get(idx).map(|c| (c.entry.id(), idx)),
        );
        chosen
    }
}

enum PlayerIdSetInner {
    Dense { present: Vec<bool>, remaining: usize },
    Sparse(FastSet<PlayerId>),
}

pub(super) struct PlayerIdSet(PlayerIdSetInner);

impl PlayerIdSet {
    pub(super) fn new(max_id: usize, capacity: usize) -> Self {
        if max_id < DENSE_ID_LIMIT {
            Self(PlayerIdSetInner::Dense {
                present: vec![false; max_id + 1],
                remaining: 0,
            })
        } else {
            Self(PlayerIdSetInner::Sparse(FastSet::with_capacity_and_hasher(
                capacity,
                DeterministicHasher,
            )))
        }
    }

    #[inline]
    pub(super) fn insert(&mut self, id: PlayerId) {
        match &mut self.0 {
            PlayerIdSetInner::Dense { present, remaining } => {
                if let Some(slot) = present.get_mut(id.0 as usize)
                    && !*slot
                {
                    *slot = true;
                    *remaining += 1;
                }
            }
            PlayerIdSetInner::Sparse(set) => {
                set.insert(id);
            }
        }
    }

    #[inline]
    pub(super) fn remove(&mut self, id: PlayerId) -> bool {
        match &mut self.0 {
            PlayerIdSetInner::Dense { present, remaining } => {
                if let Some(slot) = present.get_mut(id.0 as usize)
                    && *slot
                {
                    *slot = false;
                    *remaining -= 1;
                    true
                } else {
                    false
                }
            }
            PlayerIdSetInner::Sparse(set) => set.remove(&id),
        }
    }

    #[inline]
    pub(super) fn len(&self) -> usize {
        match &self.0 {
            PlayerIdSetInner::Dense { remaining, .. } => *remaining,
            PlayerIdSetInner::Sparse(set) => set.len(),
        }
    }

    pub(super) fn min_remaining(self) -> Option<PlayerId> {
        match self.0 {
            PlayerIdSetInner::Dense { present, .. } => present
                .iter()
                .position(|&b| b)
                .and_then(|i| u32::try_from(i).ok())
                .map(PlayerId),
            PlayerIdSetInner::Sparse(set) => set.into_iter().min(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::tournament::Tournament;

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
        assert!(
            matches!(dense.index, PoolIndex::Dense(_)),
            "small IDs should use dense index"
        );
        assert_eq!(dense.index.get(id_b), Some(1), "dense lookup before removal");
        let removed = dense.swap_remove(0);
        assert_eq!(removed.entry.id(), id_a, "removed candidate should match id_a");
        assert!(dense.get_mut(id_a).is_none(), "removed ID should return None");
        assert_eq!(
            dense.index.get(id_c),
            Some(0),
            "swapped ID should move to index 0"
        );

        let base = u32::try_from(DENSE_ID_LIMIT).unwrap();
        let high_a = PlayerId(base + 1);
        let high_b = PlayerId(base + 2);
        let mut sparse = CandidatePool::from_candidates(vec![make_cand(high_a), make_cand(high_b)]);
        assert!(
            matches!(sparse.index, PoolIndex::Sparse(_)),
            "high IDs should use sparse index"
        );
        assert_eq!(sparse.index.get(high_b), Some(1), "sparse lookup before removal");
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
            Some(0),
            "swapped sparse ID should move to index 0"
        );
    }
}
