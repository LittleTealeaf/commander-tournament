use core::fmt::Display;

use serde::{Deserialize, Serialize};

use crate::{
    player::{info::PlayerInfo, stats::PlayerStats},
    tournament::Tournament,
};

pub mod bracket;
pub mod color;
pub mod info;
pub mod stats;

/**
 * Identifies a unique player. The specific implementation may vary.
 */
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Serialize,
    Deserialize,
    Ord,
    PartialOrd,
    Default,
    derive_more::Display,
)]
#[serde(transparent)]
pub struct PlayerId(pub(crate) u32);

/**
 * Represents a reference to a registered player.
 */
#[derive(Clone, Copy, PartialEq, Debug, getset::CopyGetters)]
pub struct RegisteredPlayer<'a> {
    #[getset(get_copy = "pub")]
    id: PlayerId,
    #[getset(get_copy = "pub")]
    info: &'a PlayerInfo,
    #[getset(get_copy = "pub")]
    stats: &'a PlayerStats,
}

impl<'a> RegisteredPlayer<'a> {
    pub(crate) const fn new(id: PlayerId, info: &'a PlayerInfo, stats: &'a PlayerStats) -> Self {
        Self { id, info, stats }
    }
}

impl Display for RegisteredPlayer<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}", self.info.display_name())
    }
}

#[derive(Clone, Copy, Debug, getset::CopyGetters)]
pub struct LazyRegisteredPlayer<'a> {
    #[getset(get_copy = "pub")]
    id: PlayerId,
    #[getset(get_copy = "pub")]
    info: &'a PlayerInfo,
    tourn: &'a Tournament,
}

impl<'a> LazyRegisteredPlayer<'a> {
    pub(crate) const fn new(id: PlayerId, info: &'a PlayerInfo, tourn: &'a Tournament) -> Self {
        Self { id, info, tourn }
    }

    #[must_use]
    pub fn stats(&self) -> &'a PlayerStats {
        self.tourn.get_player_or_default_stats(self.id)
    }
}

impl<'a> From<LazyRegisteredPlayer<'a>> for RegisteredPlayer<'a> {
    fn from(value: LazyRegisteredPlayer<'a>) -> Self {
        Self {
            id: value.id,
            info: value.info,
            stats: value.stats(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::tournament::Tournament;

    use super::*;

    #[test]
    fn display() {
        let info = PlayerInfo::new("test".to_owned());
        let mut t = Tournament::new();
        let id = t.register_player(info).unwrap();
        let rg_pl = t.get_registered_player(id).unwrap();
        assert_eq!("test", format!("{rg_pl}"));
    }

    #[test]
    fn display_precon() {
        let mut info = PlayerInfo::new("test".to_owned());
        info.set_is_precon(true);
        let expected = info.display_name();
        let mut t = Tournament::new();
        let id = t.register_player(info).unwrap();
        let rg_pl = t.get_registered_player(id).unwrap();
        assert_eq!(expected, format!("{rg_pl}"));
    }
}
