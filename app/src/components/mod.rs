pub mod cards;
pub mod deck_picker;
pub mod pagination;
pub mod progress;
pub mod tag_editor;

use commander_tournament_core::player::color::ColorIdentity;
use iced::{
    Element,
    alignment::Vertical,
    widget::{container, row, text},
};
use nerd_font_symbols::md;

use crate::{
    fonts::FONT_MEDIUM,
    icons::ToColorIcons,
    style::{self, COLORS},
};

pub use cards::{empty_card, kpi_card};
pub use deck_picker::{DeckPicker, DeckPickerMsg};
pub use pagination::{DEFAULT_PAGE_SIZE, PAGE_SIZES, Paginator, PaginatorMsg};
pub use progress::progress_bar;
pub use tag_editor::{TagEditor, TagEditorMsg};

#[must_use]
pub fn pill<'a, M, T>(label: T, accent: catppuccin::Color) -> Element<'a, M>
where
    M: 'a,
    T: text::IntoFragment<'a>,
{
    container(text(label).font(FONT_MEDIUM).size(11))
        .padding([2, 8])
        .style(style::pill_badge(accent))
        .into()
}

#[must_use]
pub fn tag_pill<'a, M, T>(label: T) -> Element<'a, M>
where
    M: 'a,
    T: text::IntoFragment<'a>,
{
    container(
        row![
            text(md::MD_TAG_OUTLINE).size(11),
            text(label).font(FONT_MEDIUM).size(11),
        ]
        .spacing(4)
        .align_y(Vertical::Center),
    )
    .padding([2, 8])
    .style(style::pill_badge(COLORS.lavender))
    .into()
}

#[must_use]
pub fn mana_pips<'a, M: 'a>(identity: ColorIdentity) -> Element<'a, M> {
    identity
        .to_icons()
        .fold(row![].spacing(4).align_y(Vertical::Center), row::Row::push)
        .into()
}
