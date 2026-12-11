use backwards_compat::backwards_compat;

#[derive(Debug, Clone, PartialEq)]
#[backwards_compat(
    versions(
        2 | _: Self
    )
)]
#[serde(default)]
pub struct MatchmakerConfig {
    pub elo_range: f64,
    pub min_pool_size: usize,
    pub repeat_penalty: f64,
    /// All calibration is done with absolute nearest neighbors
    #[serde(alias = "calibrate_with_elo")]
    pub strict_calibrate: bool,
    pub max_precon: usize,
    /// Only effective when `strict_calibrate` is false
    pub max_unranked: usize,
    /// Re-Orders players to the spot that they've played the least
    pub reorder_players: bool,
    /// Only effective when `reorder_players` is true.
    /// Players with a larger difference between their most and least played seats select first.
    pub prioritize_seat_imbalance: bool,
}

impl Default for MatchmakerConfig {
    fn default() -> Self {
        Self {
            elo_range: 75f64,
            min_pool_size: 5,
            repeat_penalty: 15f64,
            strict_calibrate: true,
            max_precon: 2,
            max_unranked: 1,
            reorder_players: true,
            prioritize_seat_imbalance: true,
        }
    }
}
