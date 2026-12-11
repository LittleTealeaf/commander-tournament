use commander_tournament_core::{
    game::{match_player::MatchPlayer, matchup::Matchup},
    player::{PlayerId, info::PlayerInfo},
    tournament::Tournament,
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
};

use crate::theme::{
    COLORS, bracket_accent, button_span, card_block, color, mana_pip_spans, pill_span, surface_style,
};

pub fn render_pod_section(
    frame: &mut Frame,
    area: Rect,
    tournament: &Tournament,
    matchup: &Matchup,
    target_player: Option<PlayerId>,
    selected_winner: Option<usize>,
    focused_seat: usize,
) {
    let footer_height = 4;
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(8), Constraint::Length(footer_height)])
        .split(area);

    if let Some(&cards_rect) = chunks.first() {
        let players = matchup.players();
        if cards_rect.width >= 100 {
            let cols = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([
                    Constraint::Percentage(25),
                    Constraint::Percentage(25),
                    Constraint::Percentage(25),
                    Constraint::Percentage(25),
                ])
                .split(cards_rect);
            for (seat_idx, mp) in players.iter().enumerate() {
                if let Some(&rect) = cols.get(seat_idx) {
                    render_seat_card(
                        frame,
                        rect,
                        tournament,
                        seat_idx,
                        mp,
                        target_player == Some(mp.id()),
                        selected_winner == Some(seat_idx),
                        focused_seat == seat_idx,
                    );
                }
            }
        } else {
            let rows = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
                .split(cards_rect);
            for row_idx in 0..2 {
                if let Some(&row_rect) = rows.get(row_idx) {
                    let cols = Layout::default()
                        .direction(Direction::Horizontal)
                        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
                        .split(row_rect);
                    for col_idx in 0..2 {
                        let seat_idx = row_idx * 2 + col_idx;
                        if let (Some(mp), Some(&rect)) = (players.get(seat_idx), cols.get(col_idx)) {
                            render_seat_card(
                                frame,
                                rect,
                                tournament,
                                seat_idx,
                                mp,
                                target_player == Some(mp.id()),
                                selected_winner == Some(seat_idx),
                                focused_seat == seat_idx,
                            );
                        }
                    }
                }
            }
        }
    }

    if let Some(&footer_rect) = chunks.get(1) {
        render_confirmation_footer(frame, footer_rect, tournament, matchup, selected_winner);
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "Seat rendering requires explicit target, winner, and focus flags"
)]
fn render_seat_card(
    frame: &mut Frame,
    area: Rect,
    tournament: &Tournament,
    seat_idx: usize,
    mp: &MatchPlayer,
    is_target: bool,
    is_winner: bool,
    is_focused: bool,
) {
    let id = mp.id();
    let info = tournament.get_player_info(&id);
    let name = info.map_or_else(|| format!("Deck {id:?}"), |i| i.name().clone());

    let border_color = if is_winner {
        color(COLORS.green)
    } else if is_target {
        color(COLORS.blue)
    } else if is_focused {
        color(COLORS.lavender)
    } else {
        color(COLORS.surface2)
    };

    let bg = if is_winner || is_focused {
        color(COLORS.surface1)
    } else {
        color(COLORS.surface0)
    };

    let mut title_spans = vec![Span::styled(
        format!(" Seat {} ", seat_idx + 1),
        Style::new()
            .fg(if is_focused {
                color(COLORS.lavender)
            } else {
                color(COLORS.subtext0)
            })
            .add_modifier(Modifier::BOLD),
    )];
    if is_winner {
        title_spans.push(pill_span("1st Place", COLORS.green));
        title_spans.push(Span::raw(" "));
    } else if is_target {
        title_spans.push(pill_span("Target", COLORS.blue));
        title_spans.push(Span::raw(" "));
    }

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(if is_focused {
            BorderType::Double
        } else {
            BorderType::Rounded
        })
        .border_style(Style::new().fg(border_color))
        .style(Style::new().bg(bg).fg(color(COLORS.text)))
        .title(Line::from(title_spans));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut lines = Vec::new();
    lines.push(Line::from(Span::styled(
        name,
        Style::new().fg(color(COLORS.text)).add_modifier(Modifier::BOLD),
    )));

    let mut tag_spans = info.map_or_else(Vec::new, |i| mana_pip_spans(i.color_identity()));
    if let Some(bracket) = info.and_then(PlayerInfo::bracket) {
        tag_spans.push(Span::raw(" "));
        tag_spans.push(pill_span(
            format!("B{}", bracket.number()),
            bracket_accent(bracket),
        ));
    }
    if info.is_some_and(PlayerInfo::is_precon) {
        tag_spans.push(Span::raw(" "));
        tag_spans.push(pill_span("Precon", COLORS.teal));
    }
    lines.push(Line::from(tag_spans));
    lines.push(Line::raw(""));
    lines.push(Line::from(vec![
        Span::styled("Elo:          ", Style::new().fg(color(COLORS.subtext0))),
        Span::styled(
            format!("{:.1}", mp.stats().elo()),
            Style::new().fg(color(COLORS.text)).add_modifier(Modifier::BOLD),
        ),
    ]));
    lines.push(Line::from(vec![
        Span::styled("Expected Win: ", Style::new().fg(color(COLORS.subtext0))),
        Span::styled(
            format!("{:.1}%", mp.expected() * 100.0),
            Style::new().fg(color(COLORS.subtext1)),
        ),
    ]));
    lines.push(Line::from(vec![
        Span::styled("Stakes:       ", Style::new().fg(color(COLORS.subtext0))),
        Span::styled(
            format!("+{:.1}", mp.elo_win()),
            Style::new().fg(color(COLORS.green)),
        ),
        Span::styled(" / ", Style::new().fg(color(COLORS.overlay0))),
        Span::styled(
            format!("-{:.1}", mp.elo_loss()),
            Style::new().fg(color(COLORS.red)),
        ),
    ]));

    if info.and_then(PlayerInfo::moxfield_goldfish_link).is_some() {
        lines.push(Line::from(Span::styled(
            "Goldfish on Moxfield (M)",
            Style::new().fg(color(COLORS.sapphire)),
        )));
    }

    lines.push(Line::raw(""));
    lines.push(Line::from(if is_winner {
        button_span("Selected Winner (Space)", true, true, is_focused)
    } else {
        button_span("Record 1st Place (Space)", false, true, is_focused)
    }));

    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .style(Style::new().bg(bg).fg(color(COLORS.text))),
        inner,
    );
}

fn render_confirmation_footer(
    frame: &mut Frame,
    area: Rect,
    tournament: &Tournament,
    matchup: &Matchup,
    selected_winner: Option<usize>,
) {
    let block = card_block("Pod Actions", false);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let status_line = if let Some(seat_idx) = selected_winner
        && let Some(mp) = matchup.players().get(seat_idx)
    {
        let name = tournament
            .get_player_display_name(&mp.id())
            .unwrap_or_else(|| format!("Deck {:?}", mp.id()));
        Line::from(vec![
            Span::styled(
                "Winner: ",
                Style::new().fg(color(COLORS.green)).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("Seat {} — {name} (+{:.1} Elo)", seat_idx + 1, mp.elo_win()),
                Style::new().fg(color(COLORS.text)).add_modifier(Modifier::BOLD),
            ),
        ])
    } else {
        Line::from(Span::styled(
            "Select the 1st-place winner on one of the 4 seat cards above (1–4 / ←→ + Space).",
            Style::new().fg(color(COLORS.subtext0)),
        ))
    };

    let goldfish_count = matchup
        .ids()
        .into_iter()
        .filter(|id| {
            tournament
                .get_player_info(id)
                .and_then(PlayerInfo::moxfield_goldfish_link)
                .is_some()
        })
        .count();

    let can_confirm = selected_winner.is_some();
    let mut action_spans = Vec::new();
    if goldfish_count > 0 {
        action_spans.push(button_span(
            &format!("Open All Goldfish ({goldfish_count}) (O)"),
            false,
            true,
            false,
        ));
        action_spans.push(Span::raw(" "));
    }
    action_spans.push(button_span("Clear Pod (x)", false, true, false));
    action_spans.push(Span::raw(" "));
    action_spans.push(button_span("Confirm Result (c)", false, can_confirm, false));
    action_spans.push(Span::raw(" "));
    action_spans.push(button_span(
        "Confirm & Next Pod (n)",
        true,
        can_confirm,
        can_confirm,
    ));

    frame.render_widget(
        Paragraph::new(vec![status_line, Line::from(action_spans)]).style(surface_style()),
        inner,
    );
}
