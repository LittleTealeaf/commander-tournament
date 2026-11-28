use std::collections::BTreeSet;

use commander_tournament_core::tournament::Tournament;
use iced::{
    Element, Length,
    alignment::Vertical,
    widget::{button, column, container, row, text, text_input},
};
use iced_tea::{Component, Model, Signal};
use nerd_font_symbols::md;

use crate::{
    fonts::FONT_MEDIUM,
    style::{self, COLORS},
};

#[derive(Debug, Clone)]
pub enum TagEditorMsg {
    InputChanged(String),
    AddFromInput,
    SelectSuggestion(String),
    RemoveTag(String),
}

#[derive(Debug, Clone, Default)]
pub struct TagEditor {
    tags: BTreeSet<String>,
    input: String,
}

impl TagEditor {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            tags: BTreeSet::new(),
            input: String::new(),
        }
    }

    #[must_use]
    pub const fn from_tags(tags: BTreeSet<String>) -> Self {
        Self {
            tags,
            input: String::new(),
        }
    }

    #[must_use]
    pub const fn tags(&self) -> &BTreeSet<String> {
        &self.tags
    }

    fn has_tag_ignore_case(&self, tag: &str) -> bool {
        self.tags
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(tag))
    }

    pub fn commit_pending(&mut self, tournament: &Tournament) {
        let trimmed = self.input.trim();
        if !trimmed.is_empty() && !self.has_tag_ignore_case(trimmed) {
            let canonical = tournament
                .all_tags()
                .into_iter()
                .find(|existing| existing.eq_ignore_ascii_case(trimmed))
                .unwrap_or_else(|| trimmed.to_owned());
            self.tags.insert(canonical);
        }
        self.input.clear();
    }

    #[must_use]
    pub fn suggestions(&self, tournament: &Tournament) -> Vec<String> {
        let unused = tournament
            .all_tags()
            .into_iter()
            .filter(|tag| !self.has_tag_ignore_case(tag));

        let query = self.input.trim();
        if query.is_empty() {
            return unused.take(10).collect();
        }

        let query_lower = query.to_lowercase();
        let mut matches: Vec<String> = unused
            .filter(|tag| tag.to_lowercase().contains(&query_lower))
            .collect();
        matches.sort_by(|a, b| {
            let a_prefix = a.to_lowercase().starts_with(&query_lower);
            let b_prefix = b.to_lowercase().starts_with(&query_lower);
            b_prefix.cmp(&a_prefix).then_with(|| a.cmp(b))
        });
        matches.truncate(8);
        matches
    }
}

impl Model for TagEditor {
    type Message = TagEditorMsg;
    type OutMessage = ();
    type Context<'a>
        = &'a Tournament
    where
        Self: 'a;

    fn update<'a>(
        &'a mut self,
        message: Self::Message,
        context: Self::Context<'a>,
    ) -> anyhow::Result<Signal<Self::Message, Self::OutMessage>> {
        match message {
            TagEditorMsg::InputChanged(val) => {
                self.input = val;
            }
            TagEditorMsg::AddFromInput => {
                self.commit_pending(context);
            }
            TagEditorMsg::SelectSuggestion(tag) => {
                let trimmed = tag.trim();
                if !trimmed.is_empty() && !self.has_tag_ignore_case(trimmed) {
                    self.tags.insert(trimmed.to_owned());
                }
                self.input.clear();
            }
            TagEditorMsg::RemoveTag(tag) => {
                self.tags.remove(&tag);
            }
        }
        Signal::done()
    }
}

impl Component for TagEditor {
    fn render<'a>(&'a self, context: Self::Context<'a>) -> Element<'a, Self::Message> {
        let mut col = column![text("Tags (optional)").size(12).color(COLORS.subtext1)].spacing(6);

        if !self.tags.is_empty() {
            let mut pills = row![].spacing(6).align_y(Vertical::Center);
            for tag in &self.tags {
                let pill = container(
                    row![
                        text(md::MD_TAG_OUTLINE).size(11),
                        text(tag.as_str()).font(FONT_MEDIUM).size(11),
                        button(text(md::MD_CLOSE).size(11))
                            .padding([0, 2])
                            .style(style::icon_button)
                            .on_press(TagEditorMsg::RemoveTag(tag.clone())),
                    ]
                    .spacing(4)
                    .align_y(Vertical::Center),
                )
                .padding([2, 6])
                .style(style::pill_badge(COLORS.lavender));
                pills = pills.push(pill);
            }
            col = col.push(pills.wrap());
        }

        let trimmed = self.input.trim();
        let can_add = !trimmed.is_empty() && !self.has_tag_ignore_case(trimmed);

        let input_row = row![
            text_input("Add tag (type or pick existing)...", &self.input)
                .on_input(TagEditorMsg::InputChanged)
                .on_submit(TagEditorMsg::AddFromInput)
                .size(13)
                .padding([8, 12])
                .style(style::search_input)
                .width(Length::Fill),
            button(text("Add").size(13))
                .padding([8, 14])
                .style(style::secondary_button)
                .on_press_maybe(can_add.then_some(TagEditorMsg::AddFromInput)),
        ]
        .spacing(8)
        .align_y(Vertical::Center);
        col = col.push(input_row);

        let suggestions = self.suggestions(context);
        if !suggestions.is_empty() {
            if trimmed.is_empty() {
                let mut chips = row![].spacing(6).align_y(Vertical::Center);
                for tag in suggestions {
                    let chip = button(
                        row![
                            text(md::MD_TAG_OUTLINE).size(11).color(COLORS.lavender),
                            text(tag.clone()).size(11),
                        ]
                        .spacing(4)
                        .align_y(Vertical::Center),
                    )
                    .padding([3, 8])
                    .style(style::secondary_button)
                    .on_press(TagEditorMsg::SelectSuggestion(tag));
                    chips = chips.push(chip);
                }
                col = col.push(
                    column![
                        text("Existing tags:").size(11).color(COLORS.subtext0),
                        chips.wrap(),
                    ]
                    .spacing(4),
                );
            } else {
                let mut list = column![].spacing(2);
                for tag in suggestions {
                    let item = button(
                        row![
                            text(md::MD_TAG_OUTLINE).size(12).color(COLORS.lavender),
                            text(tag.clone()).size(12),
                        ]
                        .spacing(6)
                        .align_y(Vertical::Center),
                    )
                    .width(Length::Fill)
                    .padding([5, 10])
                    .style(style::nav_button(false))
                    .on_press(TagEditorMsg::SelectSuggestion(tag));
                    list = list.push(item);
                }
                col = col.push(container(list).padding(4).width(Length::Fill).style(style::card));
            }
        }

        col.into()
    }
}
