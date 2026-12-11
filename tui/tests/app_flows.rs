mod common;

use commander_tournament_core::{player::info::PlayerInfo, tournament::Tournament};
use commander_tournament_tui::{
    TuiApp,
    screens::{ScreenKind, import::ImportOrder},
    services::system::{load_from_file_sync, save_file_sync},
};
use crossterm::event::{
    KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use tempfile::TempDir;

use self::common::{ctrl, press, render_screen, type_text};

#[test]
fn boot_with_no_file_renders_empty_states_across_all_screens() {
    let mut app = TuiApp::default();
    for (key_ch, expected) in [
        ('1', "No tournament file open"),
        ('2', "No tournament file open"),
        ('3', "No tournament file open"),
        ('4', "No tournament file open"),
        ('5', "No tournament file open"),
    ] {
        press(&mut app, KeyCode::Char(key_ch));
        let screen = render_screen(&mut app, 120, 40);
        assert!(
            screen.contains("No File"),
            "screen {key_ch} topbar should indicate No File"
        );
        assert!(
            screen.contains(expected),
            "screen {key_ch} should show empty state message"
        );
    }
}

#[test]
fn new_unsaved_confirm_quit_and_key_release_ignored() {
    let mut app = TuiApp::default();
    app.handle_key(ctrl('n'));
    assert!(app.tourn().is_open(), "Ctrl+N should open a new tournament");
    assert!(
        !app.tourn().modified(),
        "new tournament should initially be unmodified"
    );

    let out = render_screen(&mut app, 120, 40);
    assert!(out.contains("Saved"), "unmodified new file shows Saved badge");

    // KeyRelease events must be ignored (Windows crossterm safety)
    let mut release = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE);
    release.kind = KeyEventKind::Release;
    app.handle_key(release);
    assert!(!app.should_quit(), "KeyEventKind::Release must not trigger quit");

    // Mutate tournament by adding a deck on Decks screen
    press(&mut app, KeyCode::Char('3'));
    press(&mut app, KeyCode::Char('n'));
    type_text(&mut app, "Atraxa");
    app.handle_key(ctrl('s'));
    assert!(
        app.tourn().modified(),
        "adding a deck should mark tournament modified"
    );
    let out = render_screen(&mut app, 120, 40);
    assert!(
        out.contains("Unsaved"),
        "modified tournament should show Unsaved badge"
    );

    // Attempt quit -> confirmation modal
    press(&mut app, KeyCode::Char('q'));
    assert!(
        app.has_confirm_modal(),
        "quitting with unsaved changes should open confirmation modal"
    );
    let modal_out = render_screen(&mut app, 120, 40);
    assert!(
        modal_out.contains("Quit?"),
        "confirmation modal should display Quit? title"
    );

    // Cancel quit
    press(&mut app, KeyCode::Char('n'));
    assert!(!app.has_confirm_modal(), "n should dismiss confirm modal");
    assert!(!app.should_quit(), "n should cancel quit");

    // Confirm quit
    press(&mut app, KeyCode::Char('q'));
    press(&mut app, KeyCode::Char('y'));
    assert!(app.should_quit(), "y in confirm modal should quit");
}

#[test]
fn save_as_and_reopen_ron_json_toml_via_file_browser_and_update_app_state() -> anyhow::Result<()> {
    let dir = TempDir::new()?;

    for ext in ["ron", "json", "toml"] {
        let mut app = TuiApp::default();
        app.create_new_tournament();
        press(&mut app, KeyCode::Char('3'));
        press(&mut app, KeyCode::Char('n'));
        type_text(&mut app, "Kinnan");
        app.handle_key(ctrl('s'));

        // Open Save As file browser with F2
        press(&mut app, KeyCode::F(2));
        assert!(app.has_file_browser(), "F2 should open SaveAs file browser");

        let target_path = dir.path().join(format!("save.{ext}"));
        app.handle_key(ctrl('u'));
        type_text(&mut app, &target_path.display().to_string());
        press(&mut app, KeyCode::Enter);

        assert!(
            !app.has_file_browser(),
            "Enter with target path should close SaveAs browser"
        );
        assert!(
            app.error_dialog().is_none(),
            "saving .{ext} should not raise error: {:?}",
            app.error_dialog()
        );
        assert!(
            !app.tourn().modified(),
            "saving .{ext} should clear modified flag"
        );
        assert!(target_path.exists(), "saved .{ext} file must exist on disk");

        let loaded: Tournament = load_from_file_sync(&target_path)?;
        assert_eq!(
            loaded.players().len(),
            1,
            "loaded .{ext} file should contain saved deck"
        );

        // Reopen via Ctrl+O and explicit path
        let mut app2 = TuiApp::boot(None);
        app2.handle_key(ctrl('o'));
        assert!(app2.has_file_browser(), "Ctrl+O should open FileBrowserModal");
        press(&mut app2, KeyCode::Tab);
        type_text(&mut app2, &target_path.display().to_string());
        press(&mut app2, KeyCode::Enter);

        assert_eq!(
            app2.tourn().save_path(),
            Some(target_path.as_path()),
            "opened .{ext} path should be recorded"
        );
        assert_eq!(
            app2.state()
                .and_then(|s| s.last_opened())
                .map(std::path::PathBuf::as_path),
            Some(target_path.as_path()),
            "AppState last_opened should be persisted for .{ext}"
        );
    }

    Ok(())
}

#[test]
fn error_modal_displays_and_dismisses_and_small_terminal_renders_safely() {
    let mut app = TuiApp::boot(Some(std::path::PathBuf::from("/nonexistent/does_not_exist.ron")));
    assert!(
        app.error_dialog().is_some(),
        "booting with nonexistent file should show error dialog"
    );
    let out = render_screen(&mut app, 100, 30);
    assert!(out.contains("Error Raised"), "error modal title must render");

    press(&mut app, KeyCode::Enter);
    assert!(app.error_dialog().is_none(), "Enter should dismiss error modal");

    // Help modal and sidebar toggle
    press(&mut app, KeyCode::Char('B'));
    assert!(app.view().sidebar_collapsed, "B should toggle sidebar collapse");
    press(&mut app, KeyCode::Char('?'));
    assert!(app.is_help_open(), "? should open help modal");
    let help_out = render_screen(&mut app, 100, 30);
    assert!(
        help_out.contains("Keyboard & Mouse Reference"),
        "help modal should render reference"
    );
    press(&mut app, KeyCode::Esc);
    assert!(!app.is_help_open(), "Esc should close help modal");

    // Small terminal stress tests across all 5 screens
    app.create_new_tournament();
    for key_ch in ['1', '2', '3', '4', '5'] {
        press(&mut app, KeyCode::Char(key_ch));
        let _small = render_screen(&mut app, 40, 15);
        let _tiny = render_screen(&mut app, 10, 5);
    }
}

#[test]
fn mouse_clicks_navigate_screens_and_toggle_sidebar() {
    let mut app = TuiApp::default();
    let _ = render_screen(&mut app, 120, 40);
    let regions = app.view().regions;

    // Click sidebar toggle
    app.handle_mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: regions.sidebar_toggle.x,
        row: regions.sidebar_toggle.y,
        modifiers: KeyModifiers::NONE,
    });
    assert!(
        app.view().sidebar_collapsed,
        "clicking sidebar header toggles collapse"
    );

    // Click Decks nav item
    let decks_rect = regions.nav_items[2].1;
    app.handle_mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: decks_rect.x,
        row: decks_rect.y,
        modifiers: KeyModifiers::NONE,
    });
    assert_eq!(
        app.view().screen,
        ScreenKind::Decks,
        "clicking Decks nav switches to Decks"
    );

    // Click New button in topbar
    let _ = render_screen(&mut app, 120, 40);
    let new_rect = app.view().regions.btn_new;
    app.handle_mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: new_rect.x + 1,
        row: new_rect.y,
        modifiers: KeyModifiers::NONE,
    });
    assert!(
        app.tourn().is_open(),
        "clicking New button creates new tournament"
    );
}

#[test]
fn import_splice_append_and_prepend_replay_elo_and_navigate_to_history() -> anyhow::Result<()> {
    let dir = TempDir::new()?;

    // Build source tournament with 1 game among A, B, C, D
    let mut src = Tournament::new();
    let a = src.register_player(PlayerInfo::new("Alpha".to_owned()))?;
    let b = src.register_player(PlayerInfo::new("Beta".to_owned()))?;
    let c = src.register_player(PlayerInfo::new("Gamma".to_owned()))?;
    let d = src.register_player(PlayerInfo::new("Delta".to_owned()))?;
    let g_src = src.create_match([a, b, c, d])?.record(a)?;
    src.record_game(g_src)?;
    let src_path = dir.path().join("import_src.ron");
    save_file_sync(&src, &src_path)?;

    // Build base tournament with 1 game among Beta, Gamma, Delta, Epsilon (Beta wins)
    let mut base = Tournament::new();
    let ba = base.register_player(PlayerInfo::new("Beta".to_owned()))?;
    let bb = base.register_player(PlayerInfo::new("Gamma".to_owned()))?;
    let bc = base.register_player(PlayerInfo::new("Delta".to_owned()))?;
    let bd = base.register_player(PlayerInfo::new("Epsilon".to_owned()))?;
    let g_base = base.create_match([ba, bb, bc, bd])?.record(ba)?;
    base.record_game(g_base)?;

    // Test Append
    let mut app_append = TuiApp::with_tournament(base.clone());
    app_append.handle_key(ctrl('i'));
    assert!(app_append.view().import_open, "Ctrl+I should open Import screen");
    app_append.view_mut().import.load_from_path(src_path.clone());
    let rendered = render_screen(&mut app_append, 120, 40);
    assert!(
        rendered.contains("3 matched decks"),
        "import summary should count 3 matched decks"
    );
    assert!(
        rendered.contains("1 new decks"),
        "import summary should count 1 new deck"
    );

    press(&mut app_append, KeyCode::Enter);
    assert!(
        !app_append.view().import_open,
        "applying import should close Import screen"
    );
    assert_eq!(
        app_append.view().screen,
        ScreenKind::MatchHistory,
        "applying import should switch to Match History"
    );
    let t_append = app_append.tourn().require_tournament()?;
    assert_eq!(
        t_append.games().len(),
        2,
        "append should merge into 2 total games"
    );
    // In Append mode, game 0 winner is Beta, game 1 winner is Alpha
    let beta_id = t_append.get_player_id(&"Beta".to_owned()).expect("Beta id");
    let alpha_id = t_append.get_player_id(&"Alpha".to_owned()).expect("Alpha id");
    assert_eq!(
        t_append
            .games()
            .first()
            .map(commander_tournament_core::game::record::GameRecord::winner),
        Some(beta_id),
        "first game in append should be Beta"
    );
    assert_eq!(
        t_append
            .games()
            .get(1)
            .map(commander_tournament_core::game::record::GameRecord::winner),
        Some(alpha_id),
        "second game in append should be Alpha"
    );

    // Test Prepend
    let mut app_prepend = TuiApp::with_tournament(base);
    app_prepend.handle_key(ctrl('i'));
    app_prepend.view_mut().import.load_from_path(src_path);
    press(&mut app_prepend, KeyCode::Char('p'));
    assert_eq!(
        app_prepend.view().import.order,
        ImportOrder::Prepend,
        "p should switch import splice order to Prepend"
    );
    press(&mut app_prepend, KeyCode::Enter);
    let t_prepend = app_prepend.tourn().require_tournament()?;
    assert_eq!(
        t_prepend.games().len(),
        2,
        "prepend should merge into 2 total games"
    );
    let beta_id = t_prepend.get_player_id(&"Beta".to_owned()).expect("Beta id");
    let alpha_id = t_prepend.get_player_id(&"Alpha".to_owned()).expect("Alpha id");
    assert_eq!(
        t_prepend
            .games()
            .first()
            .map(commander_tournament_core::game::record::GameRecord::winner),
        Some(alpha_id),
        "first game in prepend should be Alpha"
    );
    assert_eq!(
        t_prepend
            .games()
            .get(1)
            .map(commander_tournament_core::game::record::GameRecord::winner),
        Some(beta_id),
        "second game in prepend should be Beta"
    );

    Ok(())
}
