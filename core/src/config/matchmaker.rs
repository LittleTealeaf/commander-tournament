use backwards_compat::backwards_compat;
use serde_inline_default::serde_inline_default;

const DEFAULT: MatchmakerConfig = MatchmakerConfig {
    elo_range: 75f64,
    min_pool_size: 5,
    repeat_penalty: 15f64,
    strict_calibrate: true,
    max_precon: 2,
    max_unranked: 1,
};

#[serde_inline_default]
#[derive(Debug, Clone, PartialEq)]
#[backwards_compat(
    versions(
        2 | _: Self
    )
)]
pub struct MatchmakerConfig {
    pub elo_range: f64,
    pub min_pool_size: usize,
    #[serde_inline_default(DEFAULT.repeat_penalty)]
    pub repeat_penalty: f64,
    /// All calibration is done with absolute nearest neighbors
    #[serde_inline_default(DEFAULT.strict_calibrate)]
    #[serde(alias = "calibrate_with_elo")]
    pub strict_calibrate: bool,
    #[serde_inline_default(DEFAULT.max_precon)]
    pub max_precon: usize,
    /// Only effective when `strict_calibrate` is false
    #[serde_inline_default(DEFAULT.max_unranked)]
    pub max_unranked: usize,
}

impl Default for MatchmakerConfig {
    fn default() -> Self {
        DEFAULT
    }
}
