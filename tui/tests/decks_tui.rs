mod common;

use std::collections::BTreeSet;

use commander_tournament_core::{
    player::{bracket::Bracket, color::ColorIdentity, info::PlayerInfo},
    tournament::Tournament,
};
use commander_tournament_tui::{
    TuiApp,
    screens::{
        ScreenKind,
        decks::{DeckSortField, DetailTab, TagFilter},
    },
    widgets::TagEditor,
};
use crossterm::event::KeyCode;

use self::common::{ctrl, press, render_screen, type_text};

fn tournament_with_tags(tags: &[&str]) -> anyhow::Result<Tournament> {
    let mut tourn = Tournament::new();
    tourn.register_player(PlayerInfo::new("Deck".to_owned()).with_tags(tags.iter().copied()))?;
    Ok(tourn)
}

fn tournament_with_tagged_decks() -> anyhow::Result<Tournament> {
    let mut tourn = Tournament::new();
    tourn.register_player(
        PlayerInfo::new("Urza".to_owned())
            .with_description("Mono blue artifacts".to_owned())
            .with_color_identity(ColorIdentity::BLUE)
            .with_bracket(Some(Bracket::Optimized))
            .with_tags(["Artifacts", "Combo"]),
    )?;
    tourn.register_player(
        PlayerInfo::new("Kinnan".to_owned())
            .with_description("Simic big mana".to_owned())
            .with_color_identity(ColorIdentity::SIMIC)
            .with_bracket(Some(Bracket::Cedh))
            .with_tags(["Combo", "Ramp"]),
    )?;
    tourn.register_player(
        PlayerInfo::new("Atraxa".to_owned())
            .with_bracket(Some(Bracket::Upgraded))
            .with_is_precon(true),
    )?;
    tourn.register_player(PlayerInfo::new("Retired".to_owned()).with_is_archived(true))?;
    Ok(tourn)
}

#[test]
fn tag_editor_parity_tests() -> anyhow::Result<()> {
    let empty = TagEditor::new();
    assert!(
        empty.tags().is_empty(),
        "TagEditor::new should start with no tags"
    );

    let initial = BTreeSet::from(["Combo".to_owned(), "Stax".to_owned()]);
    let editor = TagEditor::from_tags(initial.clone());
    assert_eq!(
        editor.tags(),
        &initial,
        "TagEditor::from_tags should initialize with provided tags"
    );

    // Custom add & blank rejection
    let tourn = Tournament::new();
    let mut editor = TagEditor::new();
    for blank in ["", "   ", "\t\n\r "] {
        editor.set_input(blank);
        editor.add_from_input(&tourn);
    }
    assert!(editor.tags().is_empty(), "blank inputs should not add tags");

    editor.set_input("  Spellslinger \n\t");
    editor.add_from_input(&tourn);
    assert_eq!(
        editor.tags(),
        &BTreeSet::from(["Spellslinger".to_owned()]),
        "input should be trimmed"
    );

    // Case-insensitive deduplication
    for dup in ["spellslinger", "SPELLSLINGER", "  sPeLlSlInGeR "] {
        editor.set_input(dup);
        editor.add_from_input(&tourn);
    }
    assert_eq!(
        editor.tags().len(),
        1,
        "case-insensitive duplicate tags should be rejected"
    );

    // Canonical casing adoption
    let tourn_canon = tournament_with_tags(&["Graveyard", "Big Mana"])?;
    let mut editor_canon = TagEditor::new();
    editor_canon.set_input("  graveyard  ");
    editor_canon.commit_pending(&tourn_canon);
    assert_eq!(
        editor_canon.tags(),
        &BTreeSet::from(["Graveyard".to_owned()]),
        "commit_pending should adopt canonical casing"
    );

    // Suggestions: empty caps at 10
    let all = [
        "Tag01", "Tag02", "Tag03", "Tag04", "Tag05", "Tag06", "Tag07", "Tag08", "Tag09", "Tag10", "Tag11",
        "Tag12",
    ];
    let tourn_12 = tournament_with_tags(&all)?;
    let empty_ed = TagEditor::new();
    let suggestions = empty_ed.suggestions(&tourn_12);
    assert_eq!(suggestions.len(), 10, "empty input suggestions cap at 10");
    assert_eq!(
        suggestions,
        vec![
            "Tag01", "Tag02", "Tag03", "Tag04", "Tag05", "Tag06", "Tag07", "Tag08", "Tag09", "Tag10",
        ],
        "empty input suggestions should be sorted alphabetically"
    );

    // Prefix-first suggestions capped at 8, excluding attached case-insensitively
    let tourn_pref = tournament_with_tags(&[
        "Artifact",
        "Art-Combo",
        "Art-Stax",
        "Artisan",
        "artillery",
        "Big Artifacts",
        "Cartographer",
        "Dark Arts",
        "Heartless",
        "Party",
        "Combo",
        "Ramp",
    ])?;
    let mut pref_ed = TagEditor::from_tags(BTreeSet::from(["artifact".to_owned()]));
    pref_ed.set_input("  ART  ");
    let pref_sugg = pref_ed.suggestions(&tourn_pref);
    assert_eq!(pref_sugg.len(), 8, "typed suggestions cap at 8");
    assert_eq!(
        pref_sugg,
        vec![
            "Art-Combo",
            "Art-Stax",
            "Artisan",
            "artillery",
            "Big Artifacts",
            "Cartographer",
            "Dark Arts",
            "Heartless",
        ],
        "prefix matches should precede substring matches"
    );

    // Select suggestion and remove tag
    pref_ed.select_suggestion("Combo");
    assert!(
        pref_ed.tags().contains("Combo"),
        "select_suggestion should insert tag"
    );
    assert_eq!(pref_ed.input_value(), "", "select_suggestion should clear input");
    pref_ed.remove_tag("Combo");
    assert!(!pref_ed.tags().contains("Combo"), "remove_tag should remove tag");

    Ok(())
}

#[test]
fn tag_filter_display_formats_variants() {
    assert_eq!(
        TagFilter::All.to_string(),
        "All Tags",
        "TagFilter::All display mismatch"
    );
    assert_eq!(
        TagFilter::Tag("Artifacts".to_owned()).to_string(),
        "Artifacts",
        "TagFilter::Tag display mismatch"
    );
}

#[test]
fn decks_list_filters_search_sort_and_tag_pills() -> anyhow::Result<()> {
    let tourn = tournament_with_tagged_decks()?;
    let mut app = TuiApp::with_tournament(tourn);
    press(&mut app, KeyCode::Char('3'));

    let list_out = render_screen(&mut app, 140, 40);
    assert!(list_out.contains("Urza"), "Urza should render in deck list");
    assert!(list_out.contains("Kinnan"), "Kinnan should render in deck list");
    assert!(list_out.contains("Atraxa"), "Atraxa should render in deck list");
    assert!(!list_out.contains("Retired"), "archived deck hidden by default");
    assert!(
        list_out.contains("#Artifacts"),
        "Artifacts tag pill should render"
    );

    // Case-insensitive tag search 'rAmP'
    press(&mut app, KeyCode::Char('/'));
    type_text(&mut app, "rAmP");
    press(&mut app, KeyCode::Enter);
    let search_out = render_screen(&mut app, 140, 40);
    assert!(
        search_out.contains("Kinnan"),
        "Kinnan should match tag search rAmP"
    );
    assert!(
        !search_out.contains("Urza"),
        "Urza should not match tag search rAmP"
    );

    // Clear filters -> show all
    press(&mut app, KeyCode::Char('c'));
    let cleared_out = render_screen(&mut app, 140, 40);
    assert!(cleared_out.contains("Urza"), "Urza visible after clear filters");
    assert!(
        cleared_out.contains("Kinnan"),
        "Kinnan visible after clear filters"
    );

    // Toggle archived
    press(&mut app, KeyCode::Char('a'));
    let arch_out = render_screen(&mut app, 140, 40);
    assert!(arch_out.contains("Retired"), "a toggles show_archived");
    press(&mut app, KeyCode::Char('a'));

    // Toggle precons only
    press(&mut app, KeyCode::Char('p'));
    let precon_out = render_screen(&mut app, 140, 40);
    assert!(precon_out.contains("Atraxa"), "precons_only keeps Atraxa");
    assert!(!precon_out.contains("Urza"), "precons_only hides Urza");
    press(&mut app, KeyCode::Char('p'));

    // Color filter: Green matches only Kinnan
    press(&mut app, KeyCode::Char('g'));
    let green_out = render_screen(&mut app, 140, 40);
    assert!(green_out.contains("Kinnan"), "Green filter matches Kinnan");
    assert!(!green_out.contains("Urza"), "Green filter excludes mono-U Urza");
    press(&mut app, KeyCode::Char('c'));

    // Cycle sort field
    press(&mut app, KeyCode::Char('s'));
    assert_eq!(
        app.view().decks.sort_by,
        DeckSortField::WinRate,
        "s from Elo should advance to WinRate"
    );

    Ok(())
}

#[test]
fn deck_editor_add_edit_validation_merge_and_delete_and_detail_tabs() -> anyhow::Result<()> {
    let mut tourn = tournament_with_tagged_decks()?;
    let urza = tourn.get_player_id(&"Urza".to_owned()).expect("Urza");
    let kinnan = tourn.get_player_id(&"Kinnan".to_owned()).expect("Kinnan");
    let atraxa = tourn.get_player_id(&"Atraxa".to_owned()).expect("Atraxa");
    let retired = tourn.get_player_id(&"Retired".to_owned()).expect("Retired");
    let g1 = tourn
        .create_match([urza, kinnan, atraxa, retired])?
        .record(urza)?;
    tourn.record_game(g1)?;

    let mut app = TuiApp::with_tournament(tourn);
    press(&mut app, KeyCode::Char('3'));

    // Add deck with empty name -> validation error
    press(&mut app, KeyCode::Char('n'));
    app.handle_key(ctrl('s'));
    assert!(
        app.view().decks.editor.as_ref().and_then(|e| e.error()).is_some(),
        "empty deck name must produce validation error"
    );

    // Duplicate name -> validation error
    type_text(&mut app, "Urza");
    app.handle_key(ctrl('s'));
    assert!(
        app.view()
            .decks
            .editor
            .as_ref()
            .and_then(|e| e.error())
            .is_some_and(|e| e.contains("already exists")),
        "duplicate deck name must produce validation error"
    );

    // Valid new deck with color & bracket
    app.handle_key(ctrl('u'));
    type_text(&mut app, "Vivi");
    press(&mut app, KeyCode::Tab);
    type_text(&mut app, "https://moxfield.com/decks/test-vivi");
    press(&mut app, KeyCode::Tab);
    type_text(&mut app, "Spellslinger burn");
    press(&mut app, KeyCode::Tab); // Colors
    press(&mut app, KeyCode::Char('u'));
    press(&mut app, KeyCode::Char('r'));
    press(&mut app, KeyCode::Tab); // Bracket
    press(&mut app, KeyCode::Char('3'));
    app.handle_key(ctrl('s'));

    assert!(
        app.view().decks.editor.is_none(),
        "valid deck save should close editor"
    );
    let t = app.tourn().require_tournament()?;
    let vivi_id = t
        .get_player_id(&"Vivi".to_owned())
        .expect("Vivi should be registered");
    let vivi_info = t.get_player_info(&vivi_id).expect("Vivi info");
    assert_eq!(
        vivi_info.color_identity(),
        ColorIdentity::IZZET,
        "Vivi should be Izzet"
    );
    assert_eq!(vivi_info.bracket(), Some(Bracket::Upgraded), "Vivi should be B3");

    // Inspect Urza detail and cycle all 4 detail tabs
    app.view_mut().decks.open_detail(urza);
    for (idx, expected) in [
        (DetailTab::Overview, "Turn-Order Seat Performance"),
        (DetailTab::VsDecks, "Opponent Deck"),
        (
            DetailTab::VsIdentities,
            "Performance vs. Opposing Color Identities",
        ),
        (DetailTab::Matches, "WIN"),
    ] {
        let out = render_screen(&mut app, 130, 44);
        assert_eq!(app.view().decks.detail_tab, idx, "detail tab should match");
        assert!(
            out.contains(expected),
            "detail tab {idx:?} should render '{expected}'"
        );
        press(&mut app, KeyCode::Tab);
    }

    // Verify Enter on vs.Decks tab jumps to opponent detail
    press(&mut app, KeyCode::Tab); // Overview -> VsDecks
    assert_eq!(
        app.view().decks.detail_tab,
        DetailTab::VsDecks,
        "Tab from Overview should enter VsDecks"
    );
    press(&mut app, KeyCode::Enter);
    assert_ne!(
        app.view().decks.selected_deck,
        Some(urza),
        "Enter on VsDecks should jump to opponent detail"
    );
    app.view_mut().decks.open_detail(urza);

    // Practice This Deck -> switches to Play in TargetDeck mode and generates pod
    press(&mut app, KeyCode::Char('p'));
    assert_eq!(
        app.view().screen,
        ScreenKind::Play,
        "Practice This Deck should navigate to Play screen"
    );
    assert!(
        app.view().play.current_matchup.is_some(),
        "Practice This Deck should generate a pod immediately"
    );
    assert_eq!(
        app.view().play.current_target,
        Some(urza),
        "Practice pod target should be Urza"
    );

    // Edit Vivi, merge Kinnan into Vivi end-to-end via TuiApp, then delete Vivi
    app.handle_key(self::common::alt('3'));
    press(&mut app, KeyCode::Esc); // back to list
    app.view_mut().decks.open_detail(vivi_id);
    press(&mut app, KeyCode::Char('e'));
    // Navigate to MergePicker (8 Tabs from Name: Moxfield, Desc, Colors, Bracket, Tags, Precon, Archived, MergePicker)
    for _ in 0..8 {
        press(&mut app, KeyCode::Tab);
    }
    press(&mut app, KeyCode::Enter); // Open merge DeckPickerModal
    type_text(&mut app, "Kinnan");
    press(&mut app, KeyCode::Enter); // Select Kinnan
    press(&mut app, KeyCode::Tab); // Move to MergeButton
    press(&mut app, KeyCode::Enter); // Execute merge
    assert!(
        app.view().decks.editor.is_none(),
        "merging deck should close editor"
    );
    assert!(
        app.tourn()
            .require_tournament()?
            .get_player_id(&"Kinnan".to_owned())
            .is_none(),
        "merged deck Kinnan should be removed from tournament"
    );
    assert_eq!(
        app.tourn()
            .require_tournament()?
            .get_registered_player(vivi_id)
            .map(|p| p.stats().games()),
        Some(1),
        "Vivi should absorb Kinnan's 1 recorded game"
    );

    // Use keyboard delete flow via editor Confirm Delete
    press(&mut app, KeyCode::Char('e'));
    // Navigate to DeleteButton (10 Tabs from Name: Moxfield, Desc, Colors, Bracket, Tags, Precon, Archived, MergePicker, MergeButton, DeleteButton)
    for _ in 0..10 {
        press(&mut app, KeyCode::Tab);
    }
    press(&mut app, KeyCode::Enter);
    let del_prompt = render_screen(&mut app, 120, 40);
    assert!(
        del_prompt.contains("Delete deck & its games?"),
        "delete button should prompt confirmation"
    );
    press(&mut app, KeyCode::Char('y'));
    assert!(
        app.tourn()
            .require_tournament()?
            .get_player_id(&"Vivi".to_owned())
            .is_none(),
        "confirmed delete should remove Vivi"
    );
    assert!(
        app.view().decks.selected_deck.is_none(),
        "deleting inspected deck should close detail view"
    );

    Ok(())
}
