/// Default pass-through filter used when no custom predicate is applied.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoFilter;

/// Predicate abstraction supporting zero-cost unboxed [`NoFilter`] as well as closures.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_filter_matches_everything_and_has_no_dyn_fn() {
        let filter = NoFilter;
        assert!(filter.matches(0), "NoFilter should match any value");
        assert!(filter.matches(42), "NoFilter should match any value");
        assert!(
            Filter::<i32>::as_dyn(&filter).is_none(),
            "NoFilter should return None for dynamic dispatch"
        );
    }

    #[test]
    fn closure_filter_delegates_and_exposes_dyn_fn() {
        let filter = |x: i32| x > 10;
        assert!(!filter.matches(5), "closure filter should reject 5");
        assert!(filter.matches(20), "closure filter should accept 20");
        let dyn_fn = filter.as_dyn().expect("closure filter should return Some");
        assert!(!dyn_fn(10), "dyn closure should reject boundary 10");
        assert!(dyn_fn(11), "dyn closure should accept 11");
    }
}
