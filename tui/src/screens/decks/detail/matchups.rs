use commander_tournament_core::{
    analytics::winloss::MatchPerformance,
    player::{PlayerId, RegisteredPlayer, color::ColorIdentity},
    tournament::Tournament,
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Cell, Paragraph, Row, Table, TableState, Wrap},
};

use crate::{
    theme::{
        COLORS, card_block, color, mana_pip_spans, progress_bar_spans, selected_row_style, surface_style,
    },
    widgets::Paginator,
};

#[must_use]
pub fn sorted_vs_decks<'a>(
    tournament: &'a Tournament,
    id: PlayerId,
) -> Vec<(RegisteredPlayer<'a>, MatchPerformance)> {
    let mut matchups: Vec<(RegisteredPlayer<'a>, MatchPerformance)> = tournament
        .analytics()
        .player_vs_player_performance(id)
        .map_or_default(Iterator::collect);

    matchups.sort_by(|(pa, perfa), (pb, perfb)| {
        perfb
            .cmp(perfa)
            .then_with(|| pb.stats().elo().total_cmp(&pa.stats().elo()))
    });
    matchups
}

pub fn render_vs_decks_tab(
    frame: &mut Frame,
    area: Rect,
    tournament: &Tournament,
    id: PlayerId,
    paginator: &Paginator,
    cursor: usize,
) {
    let matchups = sorted_vs_decks(tournament, id);
    if matchups.is_empty() {
        let block = card_block("vs. Decks", false);
        let inner = block.inner(area);
        frame.render_widget(block, area);
        frame.render_widget(
            Paragraph::new("No head-to-head deck matchups recorded yet.")
                .style(Style::new().fg(color(COLORS.subtext0)).bg(color(COLORS.surface0))),
            inner,
        );
        return;
    }

    let total = matchups.len();
    let (skip, take) = paginator.slice_bounds(total);
    let pager_height = u16::from(paginator.total_pages(total) > 1);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(pager_height)])
        .split(area);

    if let Some(&table_rect) = chunks.first() {
        let page_rows: Vec<(RegisteredPlayer<'_>, MatchPerformance)> =
            matchups.into_iter().skip(skip).take(take).collect();

        let header = Row::new(["Opponent Deck", "Identity", "Elo", "W", "D", "L"])
            .style(
                Style::new()
                    .fg(color(COLORS.subtext0))
                    .add_modifier(Modifier::BOLD),
            )
            .height(1);

        let rows: Vec<Row<'static>> = page_rows
            .iter()
            .map(|(opp, perf)| {
                Row::new([
                    Cell::from(Span::styled(
                        opp.info().display_name(),
                        Style::new().fg(color(COLORS.text)),
                    )),
                    Cell::from(Line::from(mana_pip_spans(opp.info().color_identity()))),
                    Cell::from(Span::styled(
                        format!("{:.0}", opp.stats().elo()),
                        Style::new().fg(color(COLORS.subtext1)),
                    )),
                    Cell::from(Span::styled(
                        perf.wins().to_string(),
                        Style::new().fg(color(COLORS.green)).add_modifier(Modifier::BOLD),
                    )),
                    Cell::from(Span::styled(
                        perf.draws().to_string(),
                        Style::new().fg(color(COLORS.subtext0)),
                    )),
                    Cell::from(Span::styled(
                        perf.losses().to_string(),
                        Style::new().fg(color(COLORS.red)).add_modifier(Modifier::BOLD),
                    )),
                ])
            })
            .collect();

        let clamped = cursor.min(page_rows.len().saturating_sub(1));
        let mut table_state = TableState::default().with_selected(Some(clamped));
        let table = Table::new(
            rows,
            [
                Constraint::Min(24),
                Constraint::Length(16),
                Constraint::Length(7),
                Constraint::Length(5),
                Constraint::Length(5),
                Constraint::Length(5),
            ],
        )
        .header(header)
        .block(card_block("vs. Decks (Enter inspect, [ / ] page)", true))
        .style(surface_style())
        .row_highlight_style(selected_row_style());

        frame.render_stateful_widget(table, table_rect, &mut table_state);
    }

    if pager_height > 0
        && let Some(&pager_rect) = chunks.get(1)
    {
        paginator.render(frame, pager_rect, total);
    }
}

pub fn render_vs_identities_tab(
    frame: &mut Frame,
    area: Rect,
    tournament: &Tournament,
    id: PlayerId,
    scroll: u16,
) {
    let mut matchups: Vec<(ColorIdentity, MatchPerformance)> = tournament
        .analytics()
        .player_vs_identity_performance(id)
        .unwrap_or_default()
        .into_iter()
        .collect();

    matchups.sort_by(|(id_a, perf_a), (id_b, perf_b)| perf_b.cmp(perf_a).then_with(|| id_a.cmp(id_b)));

    let block = card_block("Performance vs. Opposing Color Identities (W-L-D)", false);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if matchups.is_empty() {
        frame.render_widget(
            Paragraph::new("No color identity matchup data recorded yet.")
                .style(Style::new().fg(color(COLORS.subtext0)).bg(color(COLORS.surface0))),
            inner,
        );
        return;
    }

    let bar_width = usize::from(inner.width.saturating_sub(48).clamp(6, 22));
    let mut lines = Vec::with_capacity(matchups.len());

    for (identity, perf) in matchups {
        let wr = perf.winrate();
        let ratio = wr.unwrap_or(0.0);
        let pct_label = wr.map_or_else(|| "    —".to_owned(), |v| format!("{:>5.1}%", v * 100.0));

        let mut spans = vec![Span::styled(
            format!("{:<11} ", identity.to_string()),
            Style::new().fg(color(COLORS.text)).add_modifier(Modifier::BOLD),
        )];
        spans.extend(mana_pip_spans(identity));
        let pip_pad = 15_usize.saturating_sub(identity.num_colors().max(1) as usize * 3);
        if pip_pad > 0 {
            spans.push(Span::raw(" ".repeat(pip_pad)));
        }
        spans.extend(progress_bar_spans(ratio, bar_width, COLORS.blue));
        spans.push(Span::styled(
            format!(" {pct_label}"),
            Style::new().fg(color(COLORS.text)).add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(
            format!("  {}-{}-{}", perf.wins(), perf.losses(), perf.draws()),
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
