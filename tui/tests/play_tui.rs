mod common;

use commander_tournament_core::{
    game::next_mode::NextPlayerMode,
    player::{
        PlayerId,
        bracket::Bracket,
        color::{ColorIdentity, MtgColor},
        info::PlayerInfo,
    },
    tournament::Tournament,
};
use commander_tournament_tui::{
    TuiApp,
    screens::{
        ScreenKind,
        play::{
            NextPoolPicker, PlayOut, PlayState, PodMode, PoolBracketFilter, PoolSortField, PoolTagFilter,
        },
    },
};
use crossterm::event::KeyCode;

use self::common::{key, press, render_screen};

#[test]
fn auto_next_toolbar_previews_next_target_deck_and_updates_with_rule() -> anyhow::Result<()> {
    let mut tournament = Tournament::new();
    let id_a = tournament.register_player(PlayerInfo::new("Aerith".to_owned()))?;
    let id_b = tournament.register_player(PlayerInfo::new("Cloud".to_owned()))?;
    let id_c = tournament.register_player(PlayerInfo::new("Tifa".to_owned()))?;
    let id_d = tournament.register_player(PlayerInfo::new("Barret".to_owned()))?;
    let id_e = tournament.register_player(PlayerInfo::new("Yuffie".to_owned()))?;

    let g1 = tournament.create_match([id_a, id_b, id_c, id_d])?.record(id_a)?;
    tournament.record_game(g1)?;

    let g2 = tournament.create_match([id_e, id_b, id_c, id_d])?.record(id_e)?;
    tournament.record_game(g2)?;
    let g3 = tournament.create_match([id_e, id_b, id_c, id_d])?.record(id_b)?;
    tournament.record_game(g3)?;

    let id_f = tournament.register_player(PlayerInfo::new("Red XIII".to_owned()))?;
    let g4 = tournament.create_match([id_f, id_b, id_c, id_d])?.record(id_f)?;
    tournament.record_game(g4)?;
    let g5 = tournament.create_match([id_a, id_b, id_c, id_d])?.record(id_a)?;
    tournament.record_game(g5)?;

    let mut app = TuiApp::with_tournament(tournament);
    press(&mut app, KeyCode::Char('2'));

    // Cycle to LeastGames via 'm'
    press(&mut app, KeyCode::Char('m'));
    assert_eq!(
        app.view().play.next_mode,
        NextPlayerMode::LeastGames,
        "first m press should select LeastGames"
    );
    let out = render_screen(&mut app, 120, 40);
    assert!(
        out.contains("Next target:"),
        "Auto-Next toolbar should display 'Next target:' preview label"
    );
    assert!(
        out.contains("Red XIII"),
        "LeastGames preview should show Red XIII"
    );

    // Cycle to LongestBreak via 'm'
    press(&mut app, KeyCode::Char('m'));
    assert_eq!(
        app.view().play.next_mode,
        NextPlayerMode::LongestBreak,
        "second m press should select LongestBreak"
    );
    let out = render_screen(&mut app, 120, 40);
    assert!(out.contains("Yuffie"), "LongestBreak preview should show Yuffie");
    assert!(
        !out.contains("Red XIII"),
        "LongestBreak preview should no longer show Red XIII"
    );

    Ok(())
}

#[test]
fn deck_pool_picker_filters_sorts_and_bulk_actions() -> anyhow::Result<()> {
    let mut tournament = Tournament::new();
    let alpha = tournament.register_player(
        PlayerInfo::new("Alpha".to_owned())
            .with_bracket(None)
            .with_color_identity(ColorIdentity::RED)
            .with_tags(["Aggro"]),
    )?;
    let beta = tournament.register_player(
        PlayerInfo::new("Beta".to_owned())
            .with_bracket(Some(Bracket::Core))
            .with_color_identity(ColorIdentity::AZORIUS)
            .with_tags(["Control"]),
    )?;
    let gamma = tournament.register_player(
        PlayerInfo::new("Gamma".to_owned())
            .with_bracket(Some(Bracket::Optimized))
            .with_color_identity(ColorIdentity::COLORLESS)
            .with_tags(["Ramp"]),
    )?;
    let delta = tournament.register_player(
        PlayerInfo::new("Delta".to_owned())
            .with_bracket(Some(Bracket::Exhibition))
            .with_color_identity(ColorIdentity::GRUUL)
            .with_tags(["Aggro"]),
    )?;
    let _epsilon = tournament.register_player(
        PlayerInfo::new("Epsilon".to_owned())
            .with_bracket(Some(Bracket::Cedh))
            .with_is_precon(true),
    )?;
    let bench1 = tournament.register_player(PlayerInfo::new("Bench 1".to_owned()).with_is_archived(true))?;
    let bench2 = tournament.register_player(PlayerInfo::new("Bench 2".to_owned()).with_is_archived(true))?;
    let bench3 = tournament.register_player(PlayerInfo::new("Bench 3".to_owned()).with_is_archived(true))?;

    for (players, winner) in [
        ([alpha, beta, gamma, delta], alpha),
        ([beta, gamma, delta, bench1], beta),
        ([gamma, delta, bench1, bench2], gamma),
        ([delta, bench1, bench2, bench3], delta),
    ] {
        let game = tournament.create_match(players)?.record(winner)?;
        tournament.record_game(game)?;
    }

    let mut picker = NextPoolPicker::default();
    let filtered_ids = |p: &NextPoolPicker| -> Vec<PlayerId> {
        p.filtered_players(&tournament)
            .into_iter()
            .map(|rp| rp.id())
            .collect()
    };

    // Default: Name ascending, excludes precons and archived
    assert_eq!(
        filtered_ids(&picker),
        vec![alpha, beta, delta, gamma],
        "default sort should be Name ascending excluding precon and archived"
    );

    // Games descending
    picker.set_sort_field(PoolSortField::Games);
    assert_eq!(
        filtered_ids(&picker),
        vec![delta, gamma, beta, alpha],
        "Games descending order mismatch"
    );
    picker.toggle_sort_direction();
    assert_eq!(
        filtered_ids(&picker),
        vec![alpha, beta, gamma, delta],
        "Games ascending order mismatch"
    );

    // Win Rate descending
    picker.set_sort_field(PoolSortField::WinRate);
    assert_eq!(
        filtered_ids(&picker),
        vec![alpha, beta, gamma, delta],
        "WinRate descending order mismatch"
    );

    // Bracket descending
    picker.set_sort_field(PoolSortField::Bracket);
    assert_eq!(
        filtered_ids(&picker),
        vec![gamma, beta, delta, alpha],
        "Bracket descending order mismatch"
    );

    // Elo descending
    picker.set_sort_field(PoolSortField::Elo);
    assert_eq!(
        filtered_ids(&picker),
        vec![alpha, beta, gamma, delta],
        "Elo descending order mismatch"
    );

    // Last Played descending & summary formatting
    picker.set_sort_field(PoolSortField::LastPlayed);
    assert_eq!(
        filtered_ids(&picker),
        vec![delta, gamma, beta, alpha],
        "LastPlayed descending order mismatch"
    );
    picker.toggle_sort_direction();
    assert_eq!(
        filtered_ids(&picker),
        vec![alpha, beta, gamma, delta],
        "LastPlayed ascending order mismatch"
    );

    // Color filters
    picker.toggle_color_filter(MtgColor::Red);
    assert_eq!(
        filtered_ids(&picker),
        vec![alpha, delta],
        "Includes Red should match Alpha and Delta"
    );
    picker.toggle_exact_color_match();
    assert_eq!(
        filtered_ids(&picker),
        vec![alpha],
        "Exact Red should match only Alpha"
    );
    picker.toggle_colorless_filter();
    assert_eq!(
        filtered_ids(&picker),
        vec![gamma],
        "ColorlessOnly should match only Gamma"
    );
    picker.clear_filters();

    // Tag & bracket filters
    picker.set_tag_filter(PoolTagFilter::Tag("Aggro".to_owned()));
    assert_eq!(
        filtered_ids(&picker),
        vec![alpha, delta],
        "Aggro tag filter should match Alpha and Delta"
    );
    picker.set_bracket_filter(PoolBracketFilter::Unassigned);
    assert_eq!(
        filtered_ids(&picker),
        vec![alpha],
        "Unassigned + Aggro should match only Alpha"
    );
    picker.clear_filters();

    // Bulk select / unselect / selected_only
    picker.set_search("beta");
    picker.select_filtered(&tournament);
    assert_eq!(
        picker.effective_pool(&tournament),
        vec![beta],
        "select_filtered should select Beta"
    );
    picker.clear_filters();
    picker.set_selected_only(true);
    assert_eq!(
        filtered_ids(&picker),
        vec![beta],
        "selected_only should show only Beta"
    );
    picker.unselect_filtered(&tournament);
    assert_eq!(
        picker.selected_count(&tournament),
        0,
        "unselect_filtered should remove Beta"
    );

    // Modal rendering & LastPlayed badges in TuiApp
    let mut app = TuiApp::with_tournament(tournament);
    press(&mut app, KeyCode::Char('2'));
    press(&mut app, KeyCode::Char('o'));
    assert!(
        app.view().play.next_pool.is_open(),
        "o should open NextPoolPicker modal"
    );
    let modal_out = render_screen(&mut app, 120, 40);
    assert!(
        modal_out.contains("Next Deck Pool Picker"),
        "pool modal title missing"
    );
    // Cycle sort to LastPlayed inside modal (5 presses of 's' from Name -> LastPlayed)
    for _ in 0..5 {
        press(&mut app, KeyCode::Char('s'));
    }
    let last_played_out = render_screen(&mut app, 120, 40);
    assert!(
        last_played_out.contains("Last #1 · 1G · 100.0% WR"),
        "Last #1 badge should render in pool modal when sorted by LastPlayed"
    );
    press(&mut app, KeyCode::Esc);
    assert!(
        !app.view().play.next_pool.is_open(),
        "Esc should close pool modal"
    );

    Ok(())
}

#[test]
fn target_manual_pod_generation_confirm_and_next_pod_updates_ratings_first() -> anyhow::Result<()> {
    let mut tournament = Tournament::new();
    let alpha = tournament.register_player(PlayerInfo::new("Alpha".to_owned()))?;
    let beta = tournament.register_player(PlayerInfo::new("Beta".to_owned()))?;
    let gamma = tournament.register_player(PlayerInfo::new("Gamma".to_owned()))?;
    let delta = tournament.register_player(PlayerInfo::new("Delta".to_owned()))?;
    let _epsilon = tournament.register_player(PlayerInfo::new("Epsilon".to_owned()))?;

    let mut app = TuiApp::with_tournament(tournament);
    press(&mut app, KeyCode::Char('2'));

    // Auto-Next generate pod
    press(&mut app, KeyCode::Char('g'));
    assert!(
        app.view().play.current_matchup.is_some(),
        "g should generate an Auto-Next pod"
    );
    let pod_screen = render_screen(&mut app, 120, 40);
    assert!(pod_screen.contains("Seat 1"), "Seat 1 card should render");
    assert!(pod_screen.contains("Seat 4"), "Seat 4 card should render");

    // Select seat 2 as winner, Confirm & Next Pod ('n')
    press(&mut app, KeyCode::Char('2'));
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(
        app.view().play.selected_winner,
        Some(1),
        "Space on seat 2 should select winner index 1"
    );
    press(&mut app, KeyCode::Char('n'));
    assert_eq!(
        app.tourn().require_tournament()?.games().len(),
        1,
        "Confirm & Next Pod should record the game before generating next pod"
    );
    assert!(
        app.view().play.current_matchup.is_some(),
        "Confirm & Next Pod should immediately generate next pod"
    );

    // Clear pod
    press(&mut app, KeyCode::Char('x'));
    assert!(
        app.view().play.current_matchup.is_none(),
        "x should clear active pod"
    );

    // Switch to Target Deck mode and verify error if none selected
    press(&mut app, KeyCode::Tab);
    assert_eq!(
        app.view().play.mode,
        PodMode::TargetDeck,
        "Tab switches to TargetDeck"
    );
    press(&mut app, KeyCode::Char('g'));
    assert!(
        app.view().play.error.is_some(),
        "generating TargetDeck pod without target should set error"
    );

    // Switch to Manual mode and verify error when incomplete, then populate 4 seats
    press(&mut app, KeyCode::Tab);
    assert_eq!(app.view().play.mode, PodMode::Manual, "Tab switches to Manual");
    press(&mut app, KeyCode::Char('g'));
    assert!(
        app.view().play.error.is_some(),
        "building Manual pod with empty seats should set error"
    );

    let mut play = PlayState::default();
    play.set_mode(PodMode::Manual);
    for (idx, id) in [alpha, beta, gamma, delta].into_iter().enumerate() {
        if let Some(picker) = play.manual_pickers.get_mut(idx) {
            picker.set_selected(Some(id));
        }
    }
    let tourn_ref = app.tourn().require_tournament()?;
    play.generate_pod(tourn_ref);
    let matchup = play.current_matchup.as_ref().expect("manual pod should build");
    assert_eq!(
        matchup.ids(),
        [alpha, beta, gamma, delta],
        "manual pod seats should match selection"
    );

    play.select_winner(0);
    let out = play.confirm_result(false);
    assert!(
        matches!(
            out,
            PlayOut::RecordGame {
                generate_next: false,
                ..
            }
        ),
        "confirm_result(false) should emit RecordGame with generate_next=false"
    );
    assert_eq!(
        app.view().screen,
        ScreenKind::Play,
        "Play screen should remain active"
    );
    let _ = key(KeyCode::Null);
    Ok(())
}

#[test]
fn pool_sort_field_display_formats_variants() {
    assert_eq!(
        PoolSortField::Name.to_string(),
        "Sort: Name",
        "PoolSortField::Name display mismatch"
    );
    assert_eq!(
        PoolSortField::Elo.to_string(),
        "Sort: Elo",
        "PoolSortField::Elo display mismatch"
    );
    assert_eq!(
        PoolSortField::WinRate.to_string(),
        "Sort: Win Rate",
        "PoolSortField::WinRate display mismatch"
    );
    assert_eq!(
        PoolSortField::Games.to_string(),
        "Sort: Games",
        "PoolSortField::Games display mismatch"
    );
    assert_eq!(
        PoolSortField::Bracket.to_string(),
        "Sort: Bracket",
        "PoolSortField::Bracket display mismatch"
    );
    assert_eq!(
        PoolSortField::LastPlayed.to_string(),
        "Sort: Last Played",
        "PoolSortField::LastPlayed display mismatch"
    );
}
