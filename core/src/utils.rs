use core::hash::BuildHasher;
use core::num::ParseIntError;
use std::collections::{BTreeMap, HashMap, HashSet};

use foldhash::fast::FixedState;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::player::PlayerId;

#[derive(Debug, Clone, Copy, Default)]
pub struct NoFilter;

pub trait Filter<T> {
    fn matches(&self, item: T) -> bool;

    fn as_dyn(&self) -> Option<&dyn Fn(T) -> bool>;
}

impl<T> Filter<T> for NoFilter {
    #[inline]
    fn matches(&self, _item: T) -> bool {
        true
    }

    #[inline]
    fn as_dyn(&self) -> Option<&dyn Fn(T) -> bool> {
        None
    }
}

impl<T, F> Filter<T> for F
where
    F: Fn(T) -> bool,
{
    #[inline]
    fn matches(&self, item: T) -> bool {
        self(item)
    }

    #[inline]
    fn as_dyn(&self) -> Option<&dyn Fn(T) -> bool> {
        Some(self)
    }
}

const FIXED_HASH_SEED: u64 = 0x517c_c1b7_2722_0a95;

/// Deterministic, zero-sized `BuildHasher` backed by `foldhash::fast::FixedState`.
///
/// Produces identical hash values and bucket layouts across runs so benchmarks and
/// internal lookups are reproducible without `RandomState` entropy overhead.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DeterministicHasher;

impl BuildHasher for DeterministicHasher {
    type Hasher = <FixedState as BuildHasher>::Hasher;

    #[inline]
    fn build_hasher(&self) -> Self::Hasher {
        FixedState::with_seed(FIXED_HASH_SEED).build_hasher()
    }
}

pub(crate) type FastMap<K, V> = HashMap<K, V, DeterministicHasher>;
pub(crate) type FastSet<T> = HashSet<T, DeterministicHasher>;

pub(crate) const DENSE_PLAYER_ID_LIMIT: usize = 4096;

#[derive(Debug, Clone)]
enum PlayerIdMapInner<V> {
    Dense { slots: Vec<Option<V>>, len: usize },
    Sparse(FastMap<PlayerId, V>),
}

/// Dense-vector-backed map for sequential [`PlayerId`]s below [`DENSE_PLAYER_ID_LIMIT`],
/// falling back to a [`FastMap`] when IDs are sparse or large.
#[derive(Debug, Clone)]
pub(crate) struct PlayerIdMap<V>(PlayerIdMapInner<V>);

impl<V> PlayerIdMap<V> {
    pub(crate) fn new(max_id: usize, capacity: usize) -> Self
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

    #[inline]
    pub(crate) fn get(&self, id: PlayerId) -> Option<&V> {
        match &self.0 {
            PlayerIdMapInner::Dense { slots, .. } => slots.get(id.0 as usize).and_then(Option::as_ref),
            PlayerIdMapInner::Sparse(map) => map.get(&id),
        }
    }

    #[inline]
    pub(crate) fn insert(&mut self, id: PlayerId, value: V) -> Option<V> {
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
    pub(crate) fn remove(&mut self, id: PlayerId) -> Option<V> {
        match &mut self.0 {
            PlayerIdMapInner::Dense { slots, len } => {
                let prev = slots.get_mut(id.0 as usize)?.take()?;
                *len -= 1;
                Some(prev)
            }
            PlayerIdMapInner::Sparse(map) => map.remove(&id),
        }
    }

    #[inline]
    pub(crate) fn len(&self) -> usize {
        match &self.0 {
            PlayerIdMapInner::Dense { len, .. } => *len,
            PlayerIdMapInner::Sparse(map) => map.len(),
        }
    }

    #[inline]
    pub(crate) fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub(crate) fn min_key(&self) -> Option<PlayerId> {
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
    pub(crate) const fn is_dense(&self) -> bool {
        matches!(self.0, PlayerIdMapInner::Dense { .. })
    }
}

/// Set of [`PlayerId`]s backed by [`PlayerIdMap<()>`].
#[derive(Debug, Clone)]
pub(crate) struct PlayerIdSet(PlayerIdMap<()>);

impl PlayerIdSet {
    pub(crate) fn new(max_id: usize, capacity: usize) -> Self {
        Self(PlayerIdMap::new(max_id, capacity))
    }

    #[inline]
    pub(crate) fn insert(&mut self, id: PlayerId) -> bool {
        self.0.insert(id, ()).is_none()
    }

    #[inline]
    pub(crate) fn remove(&mut self, id: PlayerId) -> bool {
        self.0.remove(id).is_some()
    }

    #[inline]
    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }

    #[inline]
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn min_remaining(&self) -> Option<PlayerId> {
        self.0.min_key()
    }
}

pub(crate) trait IntoCopiedIter<K, V>
where
    K: Copy,
    V: Copy,
{
    fn iter_copied(&self) -> impl Iterator<Item = (K, V)>;
}

impl<K, V, S> IntoCopiedIter<K, V> for HashMap<K, V, S>
where
    K: Copy,
    V: Copy,
{
    fn iter_copied(&self) -> impl Iterator<Item = (K, V)> {
        self.iter().map(|(&k, &v)| (k, v))
    }
}

impl<K, V> IntoCopiedIter<K, V> for BTreeMap<K, V>
where
    K: Copy,
    V: Copy,
{
    fn iter_copied(&self) -> impl Iterator<Item = (K, V)> {
        self.iter().map(|(&k, &v)| (k, v))
    }
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub(crate) enum DeserializableMap<T> {
    Integer(BTreeMap<u32, T>),
    String(BTreeMap<String, T>),
}

impl<T> DeserializableMap<T>
where
    T: for<'a> Deserialize<'a>,
{
    pub(crate) fn deserialize_to_map<'de, D>(deserializer: D) -> Result<BTreeMap<u32, T>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let variant = Self::deserialize(deserializer)?;
        variant.try_into().map_err(serde::de::Error::custom)
    }
}

impl<T> TryFrom<DeserializableMap<T>> for BTreeMap<u32, T> {
    type Error = ParseIntError;
    fn try_from(value: DeserializableMap<T>) -> Result<Self, Self::Error> {
        match value {
            DeserializableMap::<T>::Integer(map) => Ok(map),
            DeserializableMap::<T>::String(map) => map
                .into_iter()
                .map(|(key, val)| key.parse().map(|id| (id, val)))
                .collect(),
        }
    }
}

/// For use with serde's `serialize_with` attribute
pub fn ordered_map<S, K, V, HS>(value: &HashMap<K, V, HS>, serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
    HS: BuildHasher,
    V: Serialize,
    K: Ord + Serialize,
{
    let ordered: BTreeMap<_, _> = value.iter().collect();
    ordered.serialize(serializer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::indexing_slicing, reason = "tests")]
    fn is_copied() {
        let map = BTreeMap::from([(1, 2), (3, 4), (5, 6)]);
        let values = map.iter_copied();
        for (key, value) in values {
            assert_eq!(&map[&key], &value, "copied value should match map entry");
        }
    }

    #[test]
    fn deterministic_hasher_is_consistent() {
        let first = DeterministicHasher.hash_one("commander-tournament");
        let second = DeterministicHasher.hash_one("commander-tournament");
        assert_eq!(
            first, second,
            "deterministic hasher should produce identical hashes"
        );
    }

    #[test]
    fn player_id_map_dense_and_sparse() {
        let mut dense = PlayerIdMap::new(4, 2);
        assert!(dense.is_dense(), "small max_id should use dense storage");
        assert!(dense.is_empty(), "new map should be empty");

        let id0 = PlayerId(0);
        let id3 = PlayerId(3);
        assert_eq!(dense.insert(id3, 30), None, "first insert returns None");
        assert_eq!(dense.insert(id0, 10), None, "second insert returns None");
        assert_eq!(
            dense.insert(id0, 15),
            Some(10),
            "overwrite returns previous value"
        );
        assert_eq!(dense.len(), 2, "len tracks unique keys");
        assert_eq!(dense.get(id0), Some(&15), "get reflects updated value");
        assert_eq!(dense.min_key(), Some(id0), "min_key returns smallest active ID");
        assert_eq!(dense.remove(id0), Some(15), "remove returns removed value");
        assert_eq!(dense.remove(id0), None, "second remove returns None");
        assert_eq!(dense.len(), 1, "len decrements on removal");
        assert_eq!(dense.min_key(), Some(id3), "min_key updates after removal");

        let base = u32::try_from(DENSE_PLAYER_ID_LIMIT).unwrap();
        let high_a = PlayerId(base + 5);
        let high_b = PlayerId(base + 10);
        let mut sparse = PlayerIdMap::new(DENSE_PLAYER_ID_LIMIT + 10, 2);
        assert!(!sparse.is_dense(), "large max_id should use sparse storage");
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
