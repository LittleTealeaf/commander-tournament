use backwards_compat::backwards_compat;

use crate::game::POD_SIZE;
use paste::paste;

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct ConfigValues {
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

impl Default for ConfigValues {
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

impl From<ConfigValues> for GameConfig {
    fn from(value: ConfigValues) -> Self {
        let (momentum_ref_win, momentum_ref_loss) =
            calc_momentum_refs(value.momentum_alpha, value.momentum_wins, value.momentum_losses);
        let exponential_scale = calc_exponential_scale(value.logistic_scale);
        Self {
            cfg: value,
            momentum_ref_loss,
            momentum_ref_win,
            exponential_scale,
        }
    }
}

impl Default for GameConfig {
    fn default() -> Self {
        ConfigValues::default().into()
    }
}

#[derive(Debug, Clone, PartialEq, getset::CopyGetters)]
#[backwards_compat(
    versions(
        2 | _: Self
    )
)]
#[serde(from = "ConfigValues")]
pub struct GameConfig {
    #[serde(flatten)]
    cfg: ConfigValues,
    #[get_copy = "pub"]
    #[serde(skip)]
    momentum_ref_win: f64,
    #[get_copy = "pub"]
    #[serde(skip)]
    momentum_ref_loss: f64,
    #[get_copy = "pub"]
    #[serde(skip)]
    exponential_scale: f64,
}

macro_rules! impl_getset {
    ($a: ident, $t: ty) => {
        impl_getset!($a, $t, |_, _| {});
    };
    ($a: ident, $t: ty, $on_set: expr) => {
        pub const fn $a(&self) -> $t {
            self.cfg.$a
        }

        paste! {
            pub fn [<set_ $a>](&mut self, value: $t) {
                self.cfg.$a = value;
                ($on_set)(self, value);
            }
            #[must_use]
            pub fn [<with_ $a>](mut self, value: $t) -> Self {
                self.[<set_ $a>](value);
                self
            }
        }
    };
}

impl GameConfig {
    impl_getset!(initial_elo, f64);
    impl_getset!(logistic_scale, f64, |a: &mut Self, val| {
        a.exponential_scale = calc_exponential_scale(val);
    });
    impl_getset!(initial_k, f64);
    impl_getset!(base_k, f64);
    impl_getset!(calibration_games, u32);
    impl_getset!(momentum_alpha, f64, |a: &mut Self, _| a.update_momentum_refs());
    impl_getset!(momentum_k, f64);
    impl_getset!(momentum_wins, i32, |a: &mut Self, _| a.update_momentum_refs());
    impl_getset!(momentum_losses, i32, |a: &mut Self, _| a.update_momentum_refs());

    pub fn set_momentum_values(&mut self, alpha: f64, wins: i32, losses: i32) {
        self.cfg.momentum_alpha = alpha;
        self.cfg.momentum_wins = wins;
        self.cfg.momentum_losses = losses;
        self.update_momentum_refs();
    }

    #[must_use]
    pub fn with_momentum_values(mut self, alpha: f64, wins: i32, losses: i32) -> Self {
        self.set_momentum_values(alpha, wins, losses);
        self
    }

    fn update_momentum_refs(&mut self) {
        let (win, loss) = calc_momentum_refs(
            self.cfg.momentum_alpha,
            self.cfg.momentum_wins,
            self.cfg.momentum_losses,
        );
        self.momentum_ref_win = win;
        self.momentum_ref_loss = loss;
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
