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
        _: UnversionedMatchmakerConfig => 2,
        2: Self
    )
)]
pub struct MatchmakerConfig {
    pub elo_range: f64,
    pub min_pool_size: usize,
    pub repeat_penalty: f64,
    /// All calibration is done with absolute nearest neighbors
    pub strict_calibrate: bool,
    pub max_precon: usize,
    /// Only effective when `strict_calibrate` is false
    pub max_unranked: usize,
}

impl Default for MatchmakerConfig {
    fn default() -> Self {
        DEFAULT
    }
}

#[serde_inline_default]
#[derive(serde::Deserialize)]
struct UnversionedMatchmakerConfig {
    elo_range: f64,
    min_pool_size: usize,
    #[serde_inline_default(DEFAULT.max_unranked)]
    max_unranked: usize,
    #[serde_inline_default(DEFAULT.max_precon)]
    max_precon: usize,
    #[serde_inline_default(DEFAULT.strict_calibrate)]
    #[serde(alias = "calibrate_with_elo")]
    strict_calibrate: bool,
}

impl From<UnversionedMatchmakerConfig> for MatchmakerConfig {
    #[cold]
    fn from(value: UnversionedMatchmakerConfig) -> Self {
        Self {
            elo_range: value.elo_range,
            min_pool_size: value.min_pool_size,
            repeat_penalty: DEFAULT.repeat_penalty,
            strict_calibrate: value.strict_calibrate,
            max_precon: value.max_precon,
            max_unranked: value.max_unranked,
        }
    }
}
