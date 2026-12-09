//! Reading the files the actors are loaded from: every error names the file it is about.

use std::path::Path;

use super::rig::LoadError;

/// An error about the file at `path`.
pub fn at(path: &Path, why: impl std::fmt::Display) -> LoadError {
    LoadError::Broken(format!("{}: {why}", path.display()))
}

pub fn bytes(path: &Path) -> Result<Vec<u8>, LoadError> {
    std::fs::read(path).map_err(|error| at(path, error))
}

pub fn text(path: &Path) -> Result<String, LoadError> {
    std::fs::read_to_string(path).map_err(|error| at(path, error))
}

/// `text`, read from `path`, as JSON.
pub fn json<'t, T: serde::Deserialize<'t>>(path: &Path, text: &'t str) -> Result<T, LoadError> {
    serde_json::from_str(text).map_err(|error| at(path, error))
}
