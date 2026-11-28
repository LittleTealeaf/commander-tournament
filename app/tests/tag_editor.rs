use std::collections::BTreeSet;

use commander_tournament::{
    Model,
    components::{TagEditor, TagEditorMsg},
};
use commander_tournament_core::{player::info::PlayerInfo, tournament::Tournament};

fn tournament_with_tags(tags: &[&str]) -> anyhow::Result<Tournament> {
    let mut tourn = Tournament::new();
    tourn.register_player(PlayerInfo::new("Deck".to_owned()).with_tags(tags.iter().copied()))?;
    Ok(tourn)
}

#[test]
fn new_starts_empty_and_from_tags_initializes() {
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
}

#[test]
fn add_custom_tag_via_input_changed_and_add_from_input() -> anyhow::Result<()> {
    let tourn = Tournament::new();
    let mut editor = TagEditor::new();

    editor.update(TagEditorMsg::InputChanged("Landfall".to_owned()), &tourn)?;
    editor.update(TagEditorMsg::AddFromInput, &tourn)?;

    assert_eq!(
        editor.tags(),
        &BTreeSet::from(["Landfall".to_owned()]),
        "AddFromInput should add a new custom tag"
    );

    editor.update(TagEditorMsg::AddFromInput, &tourn)?;
    assert_eq!(
        editor.tags().len(),
        1,
        "AddFromInput after input was cleared should be a no-op"
    );
    Ok(())
}

#[test]
fn trims_whitespace_and_rejects_blank_input() -> anyhow::Result<()> {
    let tourn = Tournament::new();
    let mut editor = TagEditor::new();

    for blank in ["", "   ", "\t\n\r "] {
        editor.update(TagEditorMsg::InputChanged(blank.to_owned()), &tourn)?;
        editor.update(TagEditorMsg::AddFromInput, &tourn)?;
    }
    assert!(
        editor.tags().is_empty(),
        "empty and whitespace-only inputs should not add tags"
    );

    editor.update(
        TagEditorMsg::InputChanged("  Spellslinger \n\t".to_owned()),
        &tourn,
    )?;
    editor.update(TagEditorMsg::AddFromInput, &tourn)?;
    assert_eq!(
        editor.tags(),
        &BTreeSet::from(["Spellslinger".to_owned()]),
        "input should be trimmed before insertion"
    );
    Ok(())
}

#[test]
fn deduplicates_case_insensitively_when_adding() -> anyhow::Result<()> {
    let tourn = Tournament::new();
    let mut editor = TagEditor::new();

    editor.update(TagEditorMsg::InputChanged("Combo".to_owned()), &tourn)?;
    editor.update(TagEditorMsg::AddFromInput, &tourn)?;

    for dup in ["Combo", "combo", "COMBO", "  cOmBo  "] {
        editor.update(TagEditorMsg::InputChanged(dup.to_owned()), &tourn)?;
        editor.update(TagEditorMsg::AddFromInput, &tourn)?;
    }

    assert_eq!(
        editor.tags(),
        &BTreeSet::from(["Combo".to_owned()]),
        "duplicate tags differing only in case should be rejected"
    );
    Ok(())
}

#[test]
fn commit_pending_adopts_canonical_casing_from_tournament() -> anyhow::Result<()> {
    let tourn = tournament_with_tags(&["Graveyard", "Big Mana"])?;
    let mut editor = TagEditor::new();

    editor.update(TagEditorMsg::InputChanged("  graveyard  ".to_owned()), &tourn)?;
    editor.commit_pending(&tourn);

    assert_eq!(
        editor.tags(),
        &BTreeSet::from(["Graveyard".to_owned()]),
        "commit_pending should adopt canonical casing from existing tournament tags"
    );

    editor.commit_pending(&tourn);
    assert_eq!(
        editor.tags(),
        &BTreeSet::from(["Graveyard".to_owned()]),
        "calling commit_pending with cleared input should be a no-op"
    );
    Ok(())
}

#[test]
fn select_suggestion_adds_tag_clears_input_and_deduplicates() -> anyhow::Result<()> {
    let tourn = tournament_with_tags(&["Artifacts", "Combo", "Ramp"])?;
    let mut editor = TagEditor::new();

    editor.update(TagEditorMsg::InputChanged("ar".to_owned()), &tourn)?;
    editor.update(TagEditorMsg::SelectSuggestion("Artifacts".to_owned()), &tourn)?;

    assert_eq!(
        editor.tags(),
        &BTreeSet::from(["Artifacts".to_owned()]),
        "SelectSuggestion should insert the selected tag"
    );

    // Input should have been cleared, so commit_pending should not add "ar".
    editor.commit_pending(&tourn);
    assert_eq!(
        editor.tags(),
        &BTreeSet::from(["Artifacts".to_owned()]),
        "SelectSuggestion should clear pending input"
    );

    editor.update(TagEditorMsg::SelectSuggestion("artifacts".to_owned()), &tourn)?;
    editor.update(TagEditorMsg::SelectSuggestion("   ".to_owned()), &tourn)?;
    assert_eq!(
        editor.tags(),
        &BTreeSet::from(["Artifacts".to_owned()]),
        "SelectSuggestion should ignore duplicates (case-insensitively) and blanks"
    );
    Ok(())
}

#[test]
fn remove_tag_removes_existing_tag() -> anyhow::Result<()> {
    let tourn = Tournament::new();
    let mut editor = TagEditor::from_tags(BTreeSet::from(["Artifacts".to_owned(), "Combo".to_owned()]));

    editor.update(TagEditorMsg::RemoveTag("Artifacts".to_owned()), &tourn)?;
    assert_eq!(
        editor.tags(),
        &BTreeSet::from(["Combo".to_owned()]),
        "RemoveTag should remove the specified tag"
    );

    editor.update(TagEditorMsg::RemoveTag("Missing".to_owned()), &tourn)?;
    assert_eq!(
        editor.tags(),
        &BTreeSet::from(["Combo".to_owned()]),
        "RemoveTag for a missing tag should leave remaining tags intact"
    );
    Ok(())
}

#[test]
fn suggestions_empty_input_caps_at_10_and_excludes_attached() -> anyhow::Result<()> {
    let all = [
        "Tag01", "Tag02", "Tag03", "Tag04", "Tag05", "Tag06", "Tag07", "Tag08", "Tag09", "Tag10", "Tag11",
        "Tag12",
    ];
    let tourn = tournament_with_tags(&all)?;

    let empty_editor = TagEditor::new();
    let suggestions = empty_editor.suggestions(&tourn);
    assert_eq!(
        suggestions.len(),
        10,
        "empty input should return at most 10 suggestions"
    );
    assert_eq!(
        suggestions,
        vec![
            "Tag01", "Tag02", "Tag03", "Tag04", "Tag05", "Tag06", "Tag07", "Tag08", "Tag09", "Tag10",
        ],
        "empty input suggestions should be sorted alphabetically"
    );

    let editor = TagEditor::from_tags(BTreeSet::from(["tag01".to_owned(), "Tag03".to_owned()]));
    let filtered = editor.suggestions(&tourn);
    assert_eq!(
        filtered,
        vec![
            "Tag02", "Tag04", "Tag05", "Tag06", "Tag07", "Tag08", "Tag09", "Tag10", "Tag11", "Tag12",
        ],
        "suggestions should exclude already-attached tags case-insensitively"
    );
    Ok(())
}

#[test]
fn suggestions_typing_orders_prefix_before_substring_and_caps_at_8() -> anyhow::Result<()> {
    let tourn = tournament_with_tags(&[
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

    let mut editor = TagEditor::from_tags(BTreeSet::from(["artifact".to_owned()]));
    editor.update(TagEditorMsg::InputChanged("  ART  ".to_owned()), &tourn)?;

    let suggestions = editor.suggestions(&tourn);
    assert_eq!(
        suggestions.len(),
        8,
        "typing suggestions should be capped at 8 results"
    );
    assert_eq!(
        suggestions,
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
        "prefix matches should appear before substring matches with alphabetical tie-break, excluding attached tags"
    );
    Ok(())
}
