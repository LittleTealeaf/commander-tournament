use std::collections::{BTreeMap, BTreeSet};

use commander_tournament_core::{
    analytics::aggregate::AggregateStats,
    player::{
        PlayerId,
        color::{ColorIdentity, MtgColor},
    },
    tournament::Tournament,
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
};
use strum::VariantArray;

use crate::theme::{
    COLORS, card_block, color, color_accent, mana_pip_spans, progress_bar_spans, surface_style,
};

use super::OverviewState;

pub fn render_analytics(frame: &mut Frame, area: Rect, state: &OverviewState, tournament: &Tournament) {
    let include_archived = state.include_archived;
    let include_precons = state.include_precons;

    let pool = tournament
        .players()
        .iter()
        .filter_map(|(id, info)| {
            ((include_archived || !info.is_archived()) && (include_precons || !info.is_precon()))
                .then_some(*id)
        })
        .collect::<BTreeSet<PlayerId>>();

    let analytics = tournament.analytics().filter_pool(|id| pool.contains(&id));
    let color_stats = analytics.aggregated_color_stats();
    let identity_stats = analytics.aggregated_identity_stats();

    let top_height = if area.width >= 96 { 8 } else { 14 };
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(top_height), Constraint::Min(1)])
        .split(area);

    if let Some(&top_rect) = chunks.first() {
        if area.width >= 96 {
            let cols = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
                .split(top_rect);
            if let Some(&left) = cols.first() {
                render_color_stats(frame, left, &color_stats);
            }
            if let Some(&right) = cols.get(1) {
                render_seat_advantage(frame, right, tournament);
            }
        } else {
            let rows = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Length(7), Constraint::Length(7)])
                .split(top_rect);
            if let Some(&top) = rows.first() {
                render_color_stats(frame, top, &color_stats);
            }
            if let Some(&bot) = rows.get(1) {
                render_seat_advantage(frame, bot, tournament);
            }
        }
    }

    if let Some(&id_rect) = chunks.get(1) {
        render_identity_stats(frame, id_rect, &identity_stats, state.analytics_scroll);
    }
}

fn render_seat_advantage(frame: &mut Frame, area: Rect, tournament: &Tournament) {
    let mut seat_wins = [0_u32; 4];
    let total_games = tournament.games().len();

    for game in tournament.games() {
        if let Some(seat_idx) = game.ids().iter().position(|&id| id == game.winner())
            && let Some(slot) = seat_wins.get_mut(seat_idx)
        {
            *slot += 1;
        }
    }

    let block = card_block("Turn-Order Seat 1–4 Win Rate", false);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let bar_width = usize::from(inner.width.saturating_sub(24).clamp(6, 20));
    let mut lines = Vec::with_capacity(4);

    for seat_idx in 0..4 {
        let wins = seat_wins.get(seat_idx).copied().unwrap_or(0);
        let ratio = if total_games > 0 {
            #[allow(clippy::cast_precision_loss, reason = "Game count fits in f64")]
            {
                f64::from(wins) / total_games as f64
            }
        } else {
            0.0
        };
        let accent = if ratio >= 0.28 {
            COLORS.green
        } else if ratio >= 0.22 {
            COLORS.blue
        } else {
            COLORS.peach
        };
        let pct_label = if total_games > 0 {
            format!("{:>5.1}%", ratio * 100.0)
        } else {
            "    —".to_owned()
        };

        let mut spans = vec![Span::styled(
            format!("Seat {}  ", seat_idx + 1),
            Style::new().fg(color(COLORS.subtext1)),
        )];
        spans.extend(progress_bar_spans(ratio, bar_width, accent));
        spans.push(Span::styled(
            format!(" {pct_label}"),
            Style::new().fg(color(COLORS.text)).add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(
            format!("  {wins}W"),
            Style::new().fg(color(COLORS.subtext0)),
        ));
        lines.push(Line::from(spans));
    }

    frame.render_widget(Paragraph::new(lines).style(surface_style()), inner);
}

fn render_color_stats(frame: &mut Frame, area: Rect, stats_map: &BTreeMap<MtgColor, AggregateStats>) {
    let block = card_block("Win Rate & Avg Elo by Color", false);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let bar_width = usize::from(inner.width.saturating_sub(34).clamp(6, 18));
    let mut lines = Vec::with_capacity(5);

    for &mtg_color in MtgColor::VARIANTS {
        let agg = stats_map.get(&mtg_color).cloned().unwrap_or_default();
        let wr = agg.wr().unwrap_or(0.0);
        let wr_label = agg
            .wr()
            .map_or_else(|| "    —".to_owned(), |v| format!("{:>5.1}%", v * 100.0));
        let elo_label = agg
            .avg_elo()
            .map_or_else(|| "—".to_owned(), |e| format!("{e:.0}"));
        let accent = color_accent(mtg_color);

        let mut spans = vec![
            Span::styled(
                format!(" {} ", mtg_color.letter()),
                Style::new()
                    .fg(color(COLORS.crust))
                    .bg(color(accent))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" {:<6} ", mtg_color.to_string()),
                Style::new().fg(color(COLORS.subtext1)),
            ),
        ];
        spans.extend(progress_bar_spans(wr, bar_width, accent));
        spans.push(Span::styled(
            format!(" {wr_label}"),
            Style::new().fg(color(COLORS.text)).add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(
            format!("  {elo_label} Elo ({})", agg.count()),
            Style::new().fg(color(COLORS.subtext0)),
        ));
        lines.push(Line::from(spans));
    }

    frame.render_widget(Paragraph::new(lines).style(surface_style()), inner);
}

fn render_identity_stats(
    frame: &mut Frame,
    area: Rect,
    stats_map: &BTreeMap<ColorIdentity, AggregateStats>,
    scroll: u16,
) {
    let block = card_block("Performance by Color Identity (j/k scroll)", false);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut entries: Vec<(ColorIdentity, AggregateStats)> =
        stats_map.iter().map(|(id, agg)| (*id, agg.clone())).collect();

    entries.sort_by(|a, b| {
        b.1.avg_elo()
            .unwrap_or(0.0)
            .total_cmp(&a.1.avg_elo().unwrap_or(0.0))
            .then_with(|| a.0.cmp(&b.0))
    });

    if entries.is_empty() {
        frame.render_widget(
            Paragraph::new("No color identity stats available yet.")
                .style(Style::new().fg(color(COLORS.subtext0)).bg(color(COLORS.surface0))),
            inner,
        );
        return;
    }

    let bar_width = usize::from(inner.width.saturating_sub(54).clamp(6, 22));
    let mut lines = Vec::with_capacity(entries.len());

    for (identity, agg) in entries {
        let wr = agg.wr().unwrap_or(0.0);
        let wr_label = agg
            .wr()
            .map_or_else(|| "    —".to_owned(), |v| format!("{:>5.1}%", v * 100.0));
        let elo_label = agg
            .avg_elo()
            .map_or_else(|| "—".to_owned(), |e| format!("{e:.1}"));

        let mut spans = vec![Span::styled(
            format!("{:<11} ", identity.to_string()),
            Style::new().fg(color(COLORS.text)).add_modifier(Modifier::BOLD),
        )];
        spans.extend(mana_pip_spans(identity));
        let pip_pad = 15_usize.saturating_sub(identity.num_colors().max(1) as usize * 3);
        if pip_pad > 0 {
            spans.push(Span::raw(" ".repeat(pip_pad)));
        }
        spans.extend(progress_bar_spans(wr, bar_width, COLORS.blue));
        spans.push(Span::styled(
            format!(" {wr_label}"),
            Style::new().fg(color(COLORS.text)).add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(
            format!("  {elo_label:>6} Elo"),
            Style::new().fg(color(COLORS.subtext1)),
        ));
        spans.push(Span::styled(
            format!("  {} decks · {}G", agg.count(), agg.games()),
            Style::new().fg(color(COLORS.subtext0)),
        ));
        lines.push(Line::from(spans));
    }

    frame.render_widget(
        Paragraph::new(lines)
            .scroll((scroll, 0))
            .wrap(Wrap { trim: false })
            .style(surface_style()),
        inner,
    );
}
