//! OS-native app data paths and JSON load/save.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use directories::ProjectDirs;
use serde::{Serialize, de::DeserializeOwned};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("no home directory to store data in")]
    NoHome,
    #[error("{path}: {source}")]
    Io { path: PathBuf, source: io::Error },
    #[error("{path}: {source}")]
    Json { path: PathBuf, source: serde_json::Error },
}

fn dirs() -> Result<ProjectDirs, StorageError> {
    ProjectDirs::from("", "", "aimsaim").ok_or(StorageError::NoHome)
}

pub fn config_file(name: &str) -> Result<PathBuf, StorageError> {
    Ok(dirs()?.config_dir().join(name))
}

pub fn data_file(name: &str) -> Result<PathBuf, StorageError> {
    Ok(dirs()?.data_dir().join(name))
}

/// Missing file → `Ok(None)`; anything else unreadable is an error.
pub fn load_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, StorageError> {
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(source) => return Err(StorageError::Io { path: path.into(), source }),
    };
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|source| StorageError::Json { path: path.into(), source })
}

/// Writes through a temp file so a crash never leaves a half-written file.
pub fn save_json<T: Serialize>(path: &Path, value: &T) -> Result<(), StorageError> {
    let io_err = |source| StorageError::Io { path: path.into(), source };
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(io_err)?;
    }
    let json = serde_json::to_string_pretty(value)
        .map_err(|source| StorageError::Json { path: path.into(), source })?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json).map_err(io_err)?;
    fs::rename(&tmp, path).map_err(io_err)
}
