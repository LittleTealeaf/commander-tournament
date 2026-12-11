mod common;

use commander_tournament_core::{
    config::{game::GameConfig, matchmaker::MatchmakerConfig},
    player::info::PlayerInfo,
    tournament::Tournament,
};
use commander_tournament_tui::{
    TuiApp,
    screens::{
        overview::OverviewTab,
        settings::drafts::{GameConfigDraft, MatchmakerConfigDraft},
    },
};
use crossterm::event::KeyCode;

use self::common::{ctrl, press, render_screen, type_text};

fn sample_tournament_with_games() -> anyhow::Result<Tournament> {
    let mut tourn = Tournament::new();
    let urza = tourn.register_player(PlayerInfo::new("Urza".to_owned()).with_tags(["Artifacts", "Combo"]))?;
    let kinnan = tourn.register_player(PlayerInfo::new("Kinnan".to_owned()).with_tags(["Combo", "Ramp"]))?;
    let atraxa = tourn.register_player(PlayerInfo::new("Atraxa".to_owned()).with_is_precon(true))?;
    let krenko = tourn.register_player(PlayerInfo::new("Krenko".to_owned()))?;
    let vivi = tourn.register_player(PlayerInfo::new("Vivi".to_owned()))?;

    let g1 = tourn.create_match([urza, kinnan, atraxa, krenko])?.record(urza)?;
    tourn.record_game(g1)?;
    let g2 = tourn
        .create_match([kinnan, atraxa, krenko, urza])?
        .record(kinnan)?;
    tourn.record_game(g2)?;
    let g3 = tourn.create_match([kinnan, atraxa, krenko, vivi])?.record(vivi)?;
    tourn.record_game(g3)?;
    Ok(tourn)
}

#[test]
fn overview_leaderboard_search_and_analytics_render() -> anyhow::Result<()> {
    let tourn = sample_tournament_with_games()?;
    let mut app = TuiApp::with_tournament(tourn);

    let kpi_out = render_screen(&mut app, 130, 40);
    assert!(
        kpi_out.contains("Active Decks"),
        "Overview should show Active Decks KPI"
    );
    assert!(
        kpi_out.contains("Goldfish Games"),
        "Overview should show Goldfish Games KPI"
    );

    // Case-insensitive tag search 'aRtIfAcTs'
    press(&mut app, KeyCode::Char('/'));
    type_text(&mut app, "aRtIfAcTs");
    press(&mut app, KeyCode::Enter);
    let filtered = render_screen(&mut app, 130, 40);
    assert!(
        filtered.contains("1 ranked decks"),
        "tag search should match 1 deck"
    );
    assert!(filtered.contains("Urza"), "Urza should match Artifacts search");

    press(&mut app, KeyCode::Char('c'));
    // Switch to Analytics tab
    press(&mut app, KeyCode::Tab);
    assert_eq!(
        app.view().overview.tab,
        OverviewTab::Analytics,
        "Tab on Overview should switch to Analytics"
    );
    let analytics_out = render_screen(&mut app, 130, 40);
    assert!(
        analytics_out.contains("Turn-Order Seat 1–4 Win Rate"),
        "Analytics should show Turn-Order Seat 1–4 Win Rate"
    );
    assert!(
        analytics_out.contains("Win Rate & Avg Elo by Color"),
        "Analytics should show Win Rate & Avg Elo by Color"
    );
    assert!(
        analytics_out.contains("Performance by Color Identity"),
        "Analytics should show Performance by Color Identity"
    );
    Ok(())
}

#[test]
fn match_history_filter_sort_and_two_step_delete() -> anyhow::Result<()> {
    let tourn = sample_tournament_with_games()?;
    let mut app = TuiApp::with_tournament(tourn);
    press(&mut app, KeyCode::Char('4'));

    let hist_out = render_screen(&mut app, 130, 40);
    assert!(hist_out.contains("3 games"), "Match History should show 3 games");
    assert!(hist_out.contains("#3"), "Newest game #3 should appear");

    // Search filter
    press(&mut app, KeyCode::Char('/'));
    type_text(&mut app, "urza");
    press(&mut app, KeyCode::Enter);
    let filtered = render_screen(&mut app, 130, 40);
    assert!(filtered.contains("2 / 3 games"), "Urza was in 2 of 3 games");
    press(&mut app, KeyCode::Char('c'));

    // Toggle sort order -> oldest first
    press(&mut app, KeyCode::Char('s'));
    assert!(app.view().history.oldest_first, "s should toggle oldest_first");

    // Two-step delete on game #1
    press(&mut app, KeyCode::Char('x'));
    assert_eq!(
        app.view().history.confirm_delete,
        Some(0),
        "x should prompt deletion for game #1 (index 0)"
    );
    press(&mut app, KeyCode::Char('n'));
    assert!(
        app.view().history.confirm_delete.is_none(),
        "n should cancel game deletion"
    );

    press(&mut app, KeyCode::Char('x'));
    press(&mut app, KeyCode::Char('y'));
    assert_eq!(
        app.tourn().require_tournament()?.games().len(),
        2,
        "confirming deletion should leave 2 games"
    );
    Ok(())
}

#[test]
fn settings_validation_save_reset_and_reload() -> anyhow::Result<()> {
    // Draft validation unit checks
    let mut gd = GameConfigDraft::from(&GameConfig::default());
    gd.logistic_scale = "0".to_owned();
    assert!(gd.parse().is_err(), "logistic_scale <= 0 must error");
    gd.logistic_scale = "400".to_owned();
    gd.initial_k = "0".to_owned();
    assert!(gd.parse().is_err(), "initial_k <= 0 must error");
    gd.initial_k = "24".to_owned();
    gd.momentum_alpha = "1.5".to_owned();
    assert!(gd.parse().is_err(), "momentum_alpha > 1 must error");
    gd.momentum_alpha = "0.25".to_owned();
    gd.momentum_win_streak = "-1".to_owned();
    assert!(gd.parse().is_err(), "negative momentum_win_streak must error");

    let mut md = MatchmakerConfigDraft::from(&MatchmakerConfig::default());
    md.min_pool_size = "abc".to_owned();
    assert!(md.parse().is_err(), "non-numeric min_pool_size must error");

    // End-to-end UI flow on Settings screen
    let tourn = sample_tournament_with_games()?;
    let mut app = TuiApp::with_tournament(tourn);
    press(&mut app, KeyCode::Char('5'));

    // Edit Initial Elo from 1500 to 1600
    press(&mut app, KeyCode::Enter);
    app.handle_key(ctrl('u'));
    type_text(&mut app, "1600");
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('S'));

    assert_eq!(
        app.tourn().require_tournament()?.game_config().initial_elo,
        1600.0,
        "saving rating config should update tournament initial_elo"
    );
    let out = render_screen(&mut app, 130, 40);
    assert!(
        out.contains("Rating engine settings saved & ratings replayed."),
        "Settings should show success status message"
    );

    // Reset Game defaults and save back to 1500
    for _ in 0..9 {
        press(&mut app, KeyCode::Down);
    }
    press(&mut app, KeyCode::Enter); // ResetGameDefaults
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Enter); // SaveGameConfig
    assert_eq!(
        app.tourn().require_tournament()?.game_config().initial_elo,
        1500.0,
        "reset defaults + save should restore initial_elo to 1500"
    );

    // Navigate to StrictCalibrate, toggle, and save Matchmaker config via S
    for _ in 0..6 {
        press(&mut app, KeyCode::Down);
    }
    press(&mut app, KeyCode::Char(' ')); // Toggle StrictCalibrate
    press(&mut app, KeyCode::Char('S'));
    assert!(
        !app.tourn()
            .require_tournament()?
            .matchmaker_config()
            .strict_calibrate,
        "saving matchmaker config should persist strict_calibrate toggle"
    );
    let mm_out = render_screen(&mut app, 130, 40);
    assert!(
        mm_out.contains("Matchmaker settings saved."),
        "Settings should show matchmaker save status"
    );

    // Navigate to ReloadRatings (4 Downs from StrictCalibrate: ReorderPlayers, ResetMm, SaveMm, ReloadRatings)
    for _ in 0..4 {
        press(&mut app, KeyCode::Down);
    }
    press(&mut app, KeyCode::Enter);
    let reload_out = render_screen(&mut app, 130, 40);
    assert!(
        reload_out.contains("Recalculated all ratings from match history."),
        "ReloadRatings should show recalculation status"
    );

    // Creating a new tournament must reset stale drafts
    app.create_new_tournament();
    assert!(
        app.view().settings.game_draft.is_none(),
        "new tournament must clear stale settings drafts"
    );

    Ok(())
}
