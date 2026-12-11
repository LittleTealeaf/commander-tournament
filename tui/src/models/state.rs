use std::path::PathBuf;

use backwards_compat::backwards_compat;

use crate::services::system::{load_from_file_sync, project_dir, save_file_sync};

fn get_state_path() -> Option<PathBuf> {
    let project = project_dir()?;
    let filename = if cfg!(feature = "serde_json") {
        "app-state.json"
    } else {
        "app-state.ron"
    };
    Some(
        project
            .state_dir()
            .unwrap_or_else(|| project.data_dir())
            .to_path_buf()
            .join(filename),
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppState {
    save_path: PathBuf,
    data: AppStatePayload,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[backwards_compat(
    tag = "ver",
    versions(
        _ | 1: Self,
    )
)]
struct AppStatePayload {
    last_opened: Option<PathBuf>,
}

impl AppState {
    pub fn load() -> anyhow::Result<Self> {
        let path = {
            #[cfg(feature = "dev")]
            {
                tempfile::NamedTempFile::with_suffix(".ron")?.path().to_path_buf()
            }
            #[cfg(not(feature = "dev"))]
            {
                get_state_path().ok_or_else(|| anyhow::anyhow!("Could not find app config path"))?
            }
        };
        Ok(Self::load_from_path_or_default(path))
    }

    pub fn load_from_path(path: PathBuf) -> anyhow::Result<Self> {
        Ok(Self {
            data: load_from_file_sync(&path)?,
            save_path: path,
        })
    }

    #[must_use]
    pub fn load_from_path_or_default(path: PathBuf) -> Self {
        Self::load_from_path(path.clone()).unwrap_or(Self {
            save_path: path,
            data: AppStatePayload { last_opened: None },
        })
    }

    pub fn save(&self) -> anyhow::Result<()> {
        save_file_sync(&self.data, &self.save_path)
    }

    #[must_use]
    pub const fn last_opened(&self) -> Option<&PathBuf> {
        self.data.last_opened.as_ref()
    }

    pub fn set_last_opened(&mut self, last_opened: PathBuf) {
        self.data.last_opened = Some(last_opened);
    }

    pub fn clear_last_opened(&mut self) {
        self.data.last_opened = None;
    }

    #[cfg(feature = "dev")]
    #[must_use]
    pub const fn settings_loc(&self) -> &PathBuf {
        &self.save_path
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn testing_uses_non_system_config_path() {
        let system_path = get_state_path().expect("system state path should resolve");
        let settings = AppState::load().expect("dev app state should load");
        assert_ne!(
            system_path, settings.save_path,
            "dev feature must not write to user system state directory"
        );
    }

    #[test]
    fn state_path_exists() {
        assert!(
            get_state_path().is_some(),
            "project state path should resolve on host platform"
        );
    }
}
