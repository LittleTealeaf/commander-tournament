use commander_tournament_core::player::info::PlayerInfo;

const PLAYER_INFO: PlayerInfo = PlayerInfo::new(String::new());
const TEST_MOXFIELD_ID: &str = "BtCcQ8eWg0uT8n4fFPK3Xg";

mod name {
    use super::*;
    #[test]
    fn new_name() {
        let name = "hello".to_owned();
        let info = PlayerInfo::new(name);
        assert_eq!("hello", info.name());
    }

    #[test]
    fn set_name() {
        let mut info = PLAYER_INFO;
        assert_ne!(info.name(), "hello");
        info.set_name("hello".to_owned());
        assert_eq!(info.name(), "hello");
    }
}

mod display_name {
    use super::*;

    #[test]
    fn defaults_to_name() {
        let name = "hello".to_owned();
        let mut info = PlayerInfo::new(name);
        info.set_is_precon(false);
        assert_eq!("hello", info.display_name());
    }

    #[test]
    fn precon_has_suffix() {
        let name = "hello".to_owned();
        let mut info = PlayerInfo::new(name);
        info.set_is_precon(true);
        assert_eq!("hello (Precon)", info.display_name());
    }
}

mod description {
    use super::*;

    #[test]
    fn default_is_empty() {
        assert_eq!(PLAYER_INFO.description(), "");
    }

    #[test]
    fn set_description() {
        let desc = "DESCRIPTION";
        let mut info = PLAYER_INFO;
        info.set_description(desc.to_owned());
        assert_eq!(info.description(), desc);
    }

    #[test]
    fn with_description() {
        let desc = "DESCRIPTION";
        let info = PLAYER_INFO.with_description(desc.to_owned());
        assert_eq!(info.description(), desc);
    }
}

mod moxfield_id {
    use super::*;

    #[test]
    fn none_by_default() {
        assert!(PLAYER_INFO.moxfield_id().is_none());
    }

    #[test]
    fn link_returns_none() {
        assert!(PLAYER_INFO.moxfield_link().is_none());
    }

    #[test]
    fn goldfish_returns_none() {
        assert!(PLAYER_INFO.moxfield_goldfish_link().is_none());
    }

    #[test]
    fn accepts_ids() {
        let mut info = PLAYER_INFO;
        info.set_moxfield_id(TEST_MOXFIELD_ID.to_owned());
        assert!(info.moxfield_id().is_some());
    }

    #[test]
    fn accepts_deck_links() {
        let mut info = PLAYER_INFO;
        info.set_moxfield_id(format!("https://moxfield.com/decks/{TEST_MOXFIELD_ID}"));
        assert!(info.moxfield_id().is_some());
    }

    #[test]
    fn accepts_goldfish_links() {
        let mut info = PLAYER_INFO;
        info.set_moxfield_id(format!("https://moxfield.com/decks/{TEST_MOXFIELD_ID}/goldfish"));
        assert!(info.moxfield_id().is_some());
    }

    #[test]
    fn returns_link() {
        let mut info = PLAYER_INFO;
        info.set_moxfield_id(format!("https://moxfield.com/decks/{TEST_MOXFIELD_ID}"));
        assert!(info.moxfield_link().is_some());
    }

    #[test]
    fn returns_goldfish_link() {
        let mut info = PLAYER_INFO;
        info.set_moxfield_id(format!("https://moxfield.com/decks/{TEST_MOXFIELD_ID}"));
        assert!(info.moxfield_goldfish_link().is_some());
    }

    #[test]
    fn clear_id() {
        let mut info = PLAYER_INFO.with_moxfield_id(TEST_MOXFIELD_ID.to_owned());
        info.clear_moxfield_id();
        assert!(info.moxfield_id().is_none());
    }
}

mod color {
    use super::*;
    use commander_tournament_core::player::color::{ColorIdentity, MtgColor};
    use strum::VariantArray;

    #[test]
    fn default_colorless() {
        assert_eq!(PLAYER_INFO.color_identity(), ColorIdentity::COLORLESS);
    }

    #[test]
    fn set_color_identity() {
        let mut info = PLAYER_INFO;
        for identity in ColorIdentity::IDENTITIES {
            info.set_color_identity(identity);
            assert_eq!(info.color_identity(), identity);
        }
    }

    #[test]
    fn with_color_identity() {
        for identity in ColorIdentity::IDENTITIES {
            assert_eq!(
                PLAYER_INFO.with_color_identity(identity).color_identity(),
                identity
            );
        }
    }

    #[test]
    fn add_color() {
        for identity in ColorIdentity::IDENTITIES {
            for &color in MtgColor::VARIANTS {
                let expected = identity + color;
                let mut info = PLAYER_INFO;
                info.set_color_identity(identity);
                info.add_color(color);
                assert_eq!(info.color_identity(), expected);
            }
        }
    }

    #[test]
    fn remove_color() {
        for identity in ColorIdentity::IDENTITIES {
            for &color in MtgColor::VARIANTS {
                let expected = identity - color;
                let mut info = PLAYER_INFO;
                info.set_color_identity(identity);
                info.remove_color(color);
                assert_eq!(info.color_identity(), expected);
            }
        }
    }

    #[test]
    fn toggle_color() {
        for identity in ColorIdentity::IDENTITIES {
            let mut info = PLAYER_INFO.with_color_identity(identity);
            for &color in MtgColor::VARIANTS {
                let has_color = identity.has_color(color);
                let expected = if has_color {
                    identity - color
                } else {
                    identity + color
                };
                info.toggle_color(color);
                assert_eq!(info.color_identity(), expected);
                info.toggle_color(color);
                assert_eq!(info.color_identity(), identity);
            }
        }
    }
}

mod precon {
    use super::*;

    #[test]
    fn defaults_no_precon() {
        assert!(!PLAYER_INFO.is_precon());
    }

    #[test]
    fn sets_precon() {
        let mut info = PLAYER_INFO;
        assert!(!info.is_precon());
        info.set_is_precon(true);
        assert!(info.is_precon());
    }
}

mod focus {
    use super::*;

    #[test]
    fn defaults_not_focus() {
        assert!(
            !PLAYER_INFO.is_focus(),
            "const PLAYER_INFO should default to not focused"
        );
        assert!(
            !PlayerInfo::new("Atraxa".to_owned()).is_focus(),
            "PlayerInfo::new should default to not focused"
        );
        assert!(
            !PlayerInfo::default().is_focus(),
            "PlayerInfo::default should default to not focused"
        );
    }

    #[test]
    fn sets_focus() {
        let mut info = PLAYER_INFO;
        assert!(!info.is_focus(), "should start unfocused");
        info.set_is_focus(true);
        assert!(info.is_focus(), "set_is_focus(true) should enable focus");

        let built = PlayerInfo::new("Krenko".to_owned()).with_is_focus(true);
        assert!(built.is_focus(), "with_is_focus(true) should enable focus");
        assert_eq!(
            built.display_name(),
            "Krenko",
            "focus flag should not alter display_name"
        );
    }

    #[test]
    fn serde_roundtrip_and_skips_false() {
        let unfocused = PlayerInfo::new("Regular".to_owned());
        let unfocused_ron = ron::to_string(&unfocused).expect("serialize unfocused player");
        assert!(
            !unfocused_ron.contains("fc:"),
            "unfocused player should skip serializing fc field: {unfocused_ron}"
        );
        let decoded: PlayerInfo = ron::from_str(&unfocused_ron).expect("deserialize unfocused player");
        assert!(!decoded.is_focus(), "missing fc field should default to false");

        let focused = PlayerInfo::new("Focused".to_owned()).with_is_focus(true);
        let focused_ron = ron::to_string(&focused).expect("serialize focused player");
        assert!(
            focused_ron.contains("fc:true"),
            "focused player should serialize fc:true: {focused_ron}"
        );
        let decoded_focused: PlayerInfo = ron::from_str(&focused_ron).expect("deserialize focused player");
        assert!(decoded_focused.is_focus(), "roundtrip should preserve is_focus");

        let aliased: PlayerInfo =
            ron::from_str("(name:\"Aliased\",focus:true)").expect("deserialize focus alias");
        assert!(
            aliased.is_focus(),
            "serde alias 'focus' should deserialize as true"
        );
    }
}

mod tags {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn new_starts_with_empty_tags() {
        let info = PlayerInfo::new("Atraxa".to_owned());
        assert!(
            info.tags().is_empty(),
            "PlayerInfo::new should start with empty tags"
        );
        assert!(
            PLAYER_INFO.tags().is_empty(),
            "const PLAYER_INFO should start with empty tags"
        );
        assert!(
            PlayerInfo::default().tags().is_empty(),
            "PlayerInfo::default should start with empty tags"
        );
    }

    #[test]
    fn add_tag_inserts_and_trims_whitespace() {
        let mut info = PLAYER_INFO;
        assert!(info.add_tag("Combo"), "adding a valid tag should return true");
        assert!(
            info.add_tag("  Stax\t\n ".to_owned()),
            "adding a tag with surrounding whitespace should return true"
        );
        assert_eq!(
            info.tags(),
            &BTreeSet::from(["Combo".to_owned(), "Stax".to_owned()]),
            "tags should contain trimmed values"
        );
    }

    #[test]
    fn add_tag_rejects_empty_and_whitespace_only() {
        let mut info = PLAYER_INFO;
        assert!(!info.add_tag(""), "empty tag should be rejected");
        assert!(!info.add_tag("   "), "spaces-only tag should be rejected");
        assert!(
            !info.add_tag("\t\n\r "),
            "mixed whitespace-only tag should be rejected"
        );
        assert!(info.tags().is_empty(), "rejected tags should not be inserted");
    }

    #[test]
    fn add_tag_deduplicates_case_insensitively_preserving_first_casing() {
        let mut info = PLAYER_INFO;
        assert!(info.add_tag("Graveyard"), "initial tag insertion should succeed");
        assert!(!info.add_tag("Graveyard"), "exact duplicate should be rejected");
        assert!(
            !info.add_tag("graveyard"),
            "lowercase duplicate should be rejected"
        );
        assert!(
            !info.add_tag("GRAVEYARD"),
            "uppercase duplicate should be rejected"
        );
        assert!(
            !info.add_tag("  gRaVeYaRd  "),
            "trimmed case-insensitive duplicate should be rejected"
        );
        assert_eq!(
            info.tags(),
            &BTreeSet::from(["Graveyard".to_owned()]),
            "original casing should be preserved"
        );
    }

    #[test]
    fn has_tag_checks_exact_membership() {
        let info = PLAYER_INFO.with_tags(["Voltron", "Artifacts"]);
        assert!(info.has_tag("Voltron"), "present tag should return true");
        assert!(info.has_tag("Artifacts"), "second present tag should return true");
        assert!(
            !info.has_tag("voltron"),
            "different casing should not match has_tag"
        );
        assert!(!info.has_tag("Combo"), "absent tag should return false");
    }

    #[test]
    fn remove_tag_removes_existing_and_returns_status() {
        let mut info = PLAYER_INFO.with_tags(["Tribal", "Tokens"]);
        assert!(
            info.remove_tag("Tribal"),
            "removing existing tag should return true"
        );
        assert!(!info.has_tag("Tribal"), "removed tag should no longer be present");
        assert!(
            !info.remove_tag("Tribal"),
            "removing already-removed tag should return false"
        );
        assert!(
            !info.remove_tag("tokens"),
            "removing with mismatched casing should return false"
        );
        assert_eq!(
            info.tags(),
            &BTreeSet::from(["Tokens".to_owned()]),
            "unremoved tags should remain intact"
        );
    }

    #[test]
    fn set_tags_replaces_and_normalizes_tags() {
        let mut info = PLAYER_INFO.with_tags(["OldTag"]);
        info.set_tags(["  Control  ", "", "   ", "control", "CONTROL", "Ramp", "  ramp\n"]);
        assert_eq!(
            info.tags(),
            &BTreeSet::from(["Control".to_owned(), "Ramp".to_owned()]),
            "set_tags should clear previous tags and normalize new ones"
        );

        info.set_tags(Vec::<String>::new());
        assert!(
            info.tags().is_empty(),
            "set_tags with empty iterator should clear all tags"
        );
    }

    #[test]
    fn with_tags_builds_player_info_with_normalized_tags() {
        let info = PlayerInfo::new("Kinnan".to_owned()).with_tags(["Combo", "  Big Mana ", "combo", ""]);
        assert_eq!(info.name(), "Kinnan", "with_tags should preserve other fields");
        assert_eq!(
            info.tags(),
            &BTreeSet::from(["Big Mana".to_owned(), "Combo".to_owned()]),
            "with_tags should normalize and store tags"
        );

        let cleared = info.with_tags(core::iter::empty::<&str>());
        assert!(
            cleared.tags().is_empty(),
            "with_tags with empty iterator should replace existing tags"
        );
    }
}
