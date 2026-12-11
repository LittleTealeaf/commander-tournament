use std::path::PathBuf;

use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap},
};

use crate::theme::{COLORS, button_span, color, danger_button_span, surface_style};

#[must_use]
pub fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100_u16.saturating_sub(percent_y)) / 2),
            Constraint::Percentage(percent_y.min(100)),
            Constraint::Percentage((100_u16.saturating_sub(percent_y)) / 2),
        ])
        .split(area);

    let mid_v = vertical.get(1).copied().unwrap_or(area);
    let horizontal = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100_u16.saturating_sub(percent_x)) / 2),
            Constraint::Percentage(percent_x.min(100)),
            Constraint::Percentage((100_u16.saturating_sub(percent_x)) / 2),
        ])
        .split(mid_v);

    horizontal.get(1).copied().unwrap_or(area)
}

#[must_use]
pub fn fixed_centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let w = width.min(area.width);
    let h = height.min(area.height);
    let x = area.x + (area.width.saturating_sub(w)) / 2;
    let y = area.y + (area.height.saturating_sub(h)) / 2;
    Rect::new(x, y, w, h)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingAction {
    NewFile,
    OpenFile,
    OpenPath(PathBuf),
    Quit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfirmResult {
    Confirmed(PendingAction),
    Cancelled,
}

#[derive(Debug, Clone)]
pub struct ConfirmModal {
    pub title: &'static str,
    pub description: &'static str,
    pub confirm_selected: bool,
    pub action: PendingAction,
}

impl ConfirmModal {
    #[must_use]
    pub const fn unsaved_changes(action: PendingAction) -> Self {
        let title = match action {
            PendingAction::Quit => "Quit?",
            PendingAction::NewFile | PendingAction::OpenFile | PendingAction::OpenPath(_) => "Confirm Action",
        };
        Self {
            title,
            description: "Are you sure you want to lose any unsaved changes?",
            confirm_selected: false,
            action,
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> Option<ConfirmResult> {
        match key.code {
            KeyCode::Esc | KeyCode::Char('n' | 'N') => Some(ConfirmResult::Cancelled),
            KeyCode::Char('y' | 'Y') => Some(ConfirmResult::Confirmed(self.action.clone())),
            KeyCode::Left | KeyCode::Right | KeyCode::Tab | KeyCode::BackTab => {
                self.confirm_selected = !self.confirm_selected;
                None
            }
            KeyCode::Enter => {
                if self.confirm_selected {
                    Some(ConfirmResult::Confirmed(self.action.clone()))
                } else {
                    Some(ConfirmResult::Cancelled)
                }
            }
            _ => None,
        }
    }

    pub fn render(&self, frame: &mut Frame, area: Rect) {
        let popup = fixed_centered_rect(58, 9, area);
        frame.render_widget(Clear, popup);

        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::new().fg(color(COLORS.yellow)))
            .style(surface_style())
            .title(Span::styled(
                format!(" {} ", self.title),
                Style::new().fg(color(COLORS.yellow)).add_modifier(Modifier::BOLD),
            ));

        let inner = block.inner(popup);
        frame.render_widget(block, popup);

        if inner.height < 3 || inner.width < 10 {
            return;
        }

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(1), Constraint::Length(1)])
            .split(inner);

        if let Some(&msg_rect) = chunks.first() {
            frame.render_widget(
                Paragraph::new(self.description)
                    .wrap(Wrap { trim: true })
                    .style(Style::new().fg(color(COLORS.subtext1)).bg(color(COLORS.surface0))),
                msg_rect,
            );
        }

        if let Some(&btn_rect) = chunks.get(1) {
            let line = Line::from(vec![
                button_span("No (n/Esc)", false, true, !self.confirm_selected),
                Span::raw("  "),
                danger_button_span("Yes (y)", self.confirm_selected),
            ]);
            frame.render_widget(
                Paragraph::new(line)
                    .alignment(Alignment::Right)
                    .style(surface_style()),
                btn_rect,
            );
        }
    }
}

pub fn render_error_modal(frame: &mut Frame, area: Rect, error_msg: &str) {
    let popup = fixed_centered_rect(64, 11, area);
    frame.render_widget(Clear, popup);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(color(COLORS.red)))
        .style(surface_style())
        .title(Span::styled(
            " Error Raised ",
            Style::new().fg(color(COLORS.red)).add_modifier(Modifier::BOLD),
        ));

    let inner = block.inner(popup);
    frame.render_widget(block, popup);

    if inner.height < 3 || inner.width < 10 {
        return;
    }

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(1)])
        .split(inner);

    if let Some(&msg_rect) = chunks.first() {
        frame.render_widget(
            Paragraph::new(error_msg.to_owned())
                .wrap(Wrap { trim: true })
                .style(Style::new().fg(color(COLORS.subtext1)).bg(color(COLORS.surface0))),
            msg_rect,
        );
    }

    if let Some(&btn_rect) = chunks.get(1) {
        frame.render_widget(
            Paragraph::new(Line::from(button_span("OK (Enter / Esc)", true, true, true)))
                .alignment(Alignment::Right)
                .style(surface_style()),
            btn_rect,
        );
    }
}

pub fn render_help_modal(frame: &mut Frame, area: Rect, scroll: u16) {
    let popup = centered_rect(76, 80, area);
    frame.render_widget(Clear, popup);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(color(COLORS.blue)))
        .style(surface_style())
        .title(Span::styled(
            " Keyboard & Mouse Reference (Esc / ? to close) ",
            Style::new().fg(color(COLORS.blue)).add_modifier(Modifier::BOLD),
        ));

    let inner = block.inner(popup);
    frame.render_widget(block, popup);

    if inner.height == 0 || inner.width == 0 {
        return;
    }

    let section = |title: &'static str| {
        Line::from(Span::styled(
            title,
            Style::new().fg(color(COLORS.blue)).add_modifier(Modifier::BOLD),
        ))
    };
    let item = |key: &'static str, desc: &'static str| {
        Line::from(vec![
            Span::styled(
                format!("  {key:<18}"),
                Style::new().fg(color(COLORS.yellow)).add_modifier(Modifier::BOLD),
            ),
            Span::styled(desc, Style::new().fg(color(COLORS.text))),
        ])
    };

    let lines = vec![
        section("Global Shortcuts"),
        item(
            "1 - 5 / Alt+1-5",
            "Switch screens (Overview, Play, Decks, History, Settings)",
        ),
        item("B", "Toggle sidebar collapsed/expanded"),
        item("Ctrl+N", "New tournament file"),
        item("Ctrl+O", "Open tournament file"),
        item("Ctrl+S", "Save tournament file"),
        item("Ctrl+Shift+S / F2", "Save tournament file as..."),
        item("Ctrl+I", "Open Import & Splice Games"),
        item("?", "Toggle this help modal"),
        item("q / Ctrl+Q / Ctrl+C", "Quit (confirms if unsaved changes)"),
        Line::raw(""),
        section("Overview"),
        item("Tab / BackTab", "Switch Leaderboard / Analytics tab"),
        item("/ / Esc", "Search leaderboard (name, description, tags)"),
        item("f / c", "Cycle bracket filter / Clear filters"),
        item("p / a", "Toggle Include Precons / Include Archived"),
        item("j/k / ↑/↓ / Enter", "Select deck row & inspect deck detail"),
        item("[ / ] / { / }", "Paginate leaderboard"),
        Line::raw(""),
        section("Play"),
        item("Tab / BackTab", "Switch Auto-Next / Target Deck / Manual mode"),
        item(
            "m",
            "Cycle Auto-Next rule (Default / Least Games / Longest Break)",
        ),
        item("o / X", "Open Next Deck Pool picker / Clear selected pool"),
        item(
            "p",
            "Pick target deck (Target mode) or focused seat (Manual mode)",
        ),
        item("g", "Generate pod"),
        item(
            "h/l / ←/→ / 1-4",
            "Focus seat 1–4 in active pod (or manual seats)",
        ),
        item("Space / w", "Select / clear focused seat as 1st-place winner"),
        item("c / n / x", "Confirm Result / Confirm & Next Pod / Clear Pod"),
        item(
            "i / M / O",
            "Inspect deck / Open seat Goldfish / Open all Goldfish",
        ),
        Line::raw(""),
        section("Decks & Deck Detail"),
        item(
            "n / e / Enter",
            "Add deck / Edit selected deck / Inspect deck detail",
        ),
        item(
            "/ / f / t / c",
            "Search / Bracket filter / Tag filter / Clear filters",
        ),
        item("s / S", "Cycle sort field / Toggle sort direction"),
        item(
            "w/u/b/r/g / 0 / = ",
            "Toggle WUBRG colors / Colorless-only / Includes vs Exact",
        ),
        item("p / a", "Toggle Precons only / Show archived"),
        item("m", "Open Moxfield link in browser"),
        item(
            "Detail: Tab",
            "Switch Overview / vs. Decks / vs. Identities / Matches",
        ),
        item(
            "Detail: p / e / Esc",
            "Practice deck / Edit deck / Back to Decks list",
        ),
        Line::raw(""),
        section("Match History"),
        item("d / D", "Pick deck filter / Clear deck filter"),
        item(
            "/ / s / c",
            "Search participants / Toggle Newest-Oldest / Clear filters",
        ),
        item("x / Delete", "Delete selected match (two-step confirm)"),
        item("i", "Open Import & Splice Games"),
        Line::raw(""),
        section("Settings"),
        item("↑/↓ / j/k / Tab", "Navigate configuration fields & buttons"),
        item(
            "Enter / Space",
            "Edit text field / toggle checkbox / activate button",
        ),
        item("S / Enter on Save", "Save active section config"),
    ];

    frame.render_widget(
        Paragraph::new(lines)
            .scroll((scroll, 0))
            .wrap(Wrap { trim: false })
            .style(surface_style()),
        inner,
    );
}
