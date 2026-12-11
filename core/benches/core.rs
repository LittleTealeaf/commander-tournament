#![allow(
    clippy::needless_pass_by_value,
    reason = "Gungraun benchmarks receive owned setup values"
)]
#![allow(clippy::significant_drop_tightening, reason = "gungraun code")]

use core::hint::black_box;

use commander_tournament_core::{
    game::{entry::GameEntry, next_mode::NextPlayerMode},
    player::{
        PlayerId,
        color::{ColorIdentity, MtgColor},
    },
    tournament::Tournament,
};
use gungraun::prelude::*;

fn active_non_precon_ids(tourn: &Tournament) -> Vec<PlayerId> {
    tourn
        .registered_players()
        .filter(|player| !player.info().is_archived() && !player.info().is_precon())
        .map(|player| player.id())
        .collect()
}

fn setup_tournament(params: (usize, usize)) -> Tournament {
    let mut tourn = Tournament::generate_tournament(params.0, params.1).expect("generate tournament");

    let ids: Vec<PlayerId> = tourn.players().keys().copied().collect();

    for (idx, (id, identity)) in ids
        .into_iter()
        .zip(ColorIdentity::IDENTITIES.iter().copied().cycle())
        .enumerate()
    {
        let is_precon = idx % 8 == 0;
        tourn
            .update_player_info(&id, |info| {
                info.with_color_identity(identity).with_is_precon(is_precon)
            })
            .expect("update player info");
    }

    tourn
}

fn setup_matchmaker(params: (usize, usize)) -> (Tournament, PlayerId) {
    let tourn = setup_tournament(params);
    let target = active_non_precon_ids(&tourn)
        .into_iter()
        .next()
        .expect("at least one active non-precon player");
    (tourn, target)
}

fn setup_pool(params: (usize, usize)) -> (Tournament, Vec<PlayerId>) {
    let tourn = setup_tournament(params);
    let mut ids = active_non_precon_ids(&tourn);
    let half = (ids.len() / 2).max(1);
    ids.truncate(half);
    (tourn, ids)
}

fn setup_four_players(params: (usize, usize)) -> (Tournament, [PlayerId; 4]) {
    let tourn = setup_tournament(params);
    let mut iter = tourn.players().keys().copied();
    let pod = [
        iter.next().expect("seat 1"),
        iter.next().expect("seat 2"),
        iter.next().expect("seat 3"),
        iter.next().expect("seat 4"),
    ];
    (tourn, pod)
}

fn setup_record_entry(params: (usize, usize)) -> (Tournament, GameEntry) {
    let (tourn, ids) = setup_four_players(params);
    let winner = ids[0];
    let entry = GameEntry::new(ids, winner).expect("game entry");
    (tourn, entry)
}

fn setup_serialized_ron(params: (usize, usize)) -> String {
    let tourn = setup_tournament(params);
    ron::to_string(&tourn).expect("serialize ron")
}

#[library_benchmark]
#[bench::standard(args = [(40, 200)], setup = setup_matchmaker)]
fn create_match((tourn, target): (Tournament, PlayerId)) {
    let _ = black_box(
        tourn
            .matchmaker()
            .create_match(black_box(target))
            .expect("create match"),
    );
}

#[library_benchmark]
#[bench::filtered(args = [(40, 200)], setup = setup_matchmaker)]
fn create_match_filtered((tourn, target): (Tournament, PlayerId)) {
    let _ = black_box(
        tourn
            .matchmaker()
            .filter_pool(|info| !info.info().is_precon())
            .create_match(black_box(target))
            .expect("create filtered match"),
    );
}

#[library_benchmark]
#[bench::default(args = [(40, 200)], setup = setup_tournament)]
fn next_player_default(tourn: Tournament) {
    let _ = black_box(
        black_box(&tourn)
            .matchmaker()
            .next_player(NextPlayerMode::Default),
    );
}

#[library_benchmark]
#[bench::least_games(args = [(40, 200)], setup = setup_tournament)]
fn next_player_least_games(tourn: Tournament) {
    let _ = black_box(
        black_box(&tourn)
            .matchmaker()
            .next_player(NextPlayerMode::LeastGames),
    );
}

#[library_benchmark]
#[bench::longest_break(args = [(40, 200)], setup = setup_tournament)]
fn next_player_longest_break(tourn: Tournament) {
    let _ = black_box(
        black_box(&tourn)
            .matchmaker()
            .next_player(NextPlayerMode::LongestBreak),
    );
}

#[library_benchmark]
#[bench::custom_pool(args = [(40, 200)], setup = setup_pool)]
fn next_from_pool((tourn, pool): (Tournament, Vec<PlayerId>)) {
    let _ = black_box(
        black_box(&tourn)
            .matchmaker()
            .next_from_pool(NextPlayerMode::Default, black_box(&pool)),
    );
}

#[library_benchmark]
#[bench::four_players(args = [(40, 200)], setup = setup_four_players)]
fn create_match_manual((tourn, ids): (Tournament, [PlayerId; 4])) {
    let _ = black_box(tourn.create_match(black_box(ids)).expect("create manual match"));
}

#[library_benchmark]
#[bench::record(args = [(40, 200)], setup = setup_record_entry)]
fn record_entry((mut tourn, entry): (Tournament, GameEntry)) {
    tourn.record_entry(black_box(entry)).expect("record entry");
    black_box(&tourn);
}

#[library_benchmark]
#[bench::reload(args = [(40, 200)], setup = setup_tournament)]
fn reload_tournament(mut tourn: Tournament) {
    tourn.reload().expect("reload");
    black_box(&tourn);
}

#[library_benchmark]
#[bench::identities(args = [(40, 200)], setup = setup_tournament)]
fn aggregated_identity_stats(tourn: Tournament) {
    let _ = black_box(tourn.analytics().aggregated_identity_stats());
}

#[library_benchmark]
#[bench::colors(args = [(40, 200)], setup = setup_tournament)]
fn aggregated_color_stats(tourn: Tournament) {
    let _ = black_box(tourn.analytics().aggregated_color_stats());
}

#[library_benchmark]
#[bench::vs_player(args = [(40, 200)], setup = setup_matchmaker)]
fn player_vs_player_performance((tourn, target): (Tournament, PlayerId)) {
    let _ = black_box(
        tourn
            .analytics()
            .player_vs_player_performance(black_box(target))
            .expect("pvp")
            .count(),
    );
}

#[library_benchmark]
#[bench::id_vs_id(args = [(40, 200)], setup = setup_tournament)]
fn identity_vs_identity_performance(tourn: Tournament) {
    let _ = black_box(
        tourn
            .analytics()
            .identity_vs_identity_performance(black_box(ColorIdentity::IZZET)),
    );
}

#[library_benchmark]
#[bench::color_vs_color(args = [(40, 200)], setup = setup_tournament)]
fn color_vs_color_performance(tourn: Tournament) {
    let _ = black_box(
        tourn
            .analytics()
            .color_vs_color_performance(black_box(MtgColor::Blue)),
    );
}

#[library_benchmark]
#[bench::ron(args = [(40, 200)], setup = setup_tournament)]
fn serialize_ron(tourn: Tournament) {
    let _ = black_box(ron::to_string(black_box(&tourn)).expect("serialize ron"));
}

#[library_benchmark]
#[bench::ron(args = [(40, 200)], setup = setup_serialized_ron)]
fn deserialize_ron(raw: String) {
    let _ = black_box(ron::from_str::<Tournament>(black_box(&raw)).expect("deserialize ron"));
}

library_benchmark_group!(
    name = matchmaking,
    benchmarks = [create_match, create_match_filtered]
);
library_benchmark_group!(
    name = next_player,
    benchmarks = [
        next_player_default,
        next_player_least_games,
        next_player_longest_break,
        next_from_pool
    ]
);
library_benchmark_group!(
    name = matches,
    benchmarks = [create_match_manual, record_entry, reload_tournament]
);
library_benchmark_group!(
    name = analytics,
    benchmarks = [
        aggregated_identity_stats,
        aggregated_color_stats,
        player_vs_player_performance,
        identity_vs_identity_performance,
        color_vs_color_performance
    ]
);
library_benchmark_group!(
    name = serialization,
    benchmarks = [serialize_ron, deserialize_ron]
);

main!(
    library_benchmark_groups = matchmaking,
    next_player,
    matches,
    analytics,
    serialization
);
