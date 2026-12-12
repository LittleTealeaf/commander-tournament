use core::hash::BuildHasher;
use std::collections::{HashMap, HashSet};

use foldhash::fast::FixedState;

const FIXED_HASH_SEED: u64 = 0x517c_c1b7_2722_0a95;

/// Deterministic, zero-sized `BuildHasher` backed by `foldhash::fast::FixedState`.
///
/// Produces identical hash values and bucket layouts across runs so benchmarks and
/// internal lookups are reproducible without `RandomState` entropy overhead.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct DeterministicHasher;

impl BuildHasher for DeterministicHasher {
    type Hasher = <FixedState as BuildHasher>::Hasher;

    #[inline]
    fn build_hasher(&self) -> Self::Hasher {
        FixedState::with_seed(FIXED_HASH_SEED).build_hasher()
    }
}

pub type FastMap<K, V> = HashMap<K, V, DeterministicHasher>;
pub type FastSet<T> = HashSet<T, DeterministicHasher>;

#[cfg(test)]
mod tests {
    use super::*;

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
