#![allow(clippy::indexing_slicing, reason = "tests")]
use approx::assert_relative_eq;
use commander_tournament_core::{
    player::{
        PlayerId,
        color::{ColorIdentity, MtgColor},
    },
    tournament::Tournament,
};
use itertools::Itertools;

mod aggregated_identity {

    use super::*;

    #[test]
    fn includes_present_identities() {
        let mut tourn = Tournament::new();
        let agg = tourn.analytics().aggregated_identity_stats();
        assert!(!agg.contains_key(&ColorIdentity::BLACK));
        assert!(!agg.contains_key(&ColorIdentity::BLUE));

        tourn
            .register_debug_player_info(|info| info.with_color_identity(ColorIdentity::BLACK))
            .unwrap();
        let agg = tourn.analytics().aggregated_identity_stats();
        assert!(agg.contains_key(&ColorIdentity::BLACK));
        assert!(!agg.contains_key(&ColorIdentity::BLUE));

        tourn
            .register_debug_player_info(|info| info.with_color_identity(ColorIdentity::BLUE))
            .unwrap();
        let agg = tourn.analytics().aggregated_identity_stats();
        assert!(agg.contains_key(&ColorIdentity::BLACK));
        assert!(agg.contains_key(&ColorIdentity::BLUE));
    }

    #[test]
    fn averages_elo() {
        let mut tourn = Tournament::new();
        let id_loser = tourn.register_debug_player().unwrap();
        let [id_high, id_base] = tourn
            .register_debug_players_info(|info| info.with_color_identity(ColorIdentity::SELESNYA))
            .unwrap();

        {
            let matchup = tourn
                .create_match([id_high, id_loser, id_loser, id_loser])
                .unwrap();
            let record = matchup.record(id_high).unwrap();
            tourn.record_game(record).unwrap();
        }

        let high_elo = tourn.get_player_or_default_stats(id_high).elo();
        let avg_elo = tourn.get_player_or_default_stats(id_base).elo();

        let target_elo = f64::midpoint(high_elo, avg_elo);

        let agg = tourn.analytics().aggregated_identity_stats();
        let agg_stats = &agg[&ColorIdentity::SELESNYA];
        let agg_stats_elo = agg_stats.avg_elo().unwrap();
        assert_relative_eq!(agg_stats_elo, target_elo);
    }

    #[test]
    fn filters_pool() {
        let mut tourn = Tournament::new();
        let [id_high, id_low] = tourn
            .register_debug_players_info(|info| info.with_color_identity(ColorIdentity::GRIXIS))
            .unwrap();

        {
            let matchup = tourn.create_match([id_high, id_low, id_low, id_low]).unwrap();
            let record = matchup.record(id_high).unwrap();
            tourn.record_game(record).unwrap();
        }

        let expected_elo = tourn.get_player_or_default_stats(id_high).elo();

        let analytics = tourn.analytics().with_pool(|id| id != id_low);
        let agg = analytics.aggregated_identity_stats();
        let stats = &agg[&ColorIdentity::GRIXIS];
        let elo = stats.avg_elo().unwrap();
        assert_relative_eq!(elo, expected_elo);
    }
}

mod player_vs_player_performance {

    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn include_only_played() {
        let mut tourn = Tournament::new();
        let [id_target, id_active, id_hidden] = tourn.register_debug_players().unwrap();

        {
            let matchup = tourn
                .create_match([id_target, id_active, id_active, id_active])
                .unwrap();
            let record = matchup.record(id_target).unwrap();
            tourn.record_game(record).unwrap();
        }

        let analytics = tourn.analytics();

        let perfs = analytics
            .player_vs_player_performance(id_target)
            .unwrap()
            .collect_vec();

        let ids = perfs.iter().map(|(p, _)| p.id()).collect::<BTreeSet<PlayerId>>();

        assert!(ids.contains(&id_active));
        assert!(!ids.contains(&id_hidden));
    }

    #[test]
    fn filter_pool() {
        let mut tourn = Tournament::new();
        let [id_target, id_active, id_hidden] = tourn.register_debug_players().unwrap();

        for id in [id_active, id_hidden] {
            let matchup = tourn.create_match([id_target, id, id, id]).unwrap();
            let record = matchup.record(id_target).unwrap();
            tourn.record_game(record).unwrap();
        }

        let analytics = tourn.analytics().with_pool(|id| id != id_hidden);

        let perfs = analytics
            .player_vs_player_performance(id_target)
            .unwrap()
            .collect_vec();

        let ids = perfs.iter().map(|(p, _)| p.id()).collect::<BTreeSet<PlayerId>>();

        assert!(ids.contains(&id_active));
        assert!(!ids.contains(&id_hidden));
    }
}

mod pool_filtering_and_matchups {

    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn validated_pool_and_chained_filters() {
        let mut tourn = Tournament::new();
        let [p1, p2, p3, p4] = tourn.register_debug_players().unwrap();

        let all_ids: BTreeSet<PlayerId> = tourn.analytics().validated_pool().collect();
        assert_eq!(all_ids, BTreeSet::from([p1, p2, p3, p4]));

        let filtered_ids: BTreeSet<PlayerId> = tourn
            .analytics()
            .filter_pool(|id| id != p1)
            .filter_pool(|id| id != p4)
            .validated_pool()
            .collect();
        assert_eq!(filtered_ids, BTreeSet::from([p2, p3]));

        let replaced_then_filtered: BTreeSet<PlayerId> = tourn
            .analytics()
            .filter_pool(|id| id != p1)
            .with_pool(|id| id == p1 || id == p2)
            .filter_pool(|id| id != p2)
            .validated_pool()
            .collect();
        assert_eq!(replaced_then_filtered, BTreeSet::from([p1]));
    }

    #[test]
    fn aggregated_color_stats_respects_filter_pool() {
        let mut tourn = Tournament::new();
        let id_simic = tourn
            .register_debug_player_info(|info| info.with_color_identity(ColorIdentity::SIMIC))
            .unwrap();
        let id_gruul = tourn
            .register_debug_player_info(|info| info.with_color_identity(ColorIdentity::GRUUL))
            .unwrap();
        let id_mono_blue = tourn
            .register_debug_player_info(|info| info.with_color_identity(ColorIdentity::BLUE))
            .unwrap();
        let id_mono_black = tourn
            .register_debug_player_info(|info| info.with_color_identity(ColorIdentity::BLACK))
            .unwrap();

        let matchup = tourn
            .create_match([id_simic, id_gruul, id_mono_blue, id_mono_black])
            .unwrap();
        let record = matchup.record(id_simic).unwrap();
        tourn.record_game(record).unwrap();

        let full_colors = tourn.analytics().aggregated_color_stats();
        assert_eq!(full_colors[&MtgColor::Green].games(), 2);
        assert_eq!(full_colors[&MtgColor::Blue].games(), 2);
        assert_eq!(full_colors[&MtgColor::Red].games(), 1);
        assert_eq!(full_colors[&MtgColor::Black].games(), 1);

        let filtered_colors = tourn
            .analytics()
            .filter_pool(|id| id != id_gruul && id != id_mono_black)
            .aggregated_color_stats();
        assert_eq!(filtered_colors[&MtgColor::Green].games(), 1);
        assert_eq!(filtered_colors[&MtgColor::Blue].games(), 2);
        assert!(!filtered_colors.contains_key(&MtgColor::Red));
        assert!(!filtered_colors.contains_key(&MtgColor::Black));
    }

    #[test]
    fn identity_and_color_vs_matchups_respect_pool() {
        let mut tourn = Tournament::new();
        let id_simic = tourn
            .register_debug_player_info(|info| info.with_color_identity(ColorIdentity::SIMIC))
            .unwrap();
        let id_rakdos = tourn
            .register_debug_player_info(|info| info.with_color_identity(ColorIdentity::RAKDOS))
            .unwrap();
        let id_white = tourn
            .register_debug_player_info(|info| info.with_color_identity(ColorIdentity::WHITE))
            .unwrap();
        let id_white_excluded = tourn
            .register_debug_player_info(|info| info.with_color_identity(ColorIdentity::WHITE))
            .unwrap();

        let matchup = tourn
            .create_match([id_simic, id_rakdos, id_white, id_white_excluded])
            .unwrap();
        let record = matchup.record(id_simic).unwrap();
        tourn.record_game(record).unwrap();

        // Unfiltered: Simic beat Rakdos, White, White
        let id_vs_id = tourn
            .analytics()
            .identity_vs_identity_performance(ColorIdentity::SIMIC);
        assert_eq!(id_vs_id[&ColorIdentity::RAKDOS].wins(), 1);
        assert_eq!(id_vs_id[&ColorIdentity::WHITE].wins(), 2);

        let id_vs_color = tourn
            .analytics()
            .identity_vs_color_performance(ColorIdentity::SIMIC);
        assert_eq!(id_vs_color[&MtgColor::Red].wins(), 1);
        assert_eq!(id_vs_color[&MtgColor::Black].wins(), 1);
        assert_eq!(id_vs_color[&MtgColor::White].wins(), 2);

        let color_vs_color = tourn.analytics().color_vs_color_performance(MtgColor::Green);
        assert_eq!(color_vs_color[&MtgColor::White].wins(), 2);
        assert_eq!(color_vs_color[&MtgColor::Red].wins(), 1);

        // Filtered: exclude id_white_excluded
        let filtered = tourn.analytics().with_pool(|id| id != id_white_excluded);
        let filtered_id_vs_id = filtered.identity_vs_identity_performance(ColorIdentity::SIMIC);
        assert_eq!(filtered_id_vs_id[&ColorIdentity::WHITE].wins(), 1);

        let filtered_id_vs_color = filtered.identity_vs_color_performance(ColorIdentity::SIMIC);
        assert_eq!(filtered_id_vs_color[&MtgColor::White].wins(), 1);

        let filtered_color_vs_color = filtered.color_vs_color_performance(MtgColor::Green);
        assert_eq!(filtered_color_vs_color[&MtgColor::White].wins(), 1);
        assert_eq!(filtered_color_vs_color[&MtgColor::Black].wins(), 1);
    }
}
