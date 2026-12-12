use crate::{
    player::PlayerId,
    utils::hash::{DeterministicHasher, FastMap},
};

/// Upper bound on `max_id` for using a direct-indexed `Vec` instead of a hash map.
///
/// Typical tournaments assign sequential `PlayerId`s (`0..N`), so `max_id` stays well below
/// this threshold and lookups become a single array load without hashing. Larger or sparse
/// IDs fall back to `FastMap` to keep memory bounded.
pub const DENSE_PLAYER_ID_LIMIT: usize = 4096;

#[derive(Debug, Clone)]
enum PlayerIdMapInner<V> {
    Dense { slots: Vec<Option<V>>, len: usize },
    Sparse(FastMap<PlayerId, V>),
}

/// Fast lookup map keyed by [`PlayerId`].
///
/// Uses a dense `Vec<Option<V>>` when `max_id < DENSE_PLAYER_ID_LIMIT` for O(1) non-hashed
/// access, and falls back to a [`FastMap`] for larger or sparse ID ranges.
#[derive(Debug, Clone)]
pub struct PlayerIdMap<V>(PlayerIdMapInner<V>);

impl<V> PlayerIdMap<V> {
    #[must_use]
    pub fn new(max_id: usize, capacity: usize) -> Self
    where
        V: Clone,
    {
        if max_id < DENSE_PLAYER_ID_LIMIT {
            Self(PlayerIdMapInner::Dense {
                slots: vec![None; max_id + 1],
                len: 0,
            })
        } else {
            Self(PlayerIdMapInner::Sparse(FastMap::with_capacity_and_hasher(
                capacity,
                DeterministicHasher,
            )))
        }
    }

    #[must_use]
    #[inline]
    pub fn get(&self, id: PlayerId) -> Option<&V> {
        match &self.0 {
            PlayerIdMapInner::Dense { slots, .. } => slots.get(id.0 as usize).and_then(Option::as_ref),
            PlayerIdMapInner::Sparse(map) => map.get(&id),
        }
    }

    #[inline]
    pub fn insert(&mut self, id: PlayerId, value: V) -> Option<V> {
        match &mut self.0 {
            PlayerIdMapInner::Dense { slots, len } => {
                let slot = slots.get_mut(id.0 as usize)?;
                let prev = slot.replace(value);
                if prev.is_none() {
                    *len += 1;
                }
                prev
            }
            PlayerIdMapInner::Sparse(map) => map.insert(id, value),
        }
    }

    #[inline]
    pub fn remove(&mut self, id: PlayerId) -> Option<V> {
        match &mut self.0 {
            PlayerIdMapInner::Dense { slots, len } => {
                let prev = slots.get_mut(id.0 as usize)?.take()?;
                *len -= 1;
                Some(prev)
            }
            PlayerIdMapInner::Sparse(map) => map.remove(&id),
        }
    }

    #[must_use]
    #[inline]
    pub fn len(&self) -> usize {
        match &self.0 {
            PlayerIdMapInner::Dense { len, .. } => *len,
            PlayerIdMapInner::Sparse(map) => map.len(),
        }
    }

    #[must_use]
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[must_use]
    pub fn min_key(&self) -> Option<PlayerId> {
        match &self.0 {
            PlayerIdMapInner::Dense { slots, .. } => slots
                .iter()
                .position(Option::is_some)
                .and_then(|i| u32::try_from(i).ok())
                .map(PlayerId),
            PlayerIdMapInner::Sparse(map) => map.keys().copied().min(),
        }
    }

    #[cfg(test)]
    pub const fn is_dense(&self) -> bool {
        matches!(self.0, PlayerIdMapInner::Dense { .. })
    }
}

/// Fast [`PlayerId`] set backed by [`PlayerIdMap<()>`] (`Option<()>` occupies 1 byte per slot).
#[derive(Debug, Clone)]
pub struct PlayerIdSet(PlayerIdMap<()>);

impl PlayerIdSet {
    #[must_use]
    pub fn new(max_id: usize, capacity: usize) -> Self {
        Self(PlayerIdMap::new(max_id, capacity))
    }

    #[inline]
    pub fn insert(&mut self, id: PlayerId) -> bool {
        self.0.insert(id, ()).is_none()
    }

    #[inline]
    pub fn remove(&mut self, id: PlayerId) -> bool {
        self.0.remove(id).is_some()
    }

    #[must_use]
    #[inline]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    #[must_use]
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    #[must_use]
    pub fn min_remaining(&self) -> Option<PlayerId> {
        self.0.min_key()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_id_map_dense_and_sparse() {
        let mut dense = PlayerIdMap::new(4, 2);
        assert!(dense.is_dense(), "small max_id should use dense storage");
        assert!(dense.is_empty(), "new map should be empty");
        assert_eq!(dense.min_key(), None, "empty dense map has no min_key");

        let id0 = PlayerId(0);
        let id3 = PlayerId(3);
        let out_of_bounds = PlayerId(10);
        assert_eq!(dense.insert(id3, 30), None, "first insert returns None");
        assert_eq!(dense.insert(id0, 10), None, "second insert returns None");
        assert_eq!(
            dense.insert(id0, 15),
            Some(10),
            "overwrite returns previous value"
        );
        assert_eq!(dense.len(), 2, "len tracks unique keys");
        assert_eq!(dense.get(id0), Some(&15), "get reflects updated value");
        assert_eq!(dense.get(out_of_bounds), None, "out-of-bounds get returns None");
        assert_eq!(
            dense.remove(out_of_bounds),
            None,
            "out-of-bounds remove returns None"
        );
        assert_eq!(dense.min_key(), Some(id0), "min_key returns smallest active ID");
        assert_eq!(dense.remove(id0), Some(15), "remove returns removed value");
        assert_eq!(dense.remove(id0), None, "second remove returns None");
        assert_eq!(dense.len(), 1, "len decrements on removal");
        assert_eq!(dense.min_key(), Some(id3), "min_key updates after removal");

        let boundary_dense = PlayerIdMap::<usize>::new(DENSE_PLAYER_ID_LIMIT - 1, 1);
        assert!(
            boundary_dense.is_dense(),
            "DENSE_PLAYER_ID_LIMIT - 1 should still use dense storage"
        );

        let base = u32::try_from(DENSE_PLAYER_ID_LIMIT).unwrap();
        let high_a = PlayerId(base);
        let high_b = PlayerId(base + 10);
        let mut sparse = PlayerIdMap::new(DENSE_PLAYER_ID_LIMIT, 2);
        assert!(
            !sparse.is_dense(),
            "DENSE_PLAYER_ID_LIMIT should switch to sparse storage"
        );
        assert_eq!(sparse.min_key(), None, "empty sparse map has no min_key");
        sparse.insert(high_b, 200);
        sparse.insert(high_a, 100);
        assert_eq!(sparse.len(), 2, "sparse len tracks entries");
        assert_eq!(sparse.get(high_a), Some(&100), "sparse get returns value");
        assert_eq!(sparse.min_key(), Some(high_a), "sparse min_key finds smallest ID");
        assert_eq!(sparse.remove(high_a), Some(100), "sparse remove returns value");
        assert_eq!(sparse.min_key(), Some(high_b), "sparse min_key updates");
    }

    #[test]
    fn player_id_set_dense_and_sparse() {
        let mut set = PlayerIdSet::new(3, 2);
        assert!(set.is_empty(), "new set starts empty");
        assert!(set.insert(PlayerId(2)), "first insert returns true");
        assert!(!set.insert(PlayerId(2)), "duplicate insert returns false");
        assert!(set.insert(PlayerId(1)), "second ID insert returns true");
        assert_eq!(set.len(), 2, "set len counts unique IDs");
        assert_eq!(
            set.min_remaining(),
            Some(PlayerId(1)),
            "min_remaining returns lowest"
        );
        assert!(set.remove(PlayerId(1)), "removing existing ID returns true");
        assert!(!set.remove(PlayerId(1)), "removing missing ID returns false");
        assert!(!set.is_empty(), "one element remains");
        assert_eq!(set.min_remaining(), Some(PlayerId(2)), "remaining ID returned");

        let base = u32::try_from(DENSE_PLAYER_ID_LIMIT).unwrap();
        let high = PlayerId(base + 1);
        let mut sparse = PlayerIdSet::new(DENSE_PLAYER_ID_LIMIT + 1, 1);
        assert!(sparse.insert(high), "sparse set insert succeeds");
        assert_eq!(
            sparse.min_remaining(),
            Some(high),
            "sparse set returns remaining ID"
        );
    }
}
