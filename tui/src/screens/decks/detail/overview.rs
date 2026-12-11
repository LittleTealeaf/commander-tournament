use core::cmp::Reverse;

use commander_tournament_core::{
    analytics::winloss::MatchPerformance,
    game::record::GameRecord,
    player::{PlayerId, RegisteredPlayer, color::MtgColor},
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

use crate::theme::{COLORS, card_block, color, color_accent, progress_bar_spans, surface_style};

use super::matches::format_deck_match_line;

#[derive(Debug, Clone, Copy)]
pub struct SeatBreakdown {
    pub games: [u32; 4],
    pub wins: [u32; 4],
}

pub fn render_overview_tab(
    frame: &mut Frame,
    area: Rect,
    tournament: &Tournament,
    player: RegisteredPlayer<'_>,
    seats: &SeatBreakdown,
    deck_games: &[(usize, &GameRecord)],
    scroll: u16,
) {
    let seat_games = &seats.games;
    let seat_wins = &seats.wins;
    let id = player.id();
    let player_stats = player.stats();

    let mut elo_ranking: Vec<(PlayerId, f64)> = tournament
        .registered_players()
        .map(|p| (p.id(), p.stats().elo()))
        .collect();
    elo_ranking.sort_by(|a, b| b.1.total_cmp(&a.1));
    let rank = elo_ranking
        .iter()
        .position(|(pid, _)| *pid == id)
        .map_or(0, |idx| idx + 1);
    let total_decks = elo_ranking.len();

    let wr_display = player_stats
        .wr()
        .map_or_else(|| "—".to_owned(), |wr| format!("{:.1}%", wr * 100.0));

    let best_seat_text = seat_games
        .iter()
        .zip(seat_wins.iter())
        .enumerate()
        .filter(|(_, (g, _))| **g > 0)
        .max_by(|(_, (g1, w1)), (_, (g2, w2))| {
            let r1 = f64::from(**w1) / f64::from(**g1);
            let r2 = f64::from(**w2) / f64::from(**g2);
            r1.total_cmp(&r2)
        })
        .map_or_else(
            || ("—".to_owned(), "No seat data".to_owned()),
            |(idx, (g, w))| {
                let pct = (f64::from(*w) / f64::from(*g)) * 100.0;
                (format!("Seat {}", idx + 1), format!("{pct:.1}% ({w}W / {g}G)"))
            },
        );

    let kpi_height = if area.width >= 96 { 4 } else { 8 };
    let mid_height = if area.width >= 96 { 7 } else { 14 };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(kpi_height),
            Constraint::Length(mid_height),
            Constraint::Min(1),
        ])
        .split(area);

    if let Some(&kpi_rect) = chunks.first() {
        let cards = [
            (
                "Current Elo",
                format!("{:.1}", player_stats.elo()),
                format!("Peak {:.1}", player_stats.elo_peak()),
                COLORS.blue,
            ),
            (
                "1st-Place Win Rate",
                wr_display,
                format!("{}W / {}G", player_stats.wins(), player_stats.games()),
                COLORS.green,
            ),
            (
                "Leaderboard Rank",
                if rank > 0 {
                    format!("#{rank}")
                } else {
                    "—".to_owned()
                },
                format!("of {total_decks} decks"),
                COLORS.mauve,
            ),
            ("Best Seat", best_seat_text.0, best_seat_text.1, COLORS.sapphire),
        ];

        if kpi_rect.width >= 96 {
            let cols = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([
                    Constraint::Percentage(25),
                    Constraint::Percentage(25),
                    Constraint::Percentage(25),
                    Constraint::Percentage(25),
                ])
                .split(kpi_rect);
            for (idx, (label, val, sub, accent)) in cards.into_iter().enumerate() {
                if let Some(&r) = cols.get(idx) {
                    render_kpi_card(frame, r, label, &val, &sub, accent);
                }
            }
        } else {
            let rows = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
                .split(kpi_rect);
            for row_idx in 0..2 {
                if let Some(&row_rect) = rows.get(row_idx) {
                    let cols = Layout::default()
                        .direction(Direction::Horizontal)
                        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
                        .split(row_rect);
                    for col_idx in 0..2 {
                        if let (Some((label, val, sub, accent)), Some(&r)) =
                            (cards.get(row_idx * 2 + col_idx), cols.get(col_idx))
                        {
                            render_kpi_card(frame, r, label, val, sub, *accent);
                        }
                    }
                }
            }
        }
    }

    if let Some(&mid_rect) = chunks.get(1) {
        if area.width >= 96 {
            let cols = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
                .split(mid_rect);
            if let Some(&left) = cols.first() {
                render_seat_breakdown(frame, left, seat_games, seat_wins);
            }
            if let Some(&right) = cols.get(1) {
                render_color_matchups(frame, right, tournament, id);
            }
        } else {
            let rows = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Length(7), Constraint::Length(7)])
                .split(mid_rect);
            if let Some(&top) = rows.first() {
                render_seat_breakdown(frame, top, seat_games, seat_wins);
            }
            if let Some(&bot) = rows.get(1) {
                render_color_matchups(frame, bot, tournament, id);
            }
        }
    }

    if let Some(&bottom_rect) = chunks.get(2) {
        let block = card_block("Notable Opponent Matchups & Recent Matches (j/k scroll)", false);
        let inner = block.inner(bottom_rect);
        frame.render_widget(block, bottom_rect);

        let mut lines = Vec::new();
        append_notable_opponents(&mut lines, tournament, id);
        lines.push(Line::raw(""));
        append_recent_matches(&mut lines, tournament, id, deck_games, 8);

        frame.render_widget(
            Paragraph::new(lines)
                .scroll((scroll, 0))
                .wrap(Wrap { trim: false })
                .style(surface_style()),
            inner,
        );
    }
}

fn render_kpi_card(
    frame: &mut Frame,
    area: Rect,
    label: &str,
    value: &str,
    subtitle: &str,
    accent: catppuccin::Color,
) {
    let block = card_block(label, false);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(Span::styled(
                value.to_owned(),
                Style::new().fg(color(accent)).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                subtitle.to_owned(),
                Style::new().fg(color(COLORS.subtext1)),
            )),
        ])
        .style(surface_style()),
        inner,
    );
}

fn render_seat_breakdown(frame: &mut Frame, area: Rect, seat_games: &[u32; 4], seat_wins: &[u32; 4]) {
    let block = card_block("Turn-Order Seat Performance", false);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let bar_width = usize::from(inner.width.saturating_sub(28).clamp(6, 18));
    let mut lines = Vec::with_capacity(4);

    for seat_idx in 0..4 {
        let g = seat_games.get(seat_idx).copied().unwrap_or(0);
        let w = seat_wins.get(seat_idx).copied().unwrap_or(0);
        let ratio = if g > 0 { f64::from(w) / f64::from(g) } else { 0.0 };
        let accent = if ratio >= 0.30 {
            COLORS.green
        } else if ratio >= 0.20 {
            COLORS.blue
        } else {
            COLORS.peach
        };
        let pct_label = if g > 0 {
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
            format!("  {w}W / {g}G"),
            Style::new().fg(color(COLORS.subtext0)),
        ));
        lines.push(Line::from(spans));
    }

    frame.render_widget(Paragraph::new(lines).style(surface_style()), inner);
}

fn render_color_matchups(frame: &mut Frame, area: Rect, tournament: &Tournament, id: PlayerId) {
    let color_perf = tournament
        .analytics()
        .player_vs_color_performance(id)
        .unwrap_or_default();

    let block = card_block("Matchup Win Rate vs. Colors", false);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let bar_width = usize::from(inner.width.saturating_sub(32).clamp(6, 18));
    let mut lines = Vec::with_capacity(5);

    for &mtg_color in MtgColor::VARIANTS {
        let perf = color_perf.get(&mtg_color).copied().unwrap_or_default();
        let wr = perf.winrate();
        let ratio = wr.unwrap_or(0.0);
        let pct_label = wr.map_or_else(|| "    —".to_owned(), |v| format!("{:>5.1}%", v * 100.0));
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
        spans.extend(progress_bar_spans(ratio, bar_width, accent));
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

    frame.render_widget(Paragraph::new(lines).style(surface_style()), inner);
}

fn append_notable_opponents(lines: &mut Vec<Line<'static>>, tournament: &Tournament, id: PlayerId) {
    let mut matchups: Vec<(RegisteredPlayer<'_>, MatchPerformance)> = tournament
        .analytics()
        .player_vs_player_performance(id)
        .map_or_default(Iterator::collect);

    lines.push(Line::from(Span::styled(
        "Notable Opponent Matchups (W-L-D)",
        Style::new().fg(color(COLORS.text)).add_modifier(Modifier::BOLD),
    )));

    if matchups.is_empty() {
        lines.push(Line::from(Span::styled(
            "  No opponent matchup data yet.",
            Style::new().fg(color(COLORS.subtext0)),
        )));
        return;
    }

    matchups.sort_by_key(|(p, perf)| (Reverse(*perf), p.id()));

    let best: Vec<_> = matchups.iter().take(4).copied().collect();
    let worst: Vec<_> = matchups
        .iter()
        .rev()
        .take(4)
        .filter(|(p, _)| !best.iter().any(|(bp, _)| bp.id() == p.id()))
        .copied()
        .collect();

    lines.push(Line::from(Span::styled(
        "  Best Matchups:",
        Style::new().fg(color(COLORS.green)).add_modifier(Modifier::BOLD),
    )));
    for (opp, perf) in best {
        lines.push(Line::from(vec![
            Span::styled(
                format!("    {:<32} ", opp.info().display_name()),
                Style::new().fg(color(COLORS.text)),
            ),
            Span::styled(
                format!("{}-{}-{}", perf.wins(), perf.losses(), perf.draws()),
                Style::new().fg(color(COLORS.green)).add_modifier(Modifier::BOLD),
            ),
        ]));
    }

    if !worst.is_empty() {
        lines.push(Line::from(Span::styled(
            "  Toughest Matchups:",
            Style::new().fg(color(COLORS.red)).add_modifier(Modifier::BOLD),
        )));
        for (opp, perf) in worst {
            lines.push(Line::from(vec![
                Span::styled(
                    format!("    {:<32} ", opp.info().display_name()),
                    Style::new().fg(color(COLORS.text)),
                ),
                Span::styled(
                    format!("{}-{}-{}", perf.wins(), perf.losses(), perf.draws()),
                    Style::new().fg(color(COLORS.red)).add_modifier(Modifier::BOLD),
                ),
            ]));
        }
    }
}

fn append_recent_matches(
    lines: &mut Vec<Line<'static>>,
    tournament: &Tournament,
    id: PlayerId,
    deck_games: &[(usize, &GameRecord)],
    limit: usize,
) {
    lines.push(Line::from(vec![
        Span::styled(
            "Recent Matches  ",
            Style::new().fg(color(COLORS.text)).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("({} total games)", deck_games.len()),
            Style::new().fg(color(COLORS.subtext0)),
        ),
    ]));

    if deck_games.is_empty() {
        lines.push(Line::from(Span::styled(
            "  This deck hasn't played any matches yet.",
            Style::new().fg(color(COLORS.subtext0)),
        )));
    } else {
        for &(gid, record) in deck_games.iter().rev().take(limit) {
            lines.push(format_deck_match_line(tournament, id, gid, record));
        }
    }
}
