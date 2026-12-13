use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::anyhow;
use directories::{ProjectDirs, UserDirs};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

const QUALIFIER: &str = "io.github.littletealeaf";
const ORGANIZATION: &str = "LittleTealeaf";
const APPLICATION: &str = "commander-tournament";

#[must_use]
pub fn project_dir() -> Option<ProjectDirs> {
    ProjectDirs::from(QUALIFIER, ORGANIZATION, APPLICATION)
}

#[must_use]
pub fn accepted_file_types() -> Vec<&'static str> {
    vec![
        "ron",
        #[cfg(feature = "serde_json")]
        "json",
        #[cfg(feature = "serde_toml")]
        "toml",
    ]
}

#[must_use]
pub fn is_accepted_extension(ext: &str) -> bool {
    accepted_file_types()
        .into_iter()
        .any(|accepted| accepted.eq_ignore_ascii_case(ext))
}

#[must_use]
pub fn get_extension(path: &Path) -> Option<&str> {
    path.extension()?.to_str()
}

pub fn require_extension(path: &Path) -> anyhow::Result<&str> {
    get_extension(path).ok_or_else(|| {
        anyhow!(
            "Invalid File Extension for path: {}",
            path.to_path_buf().to_string_lossy()
        )
    })
}

pub fn deserialize_by_extension<'a, T>(data: &'a str, extension: &str) -> anyhow::Result<T>
where
    T: Deserialize<'a>,
{
    Ok(match extension {
        "ron" => ron::from_str(data)?,
        #[cfg(feature = "serde_json")]
        "json" => serde_json::from_str(data)?,
        #[cfg(feature = "serde_toml")]
        "toml" => toml::from_str(data)?,
        ext => {
            return Err(anyhow!("File type not supported: {ext}"));
        }
    })
}

pub fn serialize_by_extension<T>(data: &T, extension: &str) -> anyhow::Result<String>
where
    T: Serialize,
{
    Ok(match extension {
        "ron" => ron::to_string(data)?,
        #[cfg(feature = "serde_json")]
        "json" => serde_json::to_string(data)?,
        #[cfg(feature = "serde_toml")]
        "toml" => toml::to_string(data)?,
        ext => {
            return Err(anyhow!("File type not supported: {ext}"));
        }
    })
}

pub fn load_from_file_sync<T>(path: &Path) -> anyhow::Result<T>
where
    T: DeserializeOwned,
{
    let extension = require_extension(path)?;
    let data = fs::read_to_string(path)?;
    deserialize_by_extension(&data, extension)
}

pub fn save_file_sync<T>(data: &T, path: &Path) -> anyhow::Result<()>
where
    T: Serialize,
{
    let extension = require_extension(path)?;
    let serialized = serialize_by_extension(data, extension)?;
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, serialized.as_bytes())?;
    Ok(())
}

pub fn open_link(link: &str) -> anyhow::Result<()> {
    opener::open(link)?;
    Ok(())
}

#[must_use]
pub fn default_browse_dir(current_path: Option<&Path>) -> PathBuf {
    current_path
        .and_then(|path| path.parent().map(Path::to_path_buf))
        .filter(|dir| dir.is_dir())
        .or_else(|| UserDirs::new()?.document_dir().map(Path::to_path_buf))
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
}
