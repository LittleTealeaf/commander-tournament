use core::hash::BuildHasher;
use core::num::ParseIntError;
use std::collections::{BTreeMap, HashMap, HashSet};

use foldhash::fast::FixedState;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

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
}
