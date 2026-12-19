#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    serde::Serialize,
    serde::Deserialize,
    strum::VariantArray,
    derive_more::Display,
)]
pub enum Bracket {
    #[serde(rename = "1", alias = "Exhibition")]
    #[display("Bracket 1: Exhibition")]
    Exhibition = 1,
    #[serde(rename = "2", alias = "Battlecruiser", alias = "Core")]
    #[display("Bracket 2: Battlecruiser")]
    Battlecruiser = 2,
    #[serde(rename = "3", alias = "Clash", alias = "Upgraded")]
    #[display("Bracket 3: Clash")]
    Clash = 3,
    #[serde(rename = "4", alias = "HighPower", alias = "High-Power", alias = "Optimized")]
    #[display("Bracket 4: High-Power")]
    HighPower = 4,
    #[serde(rename = "5", alias = "Unlimited", alias = "Cedh")]
    #[display("Bracket 5: Unlimited")]
    Unlimited = 5,
}

impl Bracket {
    #[must_use]
    pub const fn number(self) -> u8 {
        self as u8
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Exhibition => "Exhibition",
            Self::Battlecruiser => "Battlecruiser",
            Self::Clash => "Clash",
            Self::HighPower => "High-Power",
            Self::Unlimited => "Unlimited",
        }
    }

    #[must_use]
    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Exhibition => "B1 · Exhibition",
            Self::Battlecruiser => "B2 · Battlecruiser",
            Self::Clash => "B3 · Clash",
            Self::HighPower => "B4 · High-Power",
            Self::Unlimited => "B5 · Unlimited",
        }
    }

    #[must_use]
    pub const fn from_number(number: u8) -> Option<Self> {
        match number {
            1 => Some(Self::Exhibition),
            2 => Some(Self::Battlecruiser),
            3 => Some(Self::Clash),
            4 => Some(Self::HighPower),
            5 => Some(Self::Unlimited),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use strum::VariantArray;

    use super::*;

    #[test]
    fn bracket_numbers_roundtrip() {
        for (idx, &bracket) in Bracket::VARIANTS.iter().enumerate() {
            let expected = u8::try_from(idx + 1).expect("bracket index fits in u8");
            assert_eq!(bracket.number(), expected);
            assert_eq!(Bracket::from_number(expected), Some(bracket));
        }
        assert_eq!(Bracket::from_number(0), None);
        assert_eq!(Bracket::from_number(6), None);
    }

    #[test]
    fn bracket_ordering() {
        assert!(Bracket::Exhibition < Bracket::Battlecruiser);
        assert!(Bracket::Battlecruiser < Bracket::Clash);
        assert!(Bracket::Clash < Bracket::HighPower);
        assert!(Bracket::HighPower < Bracket::Unlimited);
    }

    #[test]
    fn bracket_display_and_labels() {
        assert_eq!(Bracket::Exhibition.to_string(), "Bracket 1: Exhibition");
        assert_eq!(Bracket::Battlecruiser.to_string(), "Bracket 2: Battlecruiser");
        assert_eq!(Bracket::Clash.to_string(), "Bracket 3: Clash");
        assert_eq!(Bracket::HighPower.to_string(), "Bracket 4: High-Power");
        assert_eq!(Bracket::Unlimited.to_string(), "Bracket 5: Unlimited");

        assert_eq!(Bracket::Exhibition.short_label(), "B1 · Exhibition");
        assert_eq!(Bracket::Battlecruiser.short_label(), "B2 · Battlecruiser");
        assert_eq!(Bracket::Clash.short_label(), "B3 · Clash");
        assert_eq!(Bracket::HighPower.short_label(), "B4 · High-Power");
        assert_eq!(Bracket::Unlimited.short_label(), "B5 · Unlimited");
    }

    #[test]
    fn bracket_serde_numbers_and_aliases() {
        for (expected, canonical, aliases) in [
            (Bracket::Exhibition, "r#1", ["Exhibition"].as_slice()),
            (
                Bracket::Battlecruiser,
                "r#2",
                ["Battlecruiser", "Core"].as_slice(),
            ),
            (Bracket::Clash, "r#3", ["Clash", "Upgraded"].as_slice()),
            (
                Bracket::HighPower,
                "r#4",
                ["HighPower", "r#High-Power", "Optimized"].as_slice(),
            ),
            (Bracket::Unlimited, "r#5", ["Unlimited", "Cedh"].as_slice()),
        ] {
            let serialized = ron::to_string(&expected).expect("serialize bracket");
            assert_eq!(serialized, canonical);
            let roundtrip: Bracket = ron::from_str(canonical).expect("deserialize canonical bracket");
            assert_eq!(roundtrip, expected);
            for alias in aliases {
                let parsed: Bracket = ron::from_str(alias).expect("deserialize bracket alias");
                assert_eq!(parsed, expected);
            }
        }
    }
}
