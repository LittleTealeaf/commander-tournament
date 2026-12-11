use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::theme::{COLORS, color, segment_span, surface_style};

pub const DEFAULT_PAGE_SIZE: usize = 25;
pub const PAGE_SIZES: [usize; 3] = [25, 50, 100];

#[derive(Debug, Clone, Copy)]
pub struct Paginator {
    page: usize,
    page_size: usize,
    show_size_picker: bool,
}

impl Default for Paginator {
    fn default() -> Self {
        Self::new(DEFAULT_PAGE_SIZE, true)
    }
}

impl Paginator {
    #[must_use]
    pub const fn new(page_size: usize, show_size_picker: bool) -> Self {
        Self {
            page: 0,
            page_size,
            show_size_picker,
        }
    }

    #[must_use]
    pub const fn compact() -> Self {
        Self::new(DEFAULT_PAGE_SIZE, false)
    }

    pub const fn reset(&mut self) {
        self.page = 0;
    }

    #[must_use]
    pub const fn page_size(&self) -> usize {
        if self.page_size == 0 { 1 } else { self.page_size }
    }

    #[must_use]
    pub fn total_pages(&self, total_items: usize) -> usize {
        total_items.div_ceil(self.page_size()).max(1)
    }

    #[must_use]
    pub fn current_page(&self, total_items: usize) -> usize {
        self.page.min(self.total_pages(total_items) - 1)
    }

    #[must_use]
    pub fn slice_bounds(&self, total_items: usize) -> (usize, usize) {
        let size = self.page_size();
        (self.current_page(total_items) * size, size)
    }

    pub const fn set_page(&mut self, page: usize) {
        self.page = page;
    }

    pub fn next_page(&mut self, total_items: usize) {
        let total_pages = self.total_pages(total_items);
        let current = self.current_page(total_items);
        if current + 1 < total_pages {
            self.page = current + 1;
        }
    }

    pub const fn prev_page(&mut self) {
        if self.page > 0 {
            self.page -= 1;
        }
    }

    pub const fn first_page(&mut self) {
        self.page = 0;
    }

    pub fn last_page(&mut self, total_items: usize) {
        let total_pages = self.total_pages(total_items);
        self.page = total_pages.saturating_sub(1);
    }

    pub fn set_page_size(&mut self, size: usize) {
        self.page_size = size.max(1);
        self.page = 0;
    }

    pub fn cycle_page_size(&mut self) {
        let next = PAGE_SIZES
            .iter()
            .position(|&s| s == self.page_size)
            .and_then(|idx| PAGE_SIZES.get((idx + 1) % PAGE_SIZES.len()).copied())
            .unwrap_or(DEFAULT_PAGE_SIZE);
        self.set_page_size(next);
    }

    pub fn handle_key(&mut self, key: KeyEvent, total_items: usize) -> bool {
        match key.code {
            KeyCode::Char('[') => {
                self.prev_page();
                true
            }
            KeyCode::Char(']') => {
                self.next_page(total_items);
                true
            }
            KeyCode::Char('{') => {
                self.first_page();
                true
            }
            KeyCode::Char('}') => {
                self.last_page(total_items);
                true
            }
            KeyCode::Char('P') if self.show_size_picker => {
                self.cycle_page_size();
                true
            }
            _ => false,
        }
    }

    pub fn render(&self, frame: &mut Frame, area: Rect, total_items: usize) {
        if area.height == 0 || area.width == 0 {
            return;
        }

        let page_size = self.page_size();
        let total_pages = self.total_pages(total_items);
        let current_page = self.current_page(total_items);
        let start = if total_items == 0 {
            0
        } else {
            current_page * page_size + 1
        };
        let end = (current_page * page_size + page_size).min(total_items);

        let mut spans = vec![Span::styled(
            format!("Showing {start}–{end} of {total_items}"),
            Style::new().fg(color(COLORS.subtext0)),
        )];

        if self.show_size_picker {
            spans.push(Span::raw("   "));
            spans.push(Span::styled(
                "Per page (P): ",
                Style::new().fg(color(COLORS.subtext0)),
            ));
            for size in PAGE_SIZES {
                spans.push(segment_span(&size.to_string(), size == page_size));
                spans.push(Span::raw(" "));
            }
        }

        spans.push(Span::raw("   "));
        spans.push(Span::styled(
            format!("Page {} of {total_pages}", current_page + 1),
            Style::new()
                .fg(color(COLORS.subtext1))
                .add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(
            "  ([ / ] page, { / } ends)",
            Style::new().fg(color(COLORS.overlay1)),
        ));

        frame.render_widget(Paragraph::new(Line::from(spans)).style(surface_style()), area);
    }
}
