use commander_tournament_core::{
    player::{RegisteredPlayer, color::MtgColor},
    tournament::Tournament,
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Cell, Paragraph, Row, Table, TableState},
};
use strum::VariantArray;

use crate::theme::{
    COLORS, bracket_accent, button_span, card_block, color, color_accent, mana_pip_spans, pill_span,
    segment_span, selected_row_style, surface_style, tag_span,
};

use super::super::overview::render_empty_box;
use super::{BracketFilter, ColorFilterMode, DeckSortField, DecksState};

#[must_use]
pub fn matches_filters(state: &DecksState, player: &RegisteredPlayer<'_>, search_lower: &str) -> bool {
    let info = player.info();

    if !state.show_archived && info.is_archived() {
        return false;
    }

    if state.precons_only && !info.is_precon() {
        return false;
    }

    match state.bracket_filter {
        BracketFilter::All => {}
        BracketFilter::Unassigned => {
            if info.bracket().is_some() {
                return false;
            }
        }
        BracketFilter::Bracket(target) => {
            if info.bracket() != Some(target) {
                return false;
            }
        }
    }

    if let super::TagFilter::Tag(tag) = &state.tag_filter
        && !info.has_tag(tag)
    {
        return false;
    }

    match state.color_mode {
        ColorFilterMode::ColorlessOnly => {
            if !info.color_identity().is_colorless() {
                return false;
            }
        }
        ColorFilterMode::Exact => {
            if !state.color_filter.is_colorless() && info.color_identity() != state.color_filter {
                return false;
            }
        }
        ColorFilterMode::Includes => {
            if !state.color_filter.is_colorless()
                && (info.color_identity() & state.color_filter) != state.color_filter
            {
                return false;
            }
        }
    }

    if !search_lower.is_empty() {
        let name_match = info.display_name().to_lowercase().contains(search_lower);
        let desc_match = info.description().to_lowercase().contains(search_lower);
        let tag_match = info
            .tags()
            .iter()
            .any(|t| t.to_lowercase().contains(search_lower));
        if !name_match && !desc_match && !tag_match {
            return false;
        }
    }

    true
}

pub fn sort_players(players: &mut [RegisteredPlayer<'_>], field: DeckSortField, asc: bool) {
    players.sort_by(|a, b| {
        let ord = match field {
            DeckSortField::Name => a
                .info()
                .display_name()
                .to_lowercase()
                .cmp(&b.info().display_name().to_lowercase()),
            DeckSortField::Elo => a.stats().elo().total_cmp(&b.stats().elo()),
            DeckSortField::WinRate => a.stats().wr_unwrap().total_cmp(&b.stats().wr_unwrap()),
            DeckSortField::Games => a.stats().games().cmp(&b.stats().games()),
            DeckSortField::Bracket => a.info().bracket().cmp(&b.info().bracket()),
        };
        let ord = if asc { ord } else { ord.reverse() };
        ord.then_with(|| a.info().name().cmp(b.info().name()))
    });
}

#[must_use]
pub fn filtered_decks<'a>(state: &DecksState, tournament: &'a Tournament) -> Vec<RegisteredPlayer<'a>> {
    let search_lower = state.search.value().trim().to_lowercase();
    let mut players: Vec<RegisteredPlayer<'_>> = tournament
        .registered_players()
        .filter(|player| matches_filters(state, player, &search_lower))
        .collect();
    sort_players(&mut players, state.sort_by, state.sort_asc);
    players
}

pub fn render_decks_list(frame: &mut Frame, area: Rect, state: &DecksState, tournament: &Tournament) {
    let total_decks = tournament.players().len();
    let players = filtered_decks(state, tournament);
    let shown_count = players.len();
    let pager_height = u16::from(shown_count > 0);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),
            Constraint::Min(1),
            Constraint::Length(pager_height),
        ])
        .split(area);

    if let Some(&toolbar_rect) = chunks.first() {
        render_toolbar(frame, toolbar_rect, state, shown_count, total_decks);
    }

    let Some(&body_rect) = chunks.get(1) else {
        return;
    };

    if total_decks == 0 {
        render_empty_box(
            frame,
            body_rect,
            "No decks registered yet",
            "Add your first Commander deck to start tracking ratings and generating pods.",
            Some("Add Deck (n)"),
        );
        return;
    }

    if players.is_empty() {
        render_empty_box(
            frame,
            body_rect,
            "No matching decks found",
            "Try clearing or adjusting your search, color, bracket, tag, or archive filters.",
            Some("Clear Filters (c)"),
        );
        return;
    }

    let (skip, take) = state.paginator.slice_bounds(shown_count);
    let page_players: Vec<RegisteredPlayer<'_>> = players.into_iter().skip(skip).take(take).collect();

    let header = Row::new(["Deck", "Colors", "Elo", "Peak", "Win Rate", "W / G"])
        .style(
            Style::new()
                .fg(color(COLORS.subtext0))
                .add_modifier(Modifier::BOLD),
        )
        .height(1);

    let rows: Vec<Row<'static>> = page_players
        .iter()
        .map(|player| {
            let info = player.info();
            let player_stats = player.stats();
            let is_editing = state
                .editor
                .as_ref()
                .and_then(super::editor::DeckEditor::editing_id)
                == Some(player.id());

            let mut deck_spans = vec![Span::styled(
                info.name().clone(),
                Style::new()
                    .fg(if is_editing {
                        color(COLORS.blue)
                    } else if info.is_archived() {
                        color(COLORS.subtext0)
                    } else {
                        color(COLORS.text)
                    })
                    .add_modifier(Modifier::BOLD),
            )];
            if let Some(bracket) = info.bracket() {
                deck_spans.push(Span::raw(" "));
                deck_spans.push(pill_span(bracket.short_label(), bracket_accent(bracket)));
            }
            if info.is_precon() {
                deck_spans.push(Span::raw(" "));
                deck_spans.push(pill_span("Precon", COLORS.teal));
            }
            if info.is_archived() {
                deck_spans.push(Span::raw(" "));
                deck_spans.push(pill_span("Archived", COLORS.overlay1));
            }
            for tag in info.tags() {
                deck_spans.push(Span::raw(" "));
                deck_spans.push(tag_span(tag));
            }
            if !info.description().is_empty() {
                deck_spans.push(Span::styled(
                    format!(" — {}", info.description()),
                    Style::new().fg(color(COLORS.subtext0)),
                ));
            }

            let wr_text = player_stats
                .wr()
                .map_or_else(|| "—".to_owned(), |wr| format!("{:.1}%", wr * 100.0));

            Row::new([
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
                    format!("{}W/{}G", player_stats.wins(), player_stats.games()),
                    Style::new().fg(color(COLORS.subtext0)),
                )),
            ])
        })
        .collect();

    let clamped = state.selected_row.min(page_players.len().saturating_sub(1));
    let mut table_state = TableState::default().with_selected(Some(clamped));
    let table = Table::new(
        rows,
        [
            Constraint::Min(28),
            Constraint::Length(16),
            Constraint::Length(8),
            Constraint::Length(7),
            Constraint::Length(9),
            Constraint::Length(10),
        ],
    )
    .header(header)
    .block(card_block(
        "Decks (Enter detail, e edit, m Moxfield, n new)",
        true,
    ))
    .style(surface_style())
    .row_highlight_style(selected_row_style());

    frame.render_stateful_widget(table, body_rect, &mut table_state);

    if pager_height > 0
        && let Some(&pager_rect) = chunks.get(2)
    {
        state.paginator.render(frame, pager_rect, shown_count);
    }
}

fn render_toolbar(frame: &mut Frame, area: Rect, state: &DecksState, shown_count: usize, total_count: usize) {
    let block = card_block(
        "Filter Decks (/ search, f bracket, t tag, s/S sort, c clear)",
        state.search_focused,
    );
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut top_spans = state
        .search
        .render_line("Search decks, descriptions, or tags...", state.search_focused)
        .spans;
    top_spans.push(Span::raw("   "));
    top_spans.push(pill_span(state.bracket_filter.to_string(), COLORS.blue));
    top_spans.push(Span::raw(" "));
    top_spans.push(pill_span(state.tag_filter.to_string(), COLORS.lavender));
    top_spans.push(Span::raw(" "));
    let dir_arrow = if state.sort_asc { "↑" } else { "↓" };
    top_spans.push(pill_span(
        format!("{} {dir_arrow}", state.sort_by),
        COLORS.sapphire,
    ));
    top_spans.push(Span::raw(" "));
    top_spans.push(button_span("Add Deck (n)", true, true, false));

    let colorless_only = state.color_mode == ColorFilterMode::ColorlessOnly;
    let exact_match = state.color_mode == ColorFilterMode::Exact;

    let mut filter_spans = vec![Span::styled("Colors: ", Style::new().fg(color(COLORS.subtext0)))];
    for &mtg_color in MtgColor::VARIANTS {
        let active = !colorless_only && state.color_filter.has_color(mtg_color);
        let style = if active {
            Style::new()
                .fg(color(COLORS.crust))
                .bg(color(color_accent(mtg_color)))
                .add_modifier(Modifier::BOLD)
        } else {
            Style::new().fg(color(COLORS.subtext1)).bg(color(COLORS.surface1))
        };
        filter_spans.push(Span::styled(format!(" {} ", mtg_color.letter()), style));
        filter_spans.push(Span::raw(" "));
    }
    filter_spans.push(segment_span("C (0)", colorless_only));
    filter_spans.push(Span::raw(" "));
    filter_spans.push(segment_span(
        if exact_match { "Exact (=)" } else { "Includes (=)" },
        exact_match,
    ));
    filter_spans.push(Span::raw("   "));
    let precons_box = if state.precons_only { "[x]" } else { "[ ]" };
    let archived_box = if state.show_archived { "[x]" } else { "[ ]" };
    filter_spans.push(Span::styled(
        format!("{precons_box} Precons only (p)  {archived_box} Show archived (a)   "),
        Style::new().fg(color(COLORS.subtext1)),
    ));
    let count_label = if shown_count == total_count {
        format!("{total_count} decks")
    } else {
        format!("{shown_count} / {total_count} decks")
    };
    filter_spans.push(pill_span(count_label, COLORS.sapphire));

    frame.render_widget(
        Paragraph::new(vec![Line::from(top_spans), Line::from(filter_spans)]).style(surface_style()),
        inner,
    );
}
