use commander_tournament_core::{game::record::GameRecord, player::PlayerId, tournament::Tournament};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{List, ListItem, ListState, Paragraph},
};

use crate::{
    theme::{COLORS, card_block, color, pill_span, selected_row_style, surface_style},
    widgets::Paginator,
};

pub fn render_matches_tab(
    frame: &mut Frame,
    area: Rect,
    tournament: &Tournament,
    id: PlayerId,
    deck_games: &[(usize, &GameRecord)],
    paginator: &Paginator,
    cursor: usize,
) {
    if deck_games.is_empty() {
        let block = card_block("Match History", false);
        let inner = block.inner(area);
        frame.render_widget(block, area);
        frame.render_widget(
            Paragraph::new("This deck hasn't played any matches yet.")
                .style(Style::new().fg(color(COLORS.subtext0)).bg(color(COLORS.surface0))),
            inner,
        );
        return;
    }

    let total = deck_games.len();
    let (skip, take) = paginator.slice_bounds(total);
    let pager_height = u16::from(paginator.total_pages(total) > 1);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(pager_height)])
        .split(area);

    if let Some(&list_rect) = chunks.first() {
        let block = card_block("Match History ([ / ] page)", true);
        let inner = block.inner(list_rect);
        frame.render_widget(block, list_rect);

        let page_items: Vec<ListItem<'static>> = deck_games
            .iter()
            .rev()
            .skip(skip)
            .take(take)
            .map(|&(gid, record)| ListItem::new(format_deck_match_line(tournament, id, gid, record)))
            .collect();

        let clamped = cursor.min(page_items.len().saturating_sub(1));
        let mut state = ListState::default().with_selected(Some(clamped));
        frame.render_stateful_widget(
            List::new(page_items)
                .style(surface_style())
                .highlight_style(selected_row_style()),
            inner,
            &mut state,
        );
    }

    if pager_height > 0
        && let Some(&pager_rect) = chunks.get(1)
    {
        paginator.render(frame, pager_rect, total);
    }
}

#[must_use]
pub fn format_deck_match_line(
    tournament: &Tournament,
    id: PlayerId,
    gid: usize,
    record: &GameRecord,
) -> Line<'static> {
    let won = record.winner() == id;
    let delta = record.get_player_elo_change(id).unwrap_or(0.0);
    let old_elo = record
        .get_player(id)
        .map_or_else(|| tournament.default_stats().elo(), |p| p.stats().elo());
    let new_elo = old_elo + delta;

    let seat = record
        .ids()
        .iter()
        .position(|&pid| pid == id)
        .map_or(0, |idx| idx + 1);

    let (result_label, result_color, delta_text) = if won {
        ("WIN", COLORS.green, format!("+{delta:.1}"))
    } else {
        ("LOSS", COLORS.red, format!("{delta:.1}"))
    };

    let mut spans = vec![
        Span::styled(
            format!("#{:<4} ", gid + 1),
            Style::new()
                .fg(color(COLORS.subtext0))
                .add_modifier(Modifier::BOLD),
        ),
        pill_span(result_label, result_color),
        Span::raw(" "),
        Span::styled(
            format!("{new_elo:>4.0} ({delta_text:>5})  "),
            Style::new().fg(color(result_color)).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("Seat {seat}  vs "),
            Style::new().fg(color(COLORS.subtext0)),
        ),
    ];

    let mut first = true;
    for pid in record.ids() {
        if pid == id {
            continue;
        }
        if !first {
            spans.push(Span::styled(" · ", Style::new().fg(color(COLORS.overlay0))));
        }
        first = false;
        let name = tournament
            .get_player_display_name(&pid)
            .unwrap_or_else(|| format!("Deck {pid:?}"));
        let is_winner = pid == record.winner();
        spans.push(Span::styled(
            name,
            Style::new()
                .fg(if is_winner {
                    color(COLORS.text)
                } else {
                    color(COLORS.subtext1)
                })
                .add_modifier(if is_winner {
                    Modifier::BOLD
                } else {
                    Modifier::empty()
                }),
        ));
    }

    Line::from(spans)
}
