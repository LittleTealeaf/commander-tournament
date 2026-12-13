use commander_tournament_core::{
    player::{
        PlayerId,
        bracket::Bracket,
        color::{ColorIdentity, MtgColor},
        info::PlayerInfo,
    },
    tournament::Tournament,
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Clear, Paragraph},
};
use strum::VariantArray;

use crate::{
    theme::{
        COLORS, button_span, card_block, color, color_accent, danger_button_span, segment_span, surface_style,
    },
    widgets::{DeckPicker, DeckPickerModal, DeckPickerOut, TagEditor, TextInput, fixed_centered_rect},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorField {
    Name,
    Moxfield,
    Description,
    Colors,
    Bracket,
    Tags,
    Precon,
    Archived,
    MergePicker,
    MergeButton,
    DeleteButton,
    CancelButton,
    SaveButton,
}

#[derive(Debug, Clone)]
pub enum DeckEditorOut {
    None,
    Save {
        editing_id: Option<PlayerId>,
        info: PlayerInfo,
    },
    Merge {
        target: PlayerId,
        other: PlayerId,
    },
    Delete(PlayerId),
    Close,
}

#[derive(Debug)]
pub struct DeckEditor {
    editing_id: Option<PlayerId>,
    name: TextInput,
    description: TextInput,
    color_identity: ColorIdentity,
    bracket: Option<Bracket>,
    moxfield_input: TextInput,
    is_precon: bool,
    is_archived: bool,
    tag_editor: TagEditor,
    merge_picker: DeckPicker,
    merge_modal: Option<DeckPickerModal>,
    confirm_delete: bool,
    error: Option<String>,
    focused_field: EditorField,
}

impl DeckEditor {
    #[must_use]
    pub const fn new_deck() -> Self {
        Self {
            editing_id: None,
            name: TextInput::new(),
            description: TextInput::new(),
            color_identity: ColorIdentity::COLORLESS,
            bracket: None,
            moxfield_input: TextInput::new(),
            is_precon: false,
            is_archived: false,
            tag_editor: TagEditor::new(),
            merge_picker: DeckPicker::all_decks("Search deck to absorb into this deck..."),
            merge_modal: None,
            confirm_delete: false,
            error: None,
            focused_field: EditorField::Name,
        }
    }

    #[must_use]
    pub fn from_existing(id: PlayerId, info: &PlayerInfo) -> Self {
        Self {
            editing_id: Some(id),
            name: TextInput::with_value(info.name().clone()),
            description: TextInput::with_value(info.description().clone()),
            color_identity: info.color_identity(),
            bracket: info.bracket(),
            moxfield_input: TextInput::with_value(info.moxfield_id().cloned().unwrap_or_default()),
            is_precon: info.is_precon(),
            is_archived: info.is_archived(),
            tag_editor: TagEditor::from_tags(info.tags().clone()),
            merge_picker: DeckPicker::all_decks("Search deck to absorb into this deck..."),
            merge_modal: None,
            confirm_delete: false,
            error: None,
            focused_field: EditorField::Name,
        }
    }

    #[must_use]
    pub const fn editing_id(&self) -> Option<PlayerId> {
        self.editing_id
    }

    #[must_use]
    pub const fn focused_field(&self) -> EditorField {
        self.focused_field
    }

    pub fn set_name<S: Into<String>>(&mut self, name: S) {
        self.name.set_value(name);
        self.error = None;
    }

    pub fn set_description<S: Into<String>>(&mut self, desc: S) {
        self.description.set_value(desc);
    }

    pub fn set_moxfield<S: Into<String>>(&mut self, moxfield: S) {
        self.moxfield_input.set_value(moxfield);
    }

    pub const fn toggle_color(&mut self, mtg_color: MtgColor) {
        if self.color_identity.has_color(mtg_color) {
            self.color_identity.remove_color(mtg_color);
        } else {
            self.color_identity.add_color(mtg_color);
        }
    }

    pub const fn set_bracket(&mut self, bracket: Option<Bracket>) {
        self.bracket = bracket;
    }

    pub const fn set_precon(&mut self, is_precon: bool) {
        self.is_precon = is_precon;
    }

    pub const fn set_archived(&mut self, is_archived: bool) {
        self.is_archived = is_archived;
    }

    #[must_use]
    pub const fn tag_editor(&self) -> &TagEditor {
        &self.tag_editor
    }

    pub const fn tag_editor_mut(&mut self) -> &mut TagEditor {
        &mut self.tag_editor
    }

    pub const fn select_merge_deck(&mut self, other: Option<PlayerId>) {
        self.merge_picker.set_selected(other);
    }

    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    fn fields(&self) -> Vec<EditorField> {
        let mut fields = vec![
            EditorField::Name,
            EditorField::Moxfield,
            EditorField::Description,
            EditorField::Colors,
            EditorField::Bracket,
            EditorField::Tags,
            EditorField::Precon,
            EditorField::Archived,
        ];
        if self.editing_id.is_some() {
            fields.push(EditorField::MergePicker);
            fields.push(EditorField::MergeButton);
            fields.push(EditorField::DeleteButton);
        }
        fields.push(EditorField::CancelButton);
        fields.push(EditorField::SaveButton);
        fields
    }

    fn next_field(&mut self) {
        let fields = self.fields();
        let idx = fields.iter().position(|&f| f == self.focused_field).unwrap_or(0);
        if let Some(&next) = fields.get((idx + 1) % fields.len()) {
            self.focused_field = next;
        }
    }

    fn prev_field(&mut self) {
        let fields = self.fields();
        let idx = fields.iter().position(|&f| f == self.focused_field).unwrap_or(0);
        let prev_idx = if idx == 0 { fields.len() - 1 } else { idx - 1 };
        if let Some(&prev) = fields.get(prev_idx) {
            self.focused_field = prev;
        }
    }

    fn to_player_info(&self) -> PlayerInfo {
        let mut info = PlayerInfo::new(self.name.value().trim().to_owned())
            .with_description(self.description.value().trim().to_owned())
            .with_color_identity(self.color_identity)
            .with_bracket(self.bracket)
            .with_is_precon(self.is_precon)
            .with_is_archived(self.is_archived)
            .with_tags(self.tag_editor.tags().iter().cloned());

        let moxfield = self.moxfield_input.value().trim();
        if moxfield.is_empty() {
            info.clear_moxfield_id();
        } else {
            info.set_moxfield_id(moxfield.to_owned());
        }

        info
    }

    pub fn submit(&mut self, tournament: &Tournament) -> DeckEditorOut {
        let trimmed_name = self.name.value().trim().to_owned();
        if trimmed_name.is_empty() {
            self.error = Some("Deck name cannot be empty.".to_owned());
            return DeckEditorOut::None;
        }

        if let Some(existing_id) = tournament.get_player_id(&trimmed_name)
            && Some(existing_id) != self.editing_id
        {
            self.error = Some(format!("A deck named \"{trimmed_name}\" already exists."));
            return DeckEditorOut::None;
        }

        self.tag_editor.commit_pending(tournament);

        DeckEditorOut::Save {
            editing_id: self.editing_id,
            info: self.to_player_info(),
        }
    }

    pub fn confirm_merge(&mut self) -> DeckEditorOut {
        if let (Some(target), Some(other)) = (self.editing_id, self.merge_picker.selected())
            && target != other
        {
            self.merge_picker.clear();
            return DeckEditorOut::Merge { target, other };
        }
        DeckEditorOut::None
    }

    fn cycle_bracket(&mut self, forward: bool) {
        let options: [Option<Bracket>; 6] = [
            None,
            Some(Bracket::Exhibition),
            Some(Bracket::Core),
            Some(Bracket::Upgraded),
            Some(Bracket::Optimized),
            Some(Bracket::Cedh),
        ];
        let idx = options.iter().position(|&b| b == self.bracket).unwrap_or(0);
        let next_idx = if forward {
            (idx + 1) % options.len()
        } else if idx == 0 {
            options.len() - 1
        } else {
            idx - 1
        };
        if let Some(&b) = options.get(next_idx) {
            self.bracket = b;
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent, tournament: &Tournament) -> DeckEditorOut {
        if let Some(mut modal) = self.merge_modal.take() {
            match modal.handle_key(key) {
                Some(DeckPickerOut::Selected(id)) => {
                    self.merge_picker.set_selected(Some(id));
                }
                Some(DeckPickerOut::Cancelled) => {}
                None => {
                    self.merge_modal = Some(modal);
                }
            }
            return DeckEditorOut::None;
        }

        if self.confirm_delete {
            match key.code {
                KeyCode::Char('y' | 'Y') | KeyCode::Enter => {
                    self.confirm_delete = false;
                    if let Some(id) = self.editing_id {
                        return DeckEditorOut::Delete(id);
                    }
                }
                KeyCode::Char('n' | 'N') | KeyCode::Esc => {
                    self.confirm_delete = false;
                }
                _ => {}
            }
            return DeckEditorOut::None;
        }

        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);

        match key.code {
            KeyCode::Esc => return DeckEditorOut::Close,
            KeyCode::Char('s') | KeyCode::Enter if ctrl => return self.submit(tournament),
            KeyCode::Tab => {
                self.next_field();
                return DeckEditorOut::None;
            }
            KeyCode::BackTab => {
                self.prev_field();
                return DeckEditorOut::None;
            }
            _ => {}
        }

        match self.focused_field {
            EditorField::Name => match key.code {
                KeyCode::Down | KeyCode::Enter => self.next_field(),
                KeyCode::Up => self.prev_field(),
                _ => {
                    if self.name.handle_key(key) {
                        self.error = None;
                    }
                }
            },
            EditorField::Moxfield => match key.code {
                KeyCode::Down | KeyCode::Enter => self.next_field(),
                KeyCode::Up => self.prev_field(),
                _ => {
                    let _ = self.moxfield_input.handle_key(key);
                }
            },
            EditorField::Description => match key.code {
                KeyCode::Down | KeyCode::Enter => self.next_field(),
                KeyCode::Up => self.prev_field(),
                _ => {
                    let _ = self.description.handle_key(key);
                }
            },
            EditorField::Colors => match key.code {
                KeyCode::Down => self.next_field(),
                KeyCode::Up => self.prev_field(),
                KeyCode::Char('w' | '1') => self.toggle_color(MtgColor::White),
                KeyCode::Char('u' | '2') => self.toggle_color(MtgColor::Blue),
                KeyCode::Char('b' | '3') => self.toggle_color(MtgColor::Black),
                KeyCode::Char('r' | '4') => self.toggle_color(MtgColor::Red),
                KeyCode::Char('g' | '5') => self.toggle_color(MtgColor::Green),
                KeyCode::Char('0') => self.color_identity = ColorIdentity::COLORLESS,
                _ => {}
            },
            EditorField::Bracket => match key.code {
                KeyCode::Down => self.next_field(),
                KeyCode::Up => self.prev_field(),
                KeyCode::Left | KeyCode::Char('h') => self.cycle_bracket(false),
                KeyCode::Right | KeyCode::Char('l') => self.cycle_bracket(true),
                KeyCode::Char('0') => self.bracket = None,
                KeyCode::Char(c @ '1'..='5') => {
                    let num = (c as u8) - b'0';
                    self.bracket = Bracket::from_number(num);
                }
                _ => {}
            },
            EditorField::Tags => {
                let _ = self.tag_editor.handle_key(key, tournament);
            }
            EditorField::Precon => match key.code {
                KeyCode::Down => self.next_field(),
                KeyCode::Up => self.prev_field(),
                KeyCode::Char(' ') | KeyCode::Enter => self.is_precon = !self.is_precon,
                _ => {}
            },
            EditorField::Archived => match key.code {
                KeyCode::Down => self.next_field(),
                KeyCode::Up => self.prev_field(),
                KeyCode::Char(' ') | KeyCode::Enter => self.is_archived = !self.is_archived,
                _ => {}
            },
            EditorField::MergePicker => match key.code {
                KeyCode::Down => self.next_field(),
                KeyCode::Up => self.prev_field(),
                KeyCode::Enter | KeyCode::Char(' ' | 'p') => {
                    self.merge_modal = Some(
                        self.merge_picker
                            .open_modal("Select Deck to Absorb Into This Deck", tournament),
                    );
                }
                KeyCode::Backspace | KeyCode::Delete => self.merge_picker.clear(),
                _ => {}
            },
            EditorField::MergeButton => match key.code {
                KeyCode::Down | KeyCode::Right => self.next_field(),
                KeyCode::Up | KeyCode::Left => self.prev_field(),
                KeyCode::Enter | KeyCode::Char(' ') => return self.confirm_merge(),
                _ => {}
            },
            EditorField::DeleteButton => match key.code {
                KeyCode::Down | KeyCode::Right => self.next_field(),
                KeyCode::Up | KeyCode::Left => self.prev_field(),
                KeyCode::Enter | KeyCode::Char(' ') if self.editing_id.is_some() => {
                    self.confirm_delete = true;
                }
                _ => {}
            },
            EditorField::CancelButton => match key.code {
                KeyCode::Down | KeyCode::Right => self.next_field(),
                KeyCode::Up | KeyCode::Left => self.prev_field(),
                KeyCode::Enter | KeyCode::Char(' ') => return DeckEditorOut::Close,
                _ => {}
            },
            EditorField::SaveButton => match key.code {
                KeyCode::Down | KeyCode::Right => self.next_field(),
                KeyCode::Up | KeyCode::Left => self.prev_field(),
                KeyCode::Enter | KeyCode::Char(' ') => return self.submit(tournament),
                _ => {}
            },
        }

        DeckEditorOut::None
    }

    pub fn render(&self, frame: &mut Frame, area: Rect, tournament: &Tournament) {
        let height = if self.editing_id.is_some() { 26 } else { 20 };
        let popup = fixed_centered_rect(96, height, area);
        frame.render_widget(Clear, popup);

        let heading = if self.editing_id.is_some() {
            "Edit Deck (Tab fields, Ctrl+S save, Esc close)"
        } else {
            "Add New Deck (Tab fields, Ctrl+S save, Esc close)"
        };

        let outer = card_block(heading, true);
        let inner = outer.inner(popup);
        frame.render_widget(outer, popup);

        if inner.height < 12 || inner.width < 24 {
            return;
        }

        let merge_h = if self.editing_id.is_some() { 4 } else { 0 };
        let err_h = u16::from(self.error.is_some());

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(2),
                Constraint::Length(2),
                Constraint::Length(2),
                Constraint::Length(2),
                Constraint::Length(2),
                Constraint::Length(3),
                Constraint::Length(1),
                Constraint::Length(merge_h),
                Constraint::Length(err_h),
                Constraint::Min(1),
            ])
            .split(inner);

        if let Some(&r) = chunks.first() {
            render_labeled_input(
                frame,
                r,
                "Deck / Commander Name",
                &self.name,
                "e.g. Anim Pakal, Thousandth Moon",
                self.focused_field == EditorField::Name,
            );
        }
        if let Some(&r) = chunks.get(1) {
            render_labeled_input(
                frame,
                r,
                "Moxfield URL or ID (optional)",
                &self.moxfield_input,
                "https://moxfield.com/decks/...",
                self.focused_field == EditorField::Moxfield,
            );
        }
        if let Some(&r) = chunks.get(2) {
            render_labeled_input(
                frame,
                r,
                "Description / Notes (optional)",
                &self.description,
                "Strategy, archetype, or notes...",
                self.focused_field == EditorField::Description,
            );
        }
        if let Some(&r) = chunks.get(3) {
            let focused = self.focused_field == EditorField::Colors;
            let mut spans = vec![Span::styled(
                format!("Color Identity ({}): ", self.color_identity),
                Style::new()
                    .fg(if focused {
                        color(COLORS.blue)
                    } else {
                        color(COLORS.subtext1)
                    })
                    .add_modifier(if focused {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            )];
            for &mtg_color in MtgColor::VARIANTS {
                let selected = self.color_identity.has_color(mtg_color);
                let style = if selected {
                    Style::new()
                        .fg(color(COLORS.crust))
                        .bg(color(color_accent(mtg_color)))
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::new().fg(color(COLORS.subtext1)).bg(color(COLORS.surface1))
                };
                spans.push(Span::styled(format!(" {} ", mtg_color.letter()), style));
                spans.push(Span::raw(" "));
            }
            spans.push(Span::styled(
                "(w/u/b/r/g toggle, 0 colorless)",
                Style::new().fg(color(COLORS.overlay1)),
            ));
            frame.render_widget(Paragraph::new(Line::from(spans)).style(surface_style()), r);
        }
        if let Some(&r) = chunks.get(4) {
            let focused = self.focused_field == EditorField::Bracket;
            let mut spans = vec![Span::styled(
                "Commander Bracket (←/→ or 0–5): ",
                Style::new()
                    .fg(if focused {
                        color(COLORS.blue)
                    } else {
                        color(COLORS.subtext1)
                    })
                    .add_modifier(if focused {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            )];
            spans.push(segment_span("None", self.bracket.is_none()));
            spans.push(Span::raw(" "));
            for &b in Bracket::VARIANTS {
                spans.push(segment_span(
                    &format!("B{} · {}", b.number(), b.name()),
                    self.bracket == Some(b),
                ));
                spans.push(Span::raw(" "));
            }
            frame.render_widget(Paragraph::new(Line::from(spans)).style(surface_style()), r);
        }
        if let Some(&r) = chunks.get(5) {
            self.tag_editor
                .render(frame, r, tournament, self.focused_field == EditorField::Tags);
        }
        if let Some(&r) = chunks.get(6) {
            let p_foc = self.focused_field == EditorField::Precon;
            let a_foc = self.focused_field == EditorField::Archived;
            let p_box = if self.is_precon { "[x]" } else { "[ ]" };
            let a_box = if self.is_archived { "[x]" } else { "[ ]" };
            let line = Line::from(vec![
                Span::styled(
                    format!("{p_box} Precon "),
                    Style::new()
                        .fg(if p_foc {
                            color(COLORS.blue)
                        } else {
                            color(COLORS.text)
                        })
                        .add_modifier(if p_foc { Modifier::BOLD } else { Modifier::empty() }),
                ),
                Span::raw("    "),
                Span::styled(
                    format!("{a_box} Archived (exclude from active pods)"),
                    Style::new()
                        .fg(if a_foc {
                            color(COLORS.blue)
                        } else {
                            color(COLORS.text)
                        })
                        .add_modifier(if a_foc { Modifier::BOLD } else { Modifier::empty() }),
                ),
            ]);
            frame.render_widget(Paragraph::new(line).style(surface_style()), r);
        }

        if let Some(editing_id) = self.editing_id
            && let Some(&r) = chunks.get(7)
        {
            let merge_source = self.merge_picker.selected();
            let can_merge = merge_source.is_some_and(|other| other != editing_id);
            let picker_foc = self.focused_field == EditorField::MergePicker;
            let btn_foc = self.focused_field == EditorField::MergeButton;
            let label = self.merge_picker.display_label(tournament);

            let hint = match merge_source {
                Some(other) if other == editing_id => Span::styled(
                    "Choose a different deck to merge.",
                    Style::new().fg(color(COLORS.yellow)),
                ),
                Some(other) => {
                    let other_name = tournament
                        .get_player_display_name(&other)
                        .unwrap_or_else(|| format!("Deck {other:?}"));
                    Span::styled(
                        format!(
                            "Reassigns all matches from \"{other_name}\" into this deck and replays Elo."
                        ),
                        Style::new().fg(color(COLORS.subtext1)),
                    )
                }
                None => Span::styled(
                    "Absorb a duplicate or retired deck's match history into this deck.",
                    Style::new().fg(color(COLORS.subtext0)),
                ),
            };

            let lines = vec![
                Line::from(Span::styled(
                    "Merge Another Deck Into This One",
                    Style::new()
                        .fg(color(COLORS.subtext1))
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(vec![
                    Span::styled(
                        format!(" {label} "),
                        Style::new().fg(color(COLORS.text)).bg(if picker_foc {
                            color(COLORS.surface2)
                        } else {
                            color(COLORS.surface1)
                        }),
                    ),
                    Span::raw("  "),
                    if can_merge {
                        danger_button_span("Merge Into This Deck", btn_foc)
                    } else {
                        button_span("Merge Into This Deck", false, false, false)
                    },
                ]),
                Line::from(hint),
            ];
            frame.render_widget(Paragraph::new(lines).style(surface_style()), r);
        }

        if let (Some(err), Some(&r)) = (&self.error, chunks.get(8)) {
            frame.render_widget(
                Paragraph::new(Span::styled(err.clone(), Style::new().fg(color(COLORS.red))))
                    .style(surface_style()),
                r,
            );
        }

        if let Some(&footer_rect) = chunks.get(9) {
            let mut spans = Vec::new();
            if self.editing_id.is_some() {
                if self.confirm_delete {
                    spans.push(Span::styled(
                        "Delete deck & its games? ",
                        Style::new().fg(color(COLORS.red)).add_modifier(Modifier::BOLD),
                    ));
                    spans.push(button_span("Keep (n/Esc)", false, true, false));
                    spans.push(Span::raw(" "));
                    spans.push(danger_button_span("Confirm Delete (y)", true));
                } else {
                    spans.push(danger_button_span(
                        "Delete Deck",
                        self.focused_field == EditorField::DeleteButton,
                    ));
                }
                spans.push(Span::raw("   "));
            }

            let save_label = if self.editing_id.is_some() {
                "Save Changes"
            } else {
                "Add Deck"
            };
            spans.push(button_span(
                "Cancel",
                false,
                true,
                self.focused_field == EditorField::CancelButton,
            ));
            spans.push(Span::raw(" "));
            spans.push(button_span(
                save_label,
                true,
                true,
                self.focused_field == EditorField::SaveButton,
            ));

            frame.render_widget(
                Paragraph::new(Line::from(spans)).style(surface_style()),
                footer_rect,
            );
        }

        if let Some(modal) = &self.merge_modal {
            modal.render(frame, area);
        }
    }
}

fn render_labeled_input(
    frame: &mut Frame,
    area: Rect,
    label: &str,
    input: &TextInput,
    placeholder: &str,
    focused: bool,
) {
    let label_line = Line::from(Span::styled(
        label.to_owned(),
        Style::new()
            .fg(if focused {
                color(COLORS.blue)
            } else {
                color(COLORS.subtext1)
            })
            .add_modifier(if focused {
                Modifier::BOLD
            } else {
                Modifier::empty()
            }),
    ));
    let mut input_line = input.render_line(placeholder, focused);
    input_line.spans.insert(
        0,
        Span::styled(
            "  > ",
            Style::new().fg(if focused {
                color(COLORS.blue)
            } else {
                color(COLORS.overlay0)
            }),
        ),
    );
    frame.render_widget(
        Paragraph::new(vec![label_line, input_line]).style(surface_style()),
        area,
    );
}
