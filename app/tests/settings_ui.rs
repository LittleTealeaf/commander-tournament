use std::sync::Mutex;

use commander_tournament::{
    Component, Model, Signal,
    models::{
        file::FileModelMsg,
        tournament::{TournamentMessage, TournamentModel},
    },
    screens::settings::{SettingsMsg, SettingsOut, SettingsState},
};
use commander_tournament_core::{config::matchmaker::MatchmakerConfig, tournament::Tournament};
use iced_test::{
    Simulator,
    core::{Settings, Size},
};

/// `iced_test::Simulator` initializes shared renderer state that is not safe to
/// instantiate concurrently across test threads.
static SIMULATOR_LOCK: Mutex<()> = Mutex::new(());

const SUB_OPTION_LABEL: &str = "Prioritize seat imbalance (most uneven seat history picks first)";

fn setup_tournament_model() -> anyhow::Result<TournamentModel> {
    let mut model = TournamentModel::default();
    model.update(
        TournamentMessage::File(FileModelMsg::OpenNew(Box::new(Tournament::new()))),
        (),
    )?;
    Ok(model)
}

fn find_saved_matchmaker_config(signal: &Signal<SettingsMsg, SettingsOut>) -> Option<&MatchmakerConfig> {
    match signal {
        Signal::Out(SettingsOut::SaveMatchmakerConfig(cfg)) => Some(cfg),
        Signal::Batch(items) | Signal::Sequence(items) => items.iter().find_map(find_saved_matchmaker_config),
        Signal::OnError(inner, _) => find_saved_matchmaker_config(inner),
        Signal::Message(_) | Signal::Out(_) | Signal::Task(_) | Signal::Done => None,
    }
}

#[test]
fn prioritize_seat_imbalance_saves_and_resets_defaults() -> anyhow::Result<()> {
    let model = setup_tournament_model()?;
    let mut state = SettingsState::default();

    state.update(SettingsMsg::PrioritizeSeatImbalanceToggled(false), &model)?;
    let save_signal = state.update(SettingsMsg::SaveMatchmakerConfig, &model)?;
    let saved_cfg = find_saved_matchmaker_config(&save_signal)
        .ok_or_else(|| anyhow::anyhow!("SaveMatchmakerConfig should emit SettingsOut::SaveMatchmakerConfig"))?
        .clone();

    assert!(
        saved_cfg.reorder_players,
        "toggling prioritize_seat_imbalance off should leave reorder_players enabled"
    );
    assert!(
        !saved_cfg.prioritize_seat_imbalance,
        "saving draft should persist prioritize_seat_imbalance = false"
    );

    state.update(SettingsMsg::ResetMatchmakerDefaults, &model)?;
    let reset_signal = state.update(SettingsMsg::SaveMatchmakerConfig, &model)?;
    let reset_cfg = find_saved_matchmaker_config(&reset_signal)
        .ok_or_else(|| {
            anyhow::anyhow!("SaveMatchmakerConfig after reset should emit SettingsOut::SaveMatchmakerConfig")
        })?
        .clone();

    assert_eq!(
        reset_cfg.prioritize_seat_imbalance,
        MatchmakerConfig::default().prioritize_seat_imbalance,
        "ResetMatchmakerDefaults should restore default prioritize_seat_imbalance value"
    );

    Ok(())
}

#[test]
fn prioritize_seat_imbalance_sub_option_disables_when_reorder_is_off() -> anyhow::Result<()> {
    let _guard = SIMULATOR_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    let model = setup_tournament_model()?;
    let mut state = SettingsState::default();
    let viewport = Size::new(1024.0, 1200.0);

    {
        let mut ui = Simulator::with_size(Settings::default(), viewport, state.view(&model));
        assert!(
            ui.find(SUB_OPTION_LABEL).is_ok(),
            "sub-option checkbox should be rendered when reorder_players is enabled"
        );
        ui.click(SUB_OPTION_LABEL)
            .map_err(|err| anyhow::anyhow!("clicking enabled sub-option failed: {err:?}"))?;
        let messages: Vec<SettingsMsg> = ui.into_messages().collect();
        assert!(
            messages
                .iter()
                .any(|msg| matches!(msg, SettingsMsg::PrioritizeSeatImbalanceToggled(false))),
            "clicking enabled sub-option should emit PrioritizeSeatImbalanceToggled(false)"
        );
    }

    state.update(SettingsMsg::ReorderPlayersToggled(false), &model)?;

    {
        let mut ui = Simulator::with_size(Settings::default(), viewport, state.view(&model));
        assert!(
            ui.find(SUB_OPTION_LABEL).is_ok(),
            "sub-option checkbox should remain visible when reorder_players is disabled"
        );
        ui.click(SUB_OPTION_LABEL)
            .map_err(|err| anyhow::anyhow!("clicking disabled sub-option bounds failed: {err:?}"))?;
        let messages: Vec<SettingsMsg> = ui.into_messages().collect();
        assert!(
            !messages
                .iter()
                .any(|msg| matches!(msg, SettingsMsg::PrioritizeSeatImbalanceToggled(_))),
            "clicking disabled sub-option should not emit PrioritizeSeatImbalanceToggled"
        );
    }

    Ok(())
}
