use commander_tournament_core::player::{
    bracket::Bracket,
    color::{ColorIdentity, MtgColor},
};
use ratatui::{
    style::{Color, Modifier, Style},
    text::Span,
    widgets::{Block, BorderType, Borders},
};

pub const COLORS: catppuccin::FlavorColors = catppuccin::PALETTE.mocha.colors;

#[must_use]
pub const fn color(c: catppuccin::Color) -> Color {
    Color::Rgb(c.rgb.r, c.rgb.g, c.rgb.b)
}

#[must_use]
pub const fn bracket_accent(bracket: Bracket) -> catppuccin::Color {
    match bracket {
        Bracket::Exhibition => COLORS.green,
        Bracket::Core => COLORS.sapphire,
        Bracket::Upgraded => COLORS.mauve,
        Bracket::Optimized => COLORS.peach,
        Bracket::Cedh => COLORS.pink,
    }
}

#[must_use]
pub const fn color_accent(mtg_color: MtgColor) -> catppuccin::Color {
    match mtg_color {
        MtgColor::White => COLORS.yellow,
        MtgColor::Blue => COLORS.blue,
        MtgColor::Black => COLORS.mauve,
        MtgColor::Red => COLORS.red,
        MtgColor::Green => COLORS.green,
    }
}

#[must_use]
pub const fn base_style() -> Style {
    Style::new().bg(color(COLORS.crust)).fg(color(COLORS.text))
}

#[must_use]
pub const fn mantle_style() -> Style {
    Style::new().bg(color(COLORS.mantle)).fg(color(COLORS.text))
}

#[must_use]
pub const fn surface_style() -> Style {
    Style::new().bg(color(COLORS.surface0)).fg(color(COLORS.text))
}

#[must_use]
pub const fn selected_row_style() -> Style {
    Style::new()
        .bg(color(COLORS.surface1))
        .fg(color(COLORS.text))
        .add_modifier(Modifier::BOLD)
}

#[must_use]
pub fn card_block(title: &str, focused: bool) -> Block<'_> {
    let border_color = if focused {
        color(COLORS.blue)
    } else {
        color(COLORS.surface1)
    };
    let title_style = if focused {
        Style::new().fg(color(COLORS.blue)).add_modifier(Modifier::BOLD)
    } else {
        Style::new().fg(color(COLORS.text)).add_modifier(Modifier::BOLD)
    };
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(border_color))
        .style(surface_style())
        .title(Span::styled(format!(" {title} "), title_style))
}

#[must_use]
pub fn pill_span<S: Into<String>>(label: S, accent: catppuccin::Color) -> Span<'static> {
    let text = format!(" {} ", label.into());
    Span::styled(
        text,
        Style::new()
            .fg(color(accent))
            .bg(color(COLORS.surface1))
            .add_modifier(Modifier::BOLD),
    )
}

#[must_use]
pub fn tag_span(tag: &str) -> Span<'static> {
    Span::styled(
        format!(" #{tag} "),
        Style::new().fg(color(COLORS.lavender)).bg(color(COLORS.surface1)),
    )
}

#[must_use]
pub fn mana_pip_spans(identity: ColorIdentity) -> Vec<Span<'static>> {
    if identity.is_colorless() {
        return vec![Span::styled(
            " C ",
            Style::new()
                .fg(color(COLORS.crust))
                .bg(color(COLORS.overlay1))
                .add_modifier(Modifier::BOLD),
        )];
    }

    identity
        .colors()
        .map(|mtg_color| {
            let bg = color(color_accent(mtg_color));
            Span::styled(
                format!(" {} ", mtg_color.letter()),
                Style::new()
                    .fg(color(COLORS.crust))
                    .bg(bg)
                    .add_modifier(Modifier::BOLD),
            )
        })
        .collect()
}

#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "Bounded 0..=width bar cell calculation"
)]
pub fn progress_bar_spans(ratio: f64, width: usize, accent: catppuccin::Color) -> Vec<Span<'static>> {
    let clamped = ratio.clamp(0.0, 1.0);
    let filled = (clamped * width as f64).round() as usize;
    let empty = width.saturating_sub(filled);

    vec![
        Span::styled("█".repeat(filled), Style::new().fg(color(accent))),
        Span::styled("░".repeat(empty), Style::new().fg(color(COLORS.surface2))),
    ]
}

#[must_use]
pub fn segment_span(label: &str, selected: bool) -> Span<'static> {
    if selected {
        Span::styled(
            format!(" {label} "),
            Style::new()
                .fg(color(COLORS.crust))
                .bg(color(COLORS.blue))
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            format!(" {label} "),
            Style::new().fg(color(COLORS.subtext1)).bg(color(COLORS.surface0)),
        )
    }
}

#[must_use]
pub fn button_span(label: &str, primary: bool, enabled: bool, focused: bool) -> Span<'static> {
    if !enabled {
        return Span::styled(
            format!(" [{label}] "),
            Style::new().fg(color(COLORS.overlay0)).bg(color(COLORS.surface0)),
        );
    }
    let style = if primary {
        Style::new()
            .fg(color(COLORS.crust))
            .bg(if focused {
                color(COLORS.lavender)
            } else {
                color(COLORS.blue)
            })
            .add_modifier(Modifier::BOLD)
    } else if focused {
        Style::new()
            .fg(color(COLORS.text))
            .bg(color(COLORS.surface2))
            .add_modifier(Modifier::BOLD)
    } else {
        Style::new().fg(color(COLORS.text)).bg(color(COLORS.surface1))
    };
    Span::styled(format!(" [{label}] "), style)
}

#[must_use]
pub fn danger_button_span(label: &str, focused: bool) -> Span<'static> {
    let style = if focused {
        Style::new()
            .fg(color(COLORS.crust))
            .bg(color(COLORS.red))
            .add_modifier(Modifier::BOLD)
    } else {
        Style::new().fg(color(COLORS.red)).bg(color(COLORS.surface1))
    };
    Span::styled(format!(" [{label}] "), style)
}
