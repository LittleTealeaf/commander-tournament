#[derive(
    Debug,
    Copy,
    Clone,
    PartialEq,
    Eq,
    derive_more::Display,
    Default,
    strum::VariantArray,
    serde::Serialize,
    serde::Deserialize,
)]
pub enum NextPlayerMode {
    #[display("Default")]
    #[default]
    /// Default:
    /// - If there are players in calibration, selects the player with the least games
    /// - Otherwise grabs the player who has not played the longest
    Default,
    /// Least number of games played
    #[display("Least Games")]
    LeastGames,
    /// Player who has not played the longest
    #[display("Longest Break")]
    LongestBreak,
}
