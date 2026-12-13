pub mod matches;
pub mod matchups;
pub mod overview;

use commander_tournament_core::{game::record::GameRecord, player::RegisteredPlayer, tournament::Tournament};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
};
use strum::VariantArray;

use crate::{
    theme::{
        COLORS, bracket_accent, button_span, card_block, color, mana_pip_spans, pill_span, segment_span,
        surface_style, tag_span,
    },
    widgets::Paginator,
};

use super::DetailTab;

#[derive(Debug, Clone, Copy)]
pub struct DetailRenderArgs<'a> {
    pub active_tab: DetailTab,
    pub paginator: &'a Paginator,
    pub cursor: usize,
    pub scroll: u16,
}

pub fn render_deck_detail(
    frame: &mut Frame,
    area: Rect,
    tournament: &Tournament,
    player: RegisteredPlayer<'_>,
    args: DetailRenderArgs<'_>,
) {
    let id = player.id();

    let mut seat_games = [0_u32; 4];
    let mut seat_wins = [0_u32; 4];
    let mut deck_games: Vec<(usize, &GameRecord)> = Vec::new();

    for (gid, record) in tournament.games().iter().enumerate() {
        if !record.has_player(id) {
            continue;
        }
        deck_games.push((gid, record));

        let mut winner_counted = false;
        for (seat_idx, mp) in record.players().iter().enumerate() {
            if mp.id() == id
                && let (Some(g), Some(w)) = (seat_games.get_mut(seat_idx), seat_wins.get_mut(seat_idx))
            {
                *g += 1;
                if !winner_counted && record.winner() == id {
                    *w += 1;
                    winner_counted = true;
                }
            }
        }
    }

    let info = player.info();
    let header_height = 4 + u16::from(!info.description().is_empty()) + u16::from(!info.tags().is_empty());

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(header_height),
            Constraint::Length(1),
            Constraint::Min(1),
        ])
        .split(area);

    if let Some(&header_rect) = chunks.first() {
        render_detail_header(frame, header_rect, player);
    }

    if let Some(&tab_rect) = chunks.get(1) {
        let mut spans = Vec::new();
        for tab in DetailTab::VARIANTS {
            spans.push(segment_span(&tab.to_string(), *tab == args.active_tab));
            spans.push(Span::raw(" "));
        }
        spans.push(Span::styled(
            "(Tab / BackTab)",
            Style::new().fg(color(COLORS.overlay1)),
        ));
        frame.render_widget(
            Paragraph::new(Line::from(spans)).style(Style::new().bg(color(COLORS.crust))),
            tab_rect,
        );
    }

    if let Some(&body_rect) = chunks.get(2) {
        let seats = overview::SeatBreakdown {
            games: seat_games,
            wins: seat_wins,
        };
        match args.active_tab {
            DetailTab::Overview => overview::render_overview_tab(
                frame,
                body_rect,
                tournament,
                player,
                &seats,
                &deck_games,
                args.scroll,
            ),
            DetailTab::VsDecks => {
                matchups::render_vs_decks_tab(frame, body_rect, tournament, id, args.paginator, args.cursor);
            }
            DetailTab::VsIdentities => {
                matchups::render_vs_identities_tab(frame, body_rect, tournament, id, args.scroll);
            }
            DetailTab::Matches => matches::render_matches_tab(
                frame,
                body_rect,
                tournament,
                id,
                &deck_games,
                args.paginator,
                args.cursor,
            ),
        }
    }
}

fn render_detail_header(frame: &mut Frame, area: Rect, player: RegisteredPlayer<'_>) {
    let info = player.info();
    let block = card_block("Deck Detail (Esc Back)", false);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut action_spans = vec![button_span("Back (Esc)", false, true, false), Span::raw(" ")];
    if info.moxfield_link().is_some() {
        action_spans.push(button_span("Moxfield (m)", false, true, false));
        action_spans.push(Span::raw(" "));
    }
    action_spans.push(button_span("Edit (e)", false, true, false));
    action_spans.push(Span::raw(" "));
    action_spans.push(button_span("Practice This Deck (p)", true, true, true));

    let mut title_spans = vec![Span::styled(
        info.name().clone(),
        Style::new().fg(color(COLORS.text)).add_modifier(Modifier::BOLD),
    )];
    title_spans.push(Span::raw("  "));
    title_spans.extend(mana_pip_spans(info.color_identity()));
    if let Some(bracket) = info.bracket() {
        title_spans.push(Span::raw(" "));
        title_spans.push(pill_span(bracket.short_label(), bracket_accent(bracket)));
    }
    if info.is_precon() {
        title_spans.push(Span::raw(" "));
        title_spans.push(pill_span("Precon", COLORS.teal));
    }
    if info.is_archived() {
        title_spans.push(Span::raw(" "));
        title_spans.push(pill_span("Archived", COLORS.overlay1));
    }

    let mut lines = vec![Line::from(action_spans), Line::from(title_spans)];
    if !info.description().is_empty() {
        lines.push(Line::from(Span::styled(
            info.description().clone(),
            Style::new().fg(color(COLORS.subtext1)),
        )));
    }
    if !info.tags().is_empty() {
        let mut tag_spans = Vec::new();
        for tag in info.tags() {
            tag_spans.push(tag_span(tag));
            tag_spans.push(Span::raw(" "));
        }
        lines.push(Line::from(tag_spans));
    }

    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .style(surface_style()),
        inner,
    );
}
