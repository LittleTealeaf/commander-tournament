use std::path::{Path, PathBuf};

use commander_tournament_core::{
    config::{game::GameConfig, matchmaker::MatchmakerConfig},
    game::record::GameRecord,
    player::{PlayerId, info::PlayerInfo},
    tournament::Tournament,
};
use thiserror::Error;

use crate::services::system::{load_from_file_sync, save_file_sync};

#[derive(Error, Debug)]
#[error("Tournament File is not Opened")]
pub struct NoFileOpened;

#[derive(Debug, Default)]
enum FileSlot {
    #[default]
    Closed,
    Opened {
        data: Box<Tournament>,
        path: Option<PathBuf>,
    },
}

#[derive(Debug, Default)]
pub struct TournamentModel {
    file: FileSlot,
    modified: bool,
}

impl TournamentModel {
    #[must_use]
    pub const fn modified(&self) -> bool {
        self.modified
    }

    #[must_use]
    pub const fn tournament(&self) -> Option<&Tournament> {
        match &self.file {
            FileSlot::Opened { data, .. } => Some(data),
            FileSlot::Closed => None,
        }
    }

    pub fn require_tournament(&self) -> Result<&Tournament, NoFileOpened> {
        self.tournament().ok_or(NoFileOpened)
    }

    const fn mut_tournament(&mut self) -> Result<&mut Tournament, NoFileOpened> {
        match &mut self.file {
            FileSlot::Opened { data, .. } => Ok(data),
            FileSlot::Closed => Err(NoFileOpened),
        }
    }

    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.tournament().is_some()
    }

    #[must_use]
    pub fn save_path(&self) -> Option<&Path> {
        match &self.file {
            FileSlot::Opened { path, .. } => path.as_deref(),
            FileSlot::Closed => None,
        }
    }

    pub fn create_new(&mut self) {
        self.file = FileSlot::Opened {
            data: Box::new(Tournament::new()),
            path: None,
        };
        self.modified = false;
    }

    pub fn open_loaded(&mut self, data: Tournament, path: Option<PathBuf>) {
        self.file = FileSlot::Opened {
            data: Box::new(data),
            path,
        };
        self.modified = false;
    }

    pub fn open_from_path(&mut self, path: PathBuf) -> anyhow::Result<()> {
        let data: Tournament = load_from_file_sync(&path)?;
        self.file = FileSlot::Opened {
            data: Box::new(data),
            path: Some(path),
        };
        self.modified = false;
        Ok(())
    }

    pub fn save(&mut self) -> anyhow::Result<Option<PathBuf>> {
        let Some(path) = self.save_path().map(Path::to_path_buf) else {
            return Ok(None);
        };
        self.save_to_path(path.clone())?;
        Ok(Some(path))
    }

    pub fn save_to_path(&mut self, path: PathBuf) -> anyhow::Result<()> {
        let FileSlot::Opened {
            data,
            path: stored_path,
        } = &self.file
        else {
            return Err(NoFileOpened.into());
        };
        save_file_sync(data.as_ref(), &path)?;
        let saved_data = data.clone();
        let _ = stored_path;
        self.file = FileSlot::Opened {
            data: saved_data,
            path: Some(path),
        };
        self.modified = false;
        Ok(())
    }

    pub fn close(&mut self) {
        self.file = FileSlot::Closed;
        self.modified = false;
    }

    pub fn register_player(&mut self, player_info: PlayerInfo) -> anyhow::Result<PlayerId> {
        let id = self.mut_tournament()?.register_player(player_info)?;
        self.modified = true;
        Ok(id)
    }

    pub fn set_player_info(&mut self, player_id: PlayerId, player_info: PlayerInfo) -> anyhow::Result<()> {
        self.mut_tournament()?.set_player_info(player_id, player_info)?;
        self.modified = true;
        Ok(())
    }

    pub fn unregister_player(&mut self, player_id: PlayerId) -> anyhow::Result<()> {
        self.mut_tournament()?.unregister_player(player_id)?;
        self.modified = true;
        Ok(())
    }

    pub fn merge_player(&mut self, target: PlayerId, other: PlayerId) -> anyhow::Result<()> {
        self.mut_tournament()?.merge_player(target, other)?;
        self.modified = true;
        Ok(())
    }

    pub fn record_game(&mut self, game_record: GameRecord) -> anyhow::Result<()> {
        self.mut_tournament()?.record_game(game_record)?;
        self.modified = true;
        Ok(())
    }

    pub fn delete_game(&mut self, gid: usize) -> anyhow::Result<()> {
        self.mut_tournament()?.delete_game(gid)?;
        self.modified = true;
        Ok(())
    }

    pub fn set_game_config(&mut self, game_config: GameConfig) -> anyhow::Result<()> {
        self.mut_tournament()?.set_game_config(game_config)?;
        self.modified = true;
        Ok(())
    }

    pub fn set_matchmaker_config(&mut self, matchmaker_config: MatchmakerConfig) -> anyhow::Result<()> {
        self.mut_tournament()?.set_matchmaker_config(matchmaker_config);
        self.modified = true;
        Ok(())
    }

    pub fn reload(&mut self) -> anyhow::Result<()> {
        self.mut_tournament()?.reload()?;
        Ok(())
    }

    pub fn merge_tournament(&mut self, other: &Tournament, prepend: bool) -> anyhow::Result<()> {
        if prepend {
            let current = self.mut_tournament()?;
            let mut combined = Tournament::new();
            combined.set_game_config(current.game_config().clone())?;
            combined.set_matchmaker_config(current.matchmaker_config().clone());
            combined.merge(other)?;
            combined.merge(current)?;
            *current = combined;
        } else {
            self.mut_tournament()?.merge(other)?;
        }
        self.modified = true;
        Ok(())
    }
}
