use backwards_compat::backwards_compat;

use crate::game::POD_SIZE;

#[derive(Debug, serde::Deserialize)]
#[serde(default)]
struct RawGameConfig {
    #[serde(alias = "starting_elo")]
    initial_elo: f64,
    logistic_scale: f64,
    initial_k: f64,
    base_k: f64,
    calibration_games: u32,
    momentum_alpha: f64,
    momentum_k: f64,
    momentum_wins: i32,
    momentum_losses: i32,
}

impl Default for RawGameConfig {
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

impl From<RawGameConfig> for GameConfig {
    fn from(value: RawGameConfig) -> Self {
        let RawGameConfig {
            initial_elo,
            logistic_scale,
            initial_k,
            base_k,
            calibration_games,
            momentum_alpha,
            momentum_k,
            momentum_wins,
            momentum_losses,
        } = value;
        let (momentum_ref_win, momentum_ref_loss) =
            calc_momentum_refs(momentum_alpha, momentum_wins, momentum_losses);
        let exponential_scale = calc_exponential_scale(logistic_scale);
        Self {
            initial_elo,
            logistic_scale,
            initial_k,
            base_k,
            calibration_games,
            momentum_alpha,
            momentum_k,
            momentum_wins,
            momentum_losses,
            momentum_ref_win,
            momentum_ref_loss,
            exponential_scale,
        }
    }
}

#[derive(Debug, Clone, PartialEq, getset::CopyGetters, getset::WithSetters, getset::Setters)]
#[backwards_compat(
    versions(
        2 | _: Self
    )
)]
#[serde(from = "RawGameConfig")]
#[get_copy = "pub"]
pub struct GameConfig {
    #[getset(set = "pub", set_with = "pub")]
    initial_elo: f64,

    logistic_scale: f64,

    #[getset(set = "pub", set_with = "pub")]
    initial_k: f64,

    #[getset(set = "pub", set_with = "pub")]
    base_k: f64,

    #[getset(set = "pub", set_with = "pub")]
    calibration_games: u32,

    momentum_alpha: f64,

    #[getset(set = "pub", set_with = "pub")]
    momentum_k: f64,

    momentum_wins: i32,

    momentum_losses: i32,

    #[serde(skip)]
    momentum_ref_win: f64,

    #[serde(skip)]
    momentum_ref_loss: f64,

    #[serde(skip)]
    exponential_scale: f64,
}

impl Default for GameConfig {
    fn default() -> Self {
        RawGameConfig::default().into()
    }
}

impl GameConfig {
    pub const fn set_logistic_scale(&mut self, value: f64) {
        self.logistic_scale = value;
        self.exponential_scale = calc_exponential_scale(value);
    }

    pub fn set_momentum_alpha(&mut self, value: f64) {
        self.momentum_alpha = value;
        self.update_momentum_refs();
    }

    pub fn set_momentum_wins(&mut self, value: i32) {
        self.momentum_wins = value;
        self.update_momentum_refs();
    }

    pub fn set_momentum_losses(&mut self, value: i32) {
        self.momentum_losses = value;
        self.update_momentum_refs();
    }

    fn update_momentum_refs(&mut self) {
        let (win, loss) = calc_momentum_refs(self.momentum_alpha, self.momentum_wins, self.momentum_losses);
        self.momentum_ref_win = win;
        self.momentum_ref_loss = loss;
    }
}

impl GameConfig {
    #[must_use]
    pub const fn with_logistic_scale(self, value: f64) -> Self {
        Self {
            logistic_scale: value,
            exponential_scale: calc_exponential_scale(value),
            ..self
        }
    }

    #[must_use]
    pub fn with_momentum_values(self, momentum_alpha: f64, momentum_wins: i32, momentum_losses: i32) -> Self {
        let (momentum_ref_win, momentum_ref_loss) =
            calc_momentum_refs(momentum_alpha, momentum_wins, momentum_losses);

        Self {
            momentum_alpha,
            momentum_wins,
            momentum_losses,
            momentum_ref_win,
            momentum_ref_loss,
            ..self
        }
    }

    #[must_use]
    pub fn with_momentum_alpha(self, value: f64) -> Self {
        let (momentum_ref_win, momentum_ref_loss) =
            calc_momentum_refs(value, self.momentum_wins, self.momentum_losses);

        Self {
            momentum_alpha: value,
            momentum_ref_win,
            momentum_ref_loss,
            ..self
        }
    }

    #[must_use]
    pub fn with_momentum_wins(self, value: i32) -> Self {
        let (momentum_ref_win, momentum_ref_loss) =
            calc_momentum_refs(self.momentum_alpha, value, self.momentum_losses);

        Self {
            momentum_wins: value,
            momentum_ref_win,
            momentum_ref_loss,
            ..self
        }
    }

    #[must_use]
    pub fn with_momentum_losses(self, value: i32) -> Self {
        let (momentum_ref_win, momentum_ref_loss) =
            calc_momentum_refs(self.momentum_alpha, self.momentum_wins, value);

        Self {
            momentum_losses: value,
            momentum_ref_win,
            momentum_ref_loss,
            ..self
        }
    }
}

const fn calc_exponential_scale(logistic_scale: f64) -> f64 {
    core::f64::consts::LN_10 / logistic_scale
}

/// returns (Wins, Loss)
fn calc_momentum_refs(alpha: f64, momentum_wins: i32, momentum_losses: i32) -> (f64, f64) {
    #[allow(clippy::cast_precision_loss, reason = "Precision not needed")]
    const P_EVEN: f64 = 1.0 / POD_SIZE as f64;
    let alpha = alpha.clamp(0.0, 1.0);
    let decay = 1.0 - alpha;

    (
        (1.0 - P_EVEN) * (1.0 - decay.powi(momentum_wins)),
        P_EVEN * (1.0 - decay.powi(momentum_losses)),
    )
}
