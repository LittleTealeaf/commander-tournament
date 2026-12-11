use commander_tournament_core::{player::RegisteredPlayer, tournament::Tournament};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Cell, Paragraph, Row, Table, TableState},
};

use crate::theme::{
    COLORS, bracket_accent, card_block, color, mana_pip_spans, pill_span, selected_row_style, surface_style,
};

use super::{OverviewBracketFilter, OverviewState, render_empty_box};

#[must_use]
pub fn filtered_leaderboard<'a>(
    state: &OverviewState,
    tournament: &'a Tournament,
) -> Vec<RegisteredPlayer<'a>> {
    let search_lower = state.search.value().trim().to_lowercase();

    let mut ranked: Vec<RegisteredPlayer<'_>> = tournament
        .registered_players()
        .filter(|p| {
            let info = p.info();
            if !state.include_archived && info.is_archived() {
                return false;
            }
            if !state.include_precons && info.is_precon() {
                return false;
            }
            if let OverviewBracketFilter::Bracket(b) = state.bracket_filter
                && info.bracket() != Some(b)
            {
                return false;
            }
            if !search_lower.is_empty() {
                let name_ok = info.display_name().to_lowercase().contains(&search_lower);
                let desc_ok = info.description().to_lowercase().contains(&search_lower);
                let tag_ok = info
                    .tags()
                    .iter()
                    .any(|t| t.to_lowercase().contains(&search_lower));
                if !name_ok && !desc_ok && !tag_ok {
                    return false;
                }
            }
            true
        })
        .collect();

    ranked.sort_by(|a, b| {
        b.stats()
            .elo()
            .total_cmp(&a.stats().elo())
            .then_with(|| a.info().name().cmp(b.info().name()))
    });

    ranked
}

pub fn render_leaderboard(frame: &mut Frame, area: Rect, state: &OverviewState, tournament: &Tournament) {
    if tournament.games().is_empty() && tournament.players().is_empty() {
        render_empty_box(
            frame,
            area,
            "No goldfish matches recorded yet",
            "Add decks and record pods to populate the Plackett-Luce leaderboard.",
            Some("Go to Play (g)"),
        );
        return;
    }

    let ranked = filtered_leaderboard(state, tournament);
    let total = ranked.len();
    let pager_height = u16::from(state.paginator.total_pages(total) > 1);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(1),
            Constraint::Length(pager_height),
        ])
        .split(area);

    if let Some(&filter_rect) = chunks.first() {
        let block = card_block(
            "Filter Leaderboard (/ search, f bracket, c clear)",
            state.search_focused,
        );
        let inner = block.inner(filter_rect);
        frame.render_widget(block, filter_rect);

        let mut search_line = state
            .search
            .render_line("Search leaderboard...", state.search_focused);
        search_line.spans.insert(
            0,
            Span::styled("Search: ", Style::new().fg(color(COLORS.subtext0))),
        );
        search_line.spans.push(Span::raw("   "));
        search_line
            .spans
            .push(pill_span(state.bracket_filter.to_string(), COLORS.blue));
        search_line.spans.push(Span::raw("   "));
        search_line
            .spans
            .push(pill_span(format!("{total} ranked decks"), COLORS.sapphire));

        frame.render_widget(Paragraph::new(search_line).style(surface_style()), inner);
    }

    let Some(&table_rect) = chunks.get(1) else {
        return;
    };

    if ranked.is_empty() {
        render_empty_box(
            frame,
            table_rect,
            "No decks match",
            "No decks match the current leaderboard filters.",
            Some("Clear Filters (c)"),
        );
        return;
    }

    let (skip, take) = state.paginator.slice_bounds(total);
    let page_rows: Vec<(usize, RegisteredPlayer<'_>)> =
        ranked.into_iter().enumerate().skip(skip).take(take).collect();

    let header = Row::new(["Rank", "Deck", "Colors", "Elo", "Peak", "Win Rate", "Games"])
        .style(
            Style::new()
                .fg(color(COLORS.subtext0))
                .add_modifier(Modifier::BOLD),
        )
        .height(1);

    let rows: Vec<Row<'static>> = page_rows
        .iter()
        .map(|&(idx, player)| {
            let rank = idx + 1;
            let info = player.info();
            let player_stats = player.stats();

            let rank_color = match rank {
                1 => COLORS.yellow,
                2 => COLORS.subtext1,
                3 => COLORS.peach,
                _ => COLORS.subtext0,
            };

            let mut deck_spans = vec![Span::styled(
                info.name().clone(),
                Style::new().fg(color(COLORS.text)).add_modifier(Modifier::BOLD),
            )];
            if let Some(bracket) = info.bracket() {
                deck_spans.push(Span::raw(" "));
                deck_spans.push(pill_span(bracket.short_label(), bracket_accent(bracket)));
            }
            if info.is_precon() {
                deck_spans.push(Span::raw(" "));
                deck_spans.push(pill_span("Precon", COLORS.teal));
            }

            let wr_text = player_stats
                .wr()
                .map_or_else(|| "—".to_owned(), |wr| format!("{:.1}%", wr * 100.0));

            Row::new([
                Cell::from(Span::styled(
                    format!("#{rank}"),
                    Style::new().fg(color(rank_color)).add_modifier(Modifier::BOLD),
                )),
                Cell::from(Line::from(deck_spans)),
                Cell::from(Line::from(mana_pip_spans(info.color_identity()))),
                Cell::from(Span::styled(
                    format!("{:.1}", player_stats.elo()),
                    Style::new().fg(color(COLORS.text)).add_modifier(Modifier::BOLD),
                )),
                Cell::from(Span::styled(
                    format!("{:.0}", player_stats.elo_peak()),
                    Style::new().fg(color(COLORS.subtext0)),
                )),
                Cell::from(Span::styled(wr_text, Style::new().fg(color(COLORS.subtext1)))),
                Cell::from(Span::styled(
                    player_stats.games().to_string(),
                    Style::new().fg(color(COLORS.subtext0)),
                )),
            ])
        })
        .collect();

    let clamped_row = state.selected_row.min(page_rows.len().saturating_sub(1));
    let mut table_state = TableState::default().with_selected(Some(clamped_row));
    let block = card_block("Leaderboard (Enter to inspect)", true);
    let table = Table::new(
        rows,
        [
            Constraint::Length(6),
            Constraint::Min(24),
            Constraint::Length(16),
            Constraint::Length(8),
            Constraint::Length(7),
            Constraint::Length(9),
            Constraint::Length(6),
        ],
    )
    .header(header)
    .block(block)
    .style(surface_style())
    .row_highlight_style(selected_row_style());

    frame.render_stateful_widget(table, table_rect, &mut table_state);

    if pager_height > 0
        && let Some(&pager_rect) = chunks.get(2)
    {
        state.paginator.render(frame, pager_rect, total);
    }
}
