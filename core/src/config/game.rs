use backwards_compat::backwards_compat;

#[derive(Debug, Clone, PartialEq)]
#[backwards_compat(
    versions(
        2 | _: Self
    )
)]
#[serde(default)]
pub struct GameConfig {
    #[serde(alias = "starting_elo")]
    pub initial_elo: f64,
    pub logistic_scale: f64,
    pub initial_k: f64,
    pub base_k: f64,
    pub calibration_games: u32,
    pub momentum_alpha: f64,
    pub momentum_k: f64,
    pub momentum_wins: i32,
    pub momentum_losses: i32,
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            initial_elo: 1500.0,
            logistic_scale: 400.0,
            initial_k: 24.0,
            base_k: 12.0,
            calibration_games: 15,
            momentum_alpha: 0.25,
            momentum_k: 18.0,
            momentum_wins: 4,
            momentum_losses: 7,
        }
    }
}
