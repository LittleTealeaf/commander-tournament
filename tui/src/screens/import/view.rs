use commander_tournament_core::{game::record::GameRecord, tournament::Tournament};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{List, ListItem, Paragraph, Wrap},
};
use strum::VariantArray;

use crate::theme::{COLORS, button_span, card_block, color, pill_span, segment_span, surface_style};

use super::super::overview::render_empty_box;
use super::{ImportOrder, ImportState};

pub fn render_import(frame: &mut Frame, area: Rect, state: &ImportState, current: Option<&Tournament>) {
    let Some(current) = current else {
        render_empty_box(
            frame,
            area,
            "No tournament file open",
            "Open or create a tournament file before importing games into it.",
            Some("Back (Esc)"),
        );
        return;
    };

    let err_height = if state.error.is_some() { 3 } else { 0 };
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(err_height),
            Constraint::Min(1),
        ])
        .split(area);

    if let Some(&header_rect) = chunks.first() {
        let block = card_block("Import & Splice Games", false);
        let inner = block.inner(header_rect);
        frame.render_widget(block, header_rect);

        let mut spans = vec![
            button_span("Back (Esc)", false, true, false),
            Span::raw("   "),
            Span::styled(
                "Import & Splice Games",
                Style::new().fg(color(COLORS.text)).add_modifier(Modifier::BOLD),
            ),
        ];
        if state.source.is_some() {
            spans.push(Span::raw("   "));
            spans.push(button_span("Clear File (x)", false, true, false));
            spans.push(Span::raw(" "));
            spans.push(button_span("Change File (o)", false, true, false));
        }
        frame.render_widget(Paragraph::new(Line::from(spans)).style(surface_style()), inner);
    }

    if let (Some(err), Some(&err_rect)) = (&state.error, chunks.get(1)) {
        let block = card_block("Import Error", false);
        let inner = block.inner(err_rect);
        frame.render_widget(block, err_rect);
        frame.render_widget(
            Paragraph::new(Span::styled(err.clone(), Style::new().fg(color(COLORS.red))))
                .style(surface_style()),
            inner,
        );
    }

    let Some(&body_rect) = chunks.get(2) else {
        return;
    };

    let Some((imported, path)) = &state.source else {
        render_empty_box(
            frame,
            body_rect,
            "Select a tournament file to import",
            "Pick a .ron, .json, or .toml file to merge its decks and games into your current tournament.",
            Some("Choose File... (o / Enter)"),
        );
        return;
    };

    let file_name = path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );

    let pager_height = u16::from(state.paginator.total_pages(imported.games().len()) > 1);
    let body_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(5),
            Constraint::Length(5),
            Constraint::Min(4),
            Constraint::Length(pager_height),
            Constraint::Length(3),
        ])
        .split(body_rect);

    if let Some(&sum_rect) = body_chunks.first() {
        let total_games = imported.games().len();
        let total_decks = imported.players().len();
        let matched_decks = imported
            .players()
            .values()
            .filter(|info| current.get_player_id(info.name()).is_some())
            .count();
        let new_decks = total_decks.saturating_sub(matched_decks);

        let block = card_block("Import Source Summary", false);
        let inner = block.inner(sum_rect);
        frame.render_widget(block, sum_rect);
        let line = Line::from(vec![
            Span::styled(
                file_name,
                Style::new().fg(color(COLORS.blue)).add_modifier(Modifier::BOLD),
            ),
            Span::raw("   "),
            pill_span(format!("{total_games} games"), COLORS.sapphire),
            Span::raw(" "),
            pill_span(format!("{matched_decks} matched decks"), COLORS.green),
            Span::raw(" "),
            pill_span(format!("{new_decks} new decks"), COLORS.blue),
        ]);
        frame.render_widget(Paragraph::new(line).style(surface_style()), inner);
    }

    if let Some(&order_rect) = body_chunks.get(1) {
        let block = card_block("Timeline Splice Position (a / p / Tab)", false);
        let inner = block.inner(order_rect);
        frame.render_widget(block, order_rect);

        let mut btn_spans = Vec::new();
        for order in ImportOrder::VARIANTS {
            btn_spans.push(segment_span(&order.to_string(), *order == state.order));
            btn_spans.push(Span::raw(" "));
        }
        let explanation = match state.order {
            ImportOrder::Append => {
                "Appends imported games after your current match history and continues Plackett-Luce Elo calculation."
            }
            ImportOrder::Prepend => {
                "Inserts imported games before Game 1, shifts existing games after them, and replays all Plackett-Luce ratings chronologically."
            }
        };
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(btn_spans),
                Line::from(Span::styled(explanation, Style::new().fg(color(COLORS.subtext0)))),
            ])
            .wrap(Wrap { trim: true })
            .style(surface_style()),
            inner,
        );
    }

    if let Some(&decks_rect) = body_chunks.get(2) {
        let block = card_block(
            "Decks in Import File (Green = Matched by Name, Blue = New Deck)",
            false,
        );
        let inner = block.inner(decks_rect);
        frame.render_widget(block, decks_rect);

        let mut decks: Vec<(String, bool)> = imported
            .players()
            .values()
            .map(|info| {
                let is_matched = current.get_player_id(info.name()).is_some();
                (info.display_name(), is_matched)
            })
            .collect();
        decks.sort_by_key(|(name, _)| name.to_lowercase());

        let mut spans = Vec::new();
        for (name, matched) in decks {
            let accent = if matched { COLORS.green } else { COLORS.blue };
            spans.push(pill_span(name, accent));
            spans.push(Span::raw(" "));
        }
        frame.render_widget(
            Paragraph::new(Line::from(spans))
                .wrap(Wrap { trim: true })
                .style(surface_style()),
            inner,
        );
    }

    if let Some(&games_rect) = body_chunks.get(3) {
        let total = imported.games().len();
        let block = card_block("Games to Import ([ / ] page)", false);
        let inner = block.inner(games_rect);
        frame.render_widget(block, games_rect);

        if total == 0 {
            frame.render_widget(
                Paragraph::new("This file contains no games (only decks will be imported).")
                    .style(Style::new().fg(color(COLORS.subtext0)).bg(color(COLORS.surface0))),
                inner,
            );
        } else {
            let (skip, take) = state.paginator.slice_bounds(total);
            let items: Vec<ListItem<'static>> = imported
                .games()
                .iter()
                .enumerate()
                .skip(skip)
                .take(take)
                .map(|(idx, record)| ListItem::new(render_preview_line(imported, idx, record)))
                .collect();
            frame.render_widget(List::new(items).style(surface_style()), inner);
        }
    }

    if pager_height > 0
        && let Some(&pager_rect) = body_chunks.get(4)
    {
        state.paginator.render(frame, pager_rect, imported.games().len());
    }

    if let Some(&footer_rect) = body_chunks.get(5) {
        let can_apply = !imported.games().is_empty() || !imported.players().is_empty();
        let label = format!("Import {} Games (Enter)", imported.games().len());
        let block = card_block("Confirm Import", false);
        let inner = block.inner(footer_rect);
        frame.render_widget(block, footer_rect);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                button_span("Cancel (Esc)", false, true, false),
                Span::raw("   "),
                button_span(&label, true, can_apply, can_apply),
            ]))
            .style(surface_style()),
            inner,
        );
    }
}

fn render_preview_line(imported: &Tournament, idx: usize, record: &GameRecord) -> Line<'static> {
    let winner_name = imported
        .get_player_display_name(&record.winner())
        .unwrap_or_else(|| format!("Deck {:?}", record.winner()));

    let mut winner_seen = false;
    let losers: Vec<String> = record
        .ids()
        .into_iter()
        .filter(|&id| {
            if !winner_seen && id == record.winner() {
                winner_seen = true;
                false
            } else {
                true
            }
        })
        .map(|id| {
            imported
                .get_player_display_name(&id)
                .unwrap_or_else(|| format!("Deck {id:?}"))
        })
        .collect();

    Line::from(vec![
        Span::styled(
            format!("#{:<4} ", idx + 1),
            Style::new()
                .fg(color(COLORS.subtext0))
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "W ",
            Style::new().fg(color(COLORS.green)).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            winner_name,
            Style::new().fg(color(COLORS.text)).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(" vs {}", losers.join(" · ")),
            Style::new().fg(color(COLORS.subtext1)),
        ),
    ])
}
