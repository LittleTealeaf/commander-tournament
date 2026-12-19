use core::error::Error;
use std::collections::BTreeMap;

use backwards_compat::{BackwardsCompat, BackwardsCompatSerialize};
use commander_tournament_core::{
    analytics::{aggregate::AggregateStats, winloss::MatchPerformance},
    config::{game::GameConfig, matchmaker::MatchmakerConfig},
    game::{POD_SIZE, entry::GameEntry, next_mode::NextPlayerMode},
    player::{
        PlayerId, RegisteredPlayer,
        bracket::Bracket,
        color::{ColorIdentity, MtgColor},
        info::PlayerInfo,
    },
    tournament::Tournament,
};
use strum::VariantArray;

fn main() -> Result<(), Box<dyn Error>> {
    // 1. ColorIdentity & MtgColor operations
    let mut custom_identity = ColorIdentity::from(MtgColor::White) + MtgColor::Blue;
    custom_identity += MtgColor::Black;
    custom_identity -= MtgColor::White;
    custom_identity |= ColorIdentity::from_iter([MtgColor::Green, MtgColor::Blue]);
    let shared_colors = custom_identity & ColorIdentity::SULTAI;
    let color_letters: String = shared_colors.colors().map(MtgColor::letter).collect();
    println!(
        "Identities: total={}, custom={} ({} colors, colorless={}), shared={} ({})",
        ColorIdentity::IDENTITIES.len(),
        custom_identity,
        custom_identity.num_colors(),
        custom_identity.is_colorless(),
        shared_colors,
        color_letters,
    );

    // 2. Bracket metadata and round-trip lookup
    for &bracket in Bracket::VARIANTS {
        let roundtrip = Bracket::from_number(bracket.number());
        println!(
            "Bracket {}: {} | {} | roundtrip={:?}",
            bracket.number(),
            bracket.name(),
            bracket.short_label(),
            roundtrip,
        );
    }

    // 3. Tournament construction and configuration
    let game_config = GameConfig {
        initial_elo: 1500.0,
        logistic_scale: 400.0,
        initial_k: 28.0,
        base_k: 14.0,
        calibration_games: 6,
        momentum_alpha: 0.25,
        momentum_k: 20.0,
        momentum_wins: 4,
        momentum_losses: 6,
    };
    let matchmaker_config = MatchmakerConfig {
        elo_range: 100.0,
        min_pool_size: 5,
        repeat_penalty: 15.0,
        strict_calibrate: true,
        max_precon: 2,
        max_unranked: 2,
        reorder_players: true,
    };

    let mut tourn = Tournament::new()
        .with_game_config(game_config.clone())?
        .with_matchmaker_config(matchmaker_config.clone());
    tourn.matchmaker_config_mut().elo_range = 110.0;
    tourn.set_matchmaker_config(matchmaker_config);
    tourn.set_game_config(game_config)?;

    // 4. Registering and mutating diverse players
    let roster: [PlayerInfo; 12] = [
        PlayerInfo::new("Atraxa".to_owned())
            .with_description("Superfriends value pile".to_owned())
            .with_color_identity(ColorIdentity::WITCH)
            .with_moxfield_id("https://moxfield.com/decks/atraxa-123/primer".to_owned())
            .with_bracket(Some(Bracket::HighPower))
            .with_tags(["league", "control", "counters"]),
        PlayerInfo::new("Kinnan".to_owned())
            .with_description("Fast mana combo".to_owned())
            .with_color_identity(ColorIdentity::SIMIC)
            .with_moxfield_id("kinnan-456".to_owned())
            .with_bracket(Some(Bracket::Unlimited))
            .with_tags(["league", "combo"]),
        PlayerInfo::new("Shorikai".to_owned())
            .with_description("Artifact draw engine".to_owned())
            .with_color_identity(ColorIdentity::AZORIUS)
            .with_moxfield_id("shorikai-789".to_owned())
            .with_bracket(Some(Bracket::Clash))
            .with_tags(["league", "control", "artifacts"]),
        PlayerInfo::new("Muldrotha".to_owned())
            .with_description("Graveyard recursion".to_owned())
            .with_color_identity(ColorIdentity::SULTAI)
            .with_bracket(Some(Bracket::Clash))
            .with_tags(["league", "graveyard"]),
        PlayerInfo::new("Tymna Kraums".to_owned())
            .with_description("Blue Farm".to_owned())
            .with_color_identity(ColorIdentity::YORE)
            .with_bracket(Some(Bracket::Unlimited))
            .with_tags(["league", "combo"]),
        PlayerInfo::new("Najeela".to_owned())
            .with_description("Warrior tempo".to_owned())
            .with_color_identity(ColorIdentity::WUBRG)
            .with_bracket(Some(Bracket::HighPower))
            .with_tags(["league", "aggro"]),
        PlayerInfo::new("Henzie".to_owned())
            .with_description("Blitz toolbox".to_owned())
            .with_color_identity(ColorIdentity::JUND)
            .with_bracket(Some(Bracket::Battlecruiser))
            .with_tags(["league", "midrange"]),
        PlayerInfo::new("Pantlaza".to_owned())
            .with_description("Dinosaur discover".to_owned())
            .with_color_identity(ColorIdentity::NAYA)
            .with_is_precon(true)
            .with_bracket(Some(Bracket::Battlecruiser))
            .with_tags(["league", "precon", "tribal"]),
        PlayerInfo::new("Hakbal".to_owned())
            .with_description("Merfolk explore".to_owned())
            .with_color_identity(ColorIdentity::SIMIC)
            .with_is_precon(true)
            .with_bracket(Some(Bracket::Battlecruiser))
            .with_tags(["league", "precon", "tribal"]),
        PlayerInfo::new("Kozilek".to_owned())
            .with_description("Eldrazi ramp".to_owned())
            .with_color_identity(ColorIdentity::COLORLESS)
            .with_bracket(Some(Bracket::Exhibition))
            .with_tags(["casual", "ramp"]),
        PlayerInfo::new("Krenko".to_owned())
            .with_description("Goblin swarm".to_owned())
            .with_color_identity(ColorIdentity::RED)
            .with_bracket(Some(Bracket::Clash))
            .with_tags(["league", "aggro", "tribal"]),
        PlayerInfo::new("Retired Urza".to_owned())
            .with_description("Archived deck".to_owned())
            .with_color_identity(ColorIdentity::BLUE)
            .with_is_archived(true)
            .with_bracket(Some(Bracket::HighPower))
            .with_tags(["archived"]),
    ];

    let mut player_ids = Vec::with_capacity(roster.len());
    for info in roster {
        player_ids.push(tourn.register_player(info)?);
    }

    let [p0, p1, p2, p3, p4, p5, p6, p7, p8, p9, p10, p11] =
        <[PlayerId; 12]>::try_from(player_ids).map_err(|_| "expected exactly 12 registered players")?;

    // Exercise player info mutations, lookups, merging, and unregistration
    let extra_id = tourn.get_or_register_player("Temp Deck".to_owned())?;
    let updated_extra_id = tourn.update_or_register_player(
        PlayerInfo::new("Temp Deck".to_owned()).with_description("Updated temp".to_owned()),
    )?;
    tourn.update_player_info(&p0, |mut info| {
        info.add_color(MtgColor::Red);
        info.remove_color(MtgColor::Red);
        info.toggle_color(MtgColor::White);
        info.toggle_color(MtgColor::White);
        info.add_tag("featured");
        info.remove_tag("counters");
        info.set_moxfield_id("atraxa-updated".to_owned());
        let _links = (info.moxfield_link(), info.moxfield_goldfish_link());
        info.clear_moxfield_id();
        info.set_moxfield_id("atraxa-final".to_owned());
        info
    })?;
    let mut temp_info = tourn.require_player_info(updated_extra_id)?.clone();
    temp_info.set_tags(["temp", "cleanup"]);
    tourn.set_player_info(updated_extra_id, temp_info)?;

    // Record a game with a duplicate player, then merge into p0; also unregister a throwaway player
    let dup_id = tourn.register_player("Atraxa Typo")?;
    tourn.record_entry(GameEntry::new([dup_id, p1, p2, p3], dup_id)?)?;
    tourn.merge_player(p0, dup_id)?;
    tourn.unregister_player(extra_id)?;

    println!(
        "Players: count={}, registered(p0)={}, name={:?}, display={:?}, tags={:?}",
        tourn.players().len(),
        tourn.is_id_registered(&p0),
        tourn.get_player_name(&p0),
        tourn.get_player_display_name(&p7),
        tourn.all_tags(),
    );
    tourn.require_id_registered(p0)?;
    let _lookup_id = tourn.get_player_id(&"Atraxa".to_owned());
    let _subset_count = tourn.get_registered_players([p0, p1, p2, p3]).count();
    let _reg_p0 = tourn.get_registered_player(p0);
    let _req_p0 = tourn.require_registered_player(p0)?;
    let _lazy_count = tourn
        .lazy_registered_players()
        .map(RegisteredPlayer::from)
        .count();

    // 5. Manual match creation, updates, GameRecord inspection, GameEntry mapping, deletion
    let manual_matchup = tourn.create_match([p0, p1, p2, p3])?;
    let refreshed_matchup = tourn.update_match(&manual_matchup)?;
    println!(
        "Manual matchup (pod={}): has_p0={}, ids={:?}, first_expected={:.3}",
        POD_SIZE,
        refreshed_matchup.has_player(p0),
        refreshed_matchup.ids(),
        refreshed_matchup.get_player(p0).map_or(0.0, |mp| *mp.expected()),
    );
    let record = refreshed_matchup.record(p1)?;
    let elo_delta_p1 = record.get_player_elo_change(p1)?;
    let losers = record.losers();
    let entry_from_record = GameEntry::from(&record);
    let identity_map: BTreeMap<PlayerId, PlayerId> = tourn.players().keys().map(|&id| (id, id)).collect();
    let mapped_entry = entry_from_record.map_ids(&identity_map)?;
    let updated_record = tourn.update_record(record)?;
    tourn.record_game(updated_record.clone())?;
    tourn.record_entry(mapped_entry)?;
    let (_decomp_matchup, decomp_winner) = updated_record.decompose();
    println!("Recorded manual games: winner={decomp_winner}, losers={losers:?}, p1_delta={elo_delta_p1:.2}");
    tourn.delete_game(0)?;
    tourn.recalculate_stats()?;

    // 6. Seed additional games across pods so ELO, momentum, and seat counts diverge
    let seed_entries = [
        ([p0, p2, p4, p6], p0),
        ([p1, p3, p5, p7], p1),
        ([p2, p4, p6, p8], p4),
        ([p3, p5, p7, p9], p5),
        ([p0, p1, p5, p10], p10),
        ([p2, p3, p6, p8], p3),
        ([p4, p7, p9, p10], p4),
        ([p0, p3, p8, p10], p0),
    ];
    for (players, winner) in seed_entries {
        tourn.record_entry(GameEntry::new(players, winner)?)?;
    }

    // 7. NextPlayerMode via Matchmaker: all modes + multiple distinct filters + explicit pool
    let next_default = tourn.matchmaker().next_player(NextPlayerMode::Default);
    let next_least = tourn.matchmaker().next_player(NextPlayerMode::LeastGames);
    let next_break = tourn.matchmaker().next_player(NextPlayerMode::LongestBreak);
    let next_league = tourn
        .matchmaker()
        .filter_pool(|p| p.info().has_tag("league"))
        .next_player(NextPlayerMode::Default);
    let next_high_bracket = tourn
        .matchmaker()
        .filter_pool(|p| p.info().bracket().is_some_and(|b| b >= Bracket::Clash))
        .next_player(NextPlayerMode::LeastGames);
    let next_from_subset = tourn
        .matchmaker()
        .next_from_pool(NextPlayerMode::LongestBreak, &[p0, p1, p2, p3, p4, p5]);
    println!(
        "NextPlayerMode: default={next_default:?}, least={next_least:?}, break={next_break:?}, \
         league={next_league:?}, high_bracket={next_high_bracket:?}, subset={next_from_subset:?}"
    );

    // 8. Matchmaker with multiple different filter closures, chained filters, and config overrides
    let m_default = tourn.matchmaker().create_match(p0)?;
    let m_no_precons = tourn
        .matchmaker()
        .filter_pool(|p| !p.info().is_precon())
        .create_match(p1)?;
    let m_league_multicolor = tourn
        .matchmaker()
        .filter_pool(|p| p.info().has_tag("league"))
        .filter_pool(|p| p.info().color_identity().num_colors() >= 2)
        .create_match(p2)?;
    let m_chained_custom_cfg = tourn
        .matchmaker()
        .filter_pool(|p| p.id() != p11)
        .filter_pool(|p| !p.info().is_precon())
        .filter_pool(|p| p.info().bracket().is_some_and(|b| b >= Bracket::Battlecruiser))
        .with_config(MatchmakerConfig {
            elo_range: 150.0,
            min_pool_size: 4,
            repeat_penalty: 20.0,
            strict_calibrate: false,
            max_precon: 1,
            max_unranked: 2,
            reorder_players: false,
        })
        .create_match(p3)?;
    let m_four_filters = tourn
        .matchmaker()
        .filter_pool(|p| !p.info().color_identity().is_colorless())
        .filter_pool(|p| p.info().has_tag("league"))
        .filter_pool(|p| !p.info().description().is_empty())
        .filter_pool(|p| p.id() != p9 && p.stats().elo() >= 1000.0)
        .with_config(MatchmakerConfig {
            elo_range: 200.0,
            min_pool_size: 4,
            repeat_penalty: 10.0,
            strict_calibrate: true,
            max_precon: 2,
            max_unranked: 2,
            reorder_players: true,
        })
        .create_match(p4)?;

    for (idx, matchup) in [
        m_default,
        m_no_precons,
        m_league_multicolor,
        m_chained_custom_cfg,
        m_four_filters,
    ]
    .into_iter()
    .enumerate()
    {
        let ids = matchup.ids();
        let winner = ids
            .get(idx % POD_SIZE)
            .copied()
            .ok_or("matchup winner index out of bounds")?;
        let rec = matchup.record(winner)?;
        tourn.record_game(rec)?;
    }

    // 9. Analytics: unfiltered, with_pool, and chained filter_pool queries
    {
        let full_analytics = tourn.analytics();
        let pool_count = full_analytics.validated_pool().count();
        let id_aggs = full_analytics.aggregated_identity_stats();
        let color_aggs = full_analytics.aggregated_color_stats();
        let total_agg: AggregateStats = id_aggs.values().cloned().sum();
        let pvp_p0: Vec<_> = full_analytics.player_vs_player_performance(p0)?.collect();
        let p_vs_id = full_analytics.player_vs_identity_performance(p0)?;
        let p_vs_color = full_analytics.player_vs_color_performance(p0)?;
        let id_vs_id = full_analytics.identity_vs_identity_performance(ColorIdentity::SIMIC);
        let id_vs_color = full_analytics.identity_vs_color_performance(ColorIdentity::SIMIC);
        let color_vs_color = full_analytics.color_vs_color_performance(MtgColor::Blue);

        let mut combined_perf = MatchPerformance::WIN + MatchPerformance::LOSS;
        combined_perf += MatchPerformance::DRAW;
        let total_pvp_perf: MatchPerformance = pvp_p0.iter().map(|(_, perf)| *perf).sum();

        // Filtered analytics with chained pool predicates
        let active_analytics = tourn
            .analytics()
            .with_pool(|id| tourn.get_player_info(&id).is_some_and(|i| !i.is_archived()));
        let active_color_aggs = active_analytics.aggregated_color_stats();

        let chained_analytics = tourn
            .analytics()
            .with_pool(|id| tourn.get_player_info(&id).is_some_and(|i| !i.is_archived()))
            .filter_pool(|id| tourn.get_player_info(&id).is_some_and(|i| !i.is_precon()))
            .filter_pool(|id| tourn.get_player_or_default_stats(id).games() > 0);
        let chained_id_aggs = chained_analytics.aggregated_identity_stats();
        let chained_pvp_count = chained_analytics.player_vs_player_performance(p0)?.count();
        let chained_color_vs_color = chained_analytics.color_vs_color_performance(MtgColor::Green);

        println!(
            "Analytics: pool={pool_count}, identities={}, colors={}, total_games={}, total_wins={}, \
             total_losses={}, avg_elo={:?}, wr={:?}, p0_vs_ids={}, p0_vs_colors={}, simic_vs_id={}, \
             simic_vs_color={}, blue_vs_color={}, active_colors={}, chained_ids={}, chained_pvp={}, \
             chained_green_vs={}, perf_played={}, perf_wr={:?}, sample_perf_draws={}",
            id_aggs.len(),
            color_aggs.len(),
            total_agg.games(),
            total_agg.wins(),
            total_agg.losses(),
            total_agg.avg_elo(),
            total_agg.wr(),
            p_vs_id.len(),
            p_vs_color.len(),
            id_vs_id.len(),
            id_vs_color.len(),
            color_vs_color.len(),
            active_color_aggs.len(),
            chained_id_aggs.len(),
            chained_pvp_count,
            chained_color_vs_color.len(),
            total_pvp_perf.played(),
            total_pvp_perf.winrate(),
            combined_perf.draws(),
        );
    }

    // 10. Player stats summary
    for player in tourn.registered_players().take(4) {
        let stats = player.stats();
        let games_played = tourn.get_player_games(player.id())?.count();
        println!(
            "  {player}: elo={:.1} (peak={:.1}, mom={:.2}, unranked={}), games={games_played}, wr={:.1}%, seats={:?}",
            stats.elo(),
            stats.elo_peak(),
            stats.momentum(),
            stats.is_unranked(),
            stats.wr_unwrap() * 100.0,
            stats.seats_played(),
        );
    }
    let _default_elo = tourn.default_stats().elo();
    let _p0_stats = tourn.get_player_stats(p0);

    // 11. TSV import, merge, union, and into_fresh
    let tsv = "\
Atraxa\tKinnan\tShorikai\tMuldrotha\tAtraxa
Najeela\tHenzie\tKrenko\tKozilek\tNajeela";
    let tsv_tourn = Tournament::from_tsv_games(tsv)?;
    let mut merged = tourn.clone();
    merged.merge(&tsv_tourn)?;
    let combined = tourn.union(&tsv_tourn)?;
    let fresh = combined.into_fresh()?;

    // 12. Versioned serialization & deserialization (BackwardsCompat with RON and JSON)
    let ron_payload = ron::to_string(&fresh.as_version(Tournament::CURRENT_VERSION))?;
    let from_ron: Tournament = ron::from_str(&ron_payload)?;
    let json_payload = serde_json::to_string(&fresh)?;
    let from_json: Tournament = serde_json::from_str(&json_payload)?;

    println!(
        "Roundtrip (v{}): games={}, merged_games={}, ron_equal={}, json_equal={}",
        Tournament::CURRENT_VERSION,
        fresh.games().len(),
        merged.games().len(),
        fresh == from_ron,
        fresh == from_json,
    );

    Ok(())
}
