use itertools::Either;

use crate::{
    player::PlayerId,
    utils::{DeterministicHasher, FastMap},
};

const DENSE_LIMIT: usize = 4096;

#[derive(Debug, Clone)]
enum Storage<V> {
    Dense { slots: Vec<Option<V>>, len: usize },
    Sparse(FastMap<PlayerId, V>),
}

#[derive(Debug, Clone)]
pub struct PlayerIdMap<V>(Storage<V>);

impl<V> Default for PlayerIdMap<V> {
    fn default() -> Self {
        Self(Storage::Dense {
            slots: Vec::new(),
            len: 0,
        })
    }
}

impl<V> PlayerIdMap<V> {
    #[must_use]
    pub fn new(max_id: usize, capacity: usize) -> Self {
        if max_id < DENSE_LIMIT {
            let mut slots = Vec::new();
            slots.resize_with(max_id + 1, || None);
            Self(Storage::Dense { slots, len: 0 })
        } else {
            Self(Storage::Sparse(FastMap::with_capacity_and_hasher(
                capacity,
                DeterministicHasher,
            )))
        }
    }

    #[must_use]
    pub fn get(&self, id: PlayerId) -> Option<&V> {
        match &self.0 {
            Storage::Dense { slots, .. } => slots.get(id.0 as usize).and_then(Option::as_ref),
            Storage::Sparse(map) => map.get(&id),
        }
    }

    #[must_use]
    pub fn get_mut(&mut self, id: PlayerId) -> Option<&mut V> {
        match &mut self.0 {
            Storage::Dense { slots, .. } => slots.get_mut(id.0 as usize).and_then(Option::as_mut),
            Storage::Sparse(map) => map.get_mut(&id),
        }
    }

    pub fn insert(&mut self, id: PlayerId, value: V) -> Option<V> {
        let idx = id.0 as usize;
        if matches!(self.0, Storage::Dense { .. }) && idx >= DENSE_LIMIT {
            self.promote_to_sparse(1);
        }

        match &mut self.0 {
            Storage::Dense { slots, len } => {
                if idx >= slots.len() {
                    slots.resize_with(idx + 1, || None);
                }
                let slot = slots.get_mut(idx)?;
                let prev = slot.replace(value);
                if prev.is_none() {
                    *len += 1;
                }
                prev
            }
            Storage::Sparse(map) => map.insert(id, value),
        }
    }

    pub fn remove(&mut self, id: PlayerId) -> Option<V> {
        match &mut self.0 {
            Storage::Dense { slots, len } => {
                let prev = slots.get_mut(id.0 as usize)?.take()?;
                *len -= 1;
                Some(prev)
            }
            Storage::Sparse(map) => map.remove(&id),
        }
    }

    #[must_use]
    pub fn len(&self) -> usize {
        match &self.0 {
            Storage::Dense { len, .. } => *len,
            Storage::Sparse(map) => map.len(),
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn iter(&self) -> impl Iterator<Item = (PlayerId, &V)> {
        match &self.0 {
            Storage::Dense { slots, .. } => Either::Left(slots.iter().enumerate().filter_map(|(i, slot)| {
                let id = u32::try_from(i).ok()?;
                Some((PlayerId(id), slot.as_ref()?))
            })),
            Storage::Sparse(map) => Either::Right(map.iter().map(|(&id, value)| (id, value))),
        }
    }

    #[must_use]
    pub fn min_key(&self) -> Option<PlayerId> {
        match &self.0 {
            Storage::Dense { slots, .. } => slots
                .iter()
                .position(Option::is_some)
                .and_then(|i| u32::try_from(i).ok())
                .map(PlayerId),
            Storage::Sparse(map) => map.keys().copied().min(),
        }
    }

    fn promote_to_sparse(&mut self, extra: usize) {
        let Storage::Dense { slots, len } = &mut self.0 else {
            return;
        };

        let mut map = FastMap::with_capacity_and_hasher(*len + extra, DeterministicHasher);
        for (i, slot) in core::mem::take(slots).into_iter().enumerate() {
            if let (Ok(raw_id), Some(value)) = (u32::try_from(i), slot) {
                map.insert(PlayerId(raw_id), value);
            }
        }
        self.0 = Storage::Sparse(map);
    }

    #[cfg(test)]
    const fn is_dense(&self) -> bool {
        matches!(self.0, Storage::Dense { .. })
    }
}

impl<V> Extend<(PlayerId, V)> for PlayerIdMap<V> {
    fn extend<T: IntoIterator<Item = (PlayerId, V)>>(&mut self, iter: T) {
        for (id, value) in iter {
            self.insert(id, value);
        }
    }
}

impl<V> FromIterator<(PlayerId, V)> for PlayerIdMap<V> {
    fn from_iter<T: IntoIterator<Item = (PlayerId, V)>>(iter: T) -> Self {
        let mut map = Self::default();
        map.extend(iter);
        map
    }
}

#[derive(Debug, Clone, Default)]
pub struct PlayerIdSet(PlayerIdMap<()>);

impl PlayerIdSet {
    #[must_use]
    pub fn new(max_id: usize, capacity: usize) -> Self {
        Self(PlayerIdMap::new(max_id, capacity))
    }

    pub fn insert(&mut self, id: PlayerId) -> bool {
        self.0.insert(id, ()).is_none()
    }

    pub fn remove(&mut self, id: PlayerId) -> bool {
        self.0.remove(id).is_some()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    #[must_use]
    pub fn min(&self) -> Option<PlayerId> {
        self.0.min_key()
    }
}

impl Extend<PlayerId> for PlayerIdSet {
    fn extend<T: IntoIterator<Item = PlayerId>>(&mut self, iter: T) {
        for id in iter {
            self.insert(id);
        }
    }
}

impl FromIterator<PlayerId> for PlayerIdSet {
    fn from_iter<T: IntoIterator<Item = PlayerId>>(iter: T) -> Self {
        let mut set = Self::default();
        set.extend(iter);
        set
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dense_map_operations() {
        let mut map = PlayerIdMap::new(4, 2);
        assert!(map.is_dense(), "small max_id should use dense storage");
        assert!(map.is_empty(), "new map should be empty");
        assert_eq!(map.min_key(), None);

        let id0 = PlayerId(0);
        let id3 = PlayerId(3);
        assert_eq!(map.insert(id3, 30), None);
        assert_eq!(map.insert(id0, 10), None);
        assert_eq!(map.insert(id0, 15), Some(10));
        assert_eq!(map.len(), 2);
        assert_eq!(map.get(id0), Some(&15));

        if let Some(val) = map.get_mut(id3) {
            *val = 35;
        }
        assert_eq!(map.get(id3), Some(&35));
        assert_eq!(map.get(PlayerId(10)), None);
        assert_eq!(map.remove(PlayerId(10)), None);

        let entries: Vec<_> = map.iter().map(|(id, v)| (id, *v)).collect();
        assert_eq!(entries, vec![(id0, 15), (id3, 35)]);

        assert_eq!(map.min_key(), Some(id0));
        assert_eq!(map.remove(id0), Some(15));
        assert_eq!(map.remove(id0), None);
        assert_eq!(map.len(), 1);
        assert_eq!(map.min_key(), Some(id3));
    }

    #[test]
    fn sparse_map_operations() {
        let base = u32::try_from(DENSE_LIMIT).unwrap();
        let high_a = PlayerId(base);
        let high_b = PlayerId(base + 10);

        let mut map = PlayerIdMap::new(DENSE_LIMIT, 2);
        assert!(!map.is_dense(), "limit should select sparse storage");
        assert_eq!(map.min_key(), None);

        map.insert(high_b, 200);
        map.insert(high_a, 100);
        assert_eq!(map.len(), 2);
        assert_eq!(map.get(high_a), Some(&100));
        assert_eq!(map.min_key(), Some(high_a));
        assert_eq!(map.remove(high_a), Some(100));
        assert_eq!(map.min_key(), Some(high_b));
    }

    #[test]
    fn dense_grows_and_promotes_to_sparse() {
        let mut map = PlayerIdMap::new(2, 2);
        assert!(map.is_dense(), "initial storage should be dense");

        assert_eq!(map.insert(PlayerId(1), "one"), None);
        assert_eq!(map.insert(PlayerId(10), "ten"), None);
        assert!(map.is_dense(), "growth below limit stays dense");
        assert_eq!(map.get(PlayerId(10)), Some(&"ten"));
        assert_eq!(map.len(), 2);

        let high = PlayerId(u32::try_from(DENSE_LIMIT).unwrap());
        assert_eq!(map.insert(high, "high"), None);
        assert!(!map.is_dense(), "inserting at limit promotes to sparse");
        assert_eq!(map.get(PlayerId(1)), Some(&"one"));
        assert_eq!(map.get(PlayerId(10)), Some(&"ten"));
        assert_eq!(map.get(high), Some(&"high"));
        assert_eq!(map.len(), 3);
    }

    #[test]
    fn player_id_set_dense_and_sparse() {
        let mut set = PlayerIdSet::new(3, 2);
        assert!(set.is_empty(), "new set should start empty");
        assert!(set.insert(PlayerId(2)), "first insert should succeed");
        assert!(!set.insert(PlayerId(2)), "duplicate insert should return false");
        assert!(set.insert(PlayerId(1)), "second insert should succeed");
        assert_eq!(set.len(), 2);
        assert_eq!(set.min(), Some(PlayerId(1)));
        assert!(set.remove(PlayerId(1)), "removing existing ID should succeed");
        assert!(
            !set.remove(PlayerId(1)),
            "removing missing ID should return false"
        );
        assert_eq!(set.min(), Some(PlayerId(2)));

        let high = PlayerId(u32::try_from(DENSE_LIMIT).unwrap() + 1);
        let mut sparse = PlayerIdSet::new(DENSE_LIMIT + 1, 1);
        assert!(sparse.insert(high), "sparse set insert should succeed");
        assert_eq!(sparse.min(), Some(high));
    }
}
