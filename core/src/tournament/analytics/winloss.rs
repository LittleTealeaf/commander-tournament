use std::collections::BTreeMap;

use itertools::Itertools;

use crate::{
    analytics::winloss::MatchPerformance,
    error::TournamentError,
    game::record::GameRecord,
    player::{
        PlayerId, RegisteredPlayer,
        color::{ColorIdentity, MtgColor},
    },
    tournament::Tournament,
    utils::{FastMap, FastSet, sum_into_btree, sum_into_fast_map},
};

fn player_performance(
    tourn: &Tournament,
    id: PlayerId,
    pool: Option<&dyn Fn(PlayerId) -> bool>,
) -> Result<FastMap<PlayerId, MatchPerformance>, TournamentError> {
    tourn.require_id_registered(id)?;

    let games = tourn.get_player_games(id)?;
    let performances = games.flat_map(|game| match_performances(game, |i| i == id));
    let filtered_performances = performances.filter(|(id, _)| pool.is_none_or(|f| f(*id)));
    Ok(sum_into_fast_map(filtered_performances))
}

fn player_vs_player_all_performances<'a>(
    tourn: &'a Tournament,
    id: PlayerId,
    pool: Option<&dyn Fn(PlayerId) -> bool>,
) -> Result<impl Iterator<Item = (RegisteredPlayer<'a>, MatchPerformance)> + use<'a>, TournamentError> {
    Ok(player_performance(tourn, id, pool)?
        .into_iter()
        .filter_map(|(id, perf)| Some((tourn.get_registered_player(id)?, perf))))
}

pub(super) fn player_vs_player_performance<'a>(
    tourn: &'a Tournament,
    id: PlayerId,
    pool: Option<&dyn Fn(PlayerId) -> bool>,
) -> Result<impl Iterator<Item = (RegisteredPlayer<'a>, MatchPerformance)> + use<'a>, TournamentError> {
    let players = player_vs_player_all_performances(tourn, id, pool)?;
    let filtered = players.filter(move |(player, _)| player.id() != id);
    Ok(filtered)
}

pub(super) fn player_vs_identity_performance(
    tourn: &Tournament,
    id: PlayerId,
    pool: Option<&dyn Fn(PlayerId) -> bool>,
) -> Result<BTreeMap<ColorIdentity, MatchPerformance>, TournamentError> {
    Ok(sum_into_btree(
        player_vs_player_all_performances(tourn, id, pool)?
            .map(|(player, perf)| (player.info().color_identity(), perf)),
    ))
}

pub(super) fn player_vs_color_performance(
    tourn: &Tournament,
    id: PlayerId,
    pool: Option<&dyn Fn(PlayerId) -> bool>,
) -> Result<BTreeMap<MtgColor, MatchPerformance>, TournamentError> {
    Ok(sum_into_btree(
        player_vs_player_all_performances(tourn, id, pool)?.flat_map(|(player, perf)| {
            player
                .info()
                .color_identity()
                .colors()
                .map(move |color| (color, perf))
        }),
    ))
}

pub(super) fn identity_vs_identity_performance(
    tourn: &Tournament,
    identity: ColorIdentity,
    pool: Option<&dyn Fn(PlayerId) -> bool>,
) -> BTreeMap<ColorIdentity, MatchPerformance> {
    let players = tourn
        .players()
        .iter()
        .filter(|(id, info)| info.color_identity() == identity && pool.is_none_or(|f| f(**id)))
        .map(|(id, _)| *id)
        .collect::<FastSet<PlayerId>>();

    sum_into_btree(
        tourn
            .games()
            .iter()
            .flat_map(|game| match_performances(game, |id| players.contains(&id)))
            .filter_map(|(id, perf)| {
                let info = tourn.get_player_info(&id)?;
                pool.is_none_or(|f| f(id))
                    .then_some((info.color_identity(), perf))
            }),
    )
}

pub(super) fn identity_vs_color_performance(
    tourn: &Tournament,
    identity: ColorIdentity,
    pool: Option<&dyn Fn(PlayerId) -> bool>,
) -> BTreeMap<MtgColor, MatchPerformance> {
    sum_into_btree(
        identity_vs_identity_performance(tourn, identity, pool)
            .into_iter()
            .flat_map(|(identity, perf)| identity.colors().map(move |color| (color, perf))),
    )
}

pub(super) fn color_vs_color_performance(
    tourn: &Tournament,
    color: MtgColor,
    pool: Option<&dyn Fn(PlayerId) -> bool>,
) -> BTreeMap<MtgColor, MatchPerformance> {
    let players = tourn
        .players()
        .iter()
        .filter(|(id, info)| pool.is_none_or(|f| f(**id)) && info.color_identity().has_color(color))
        .map(|(id, _)| *id)
        .collect::<FastSet<PlayerId>>();

    sum_into_btree(
        tourn
            .games()
            .iter()
            .flat_map(|game| match_performances(game, |id| players.contains(&id)))
            .filter_map(|(id, perf)| {
                let info = tourn.get_player_info(&id)?;
                pool.is_none_or(|f| f(id))
                    .then_some((info.color_identity(), perf))
            })
            .flat_map(|(identity, perf)| identity.colors().map(move |color| (color, perf))),
    )
}

fn match_performances<F>(
    game: &GameRecord,
    predicate: F,
) -> impl Iterator<Item = (PlayerId, MatchPerformance)>
where
    F: Fn(PlayerId) -> bool,
{
    let players = game.ids();
    let winner = game.winner();

    let index_winner = players
        .iter()
        .find_position(|i| *i == &winner)
        .map_or_default(|(i, _)| i);

    players
        .into_iter()
        .enumerate()
        .filter(move |(_, id)| predicate(*id))
        .flat_map(move |(i, _)| {
            game.ids()
                .into_iter()
                .enumerate()
                .filter(move |(j, _)| &i != j)
                .map(move |(j, id)| {
                    if i == index_winner {
                        (id, MatchPerformance::WIN)
                    } else if j == index_winner {
                        (id, MatchPerformance::LOSS)
                    } else {
                        (id, MatchPerformance::DRAW)
                    }
                })
        })
}
