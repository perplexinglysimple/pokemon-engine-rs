use std::path::{Path, PathBuf};

use reqwest::blocking::Client;
use thiserror::Error;

use rp_core::{Generation, MechanicsFlavor, VersionGroup, VersionGroupError};

use crate::loader::{
    save_snapshot_dir, save_snapshot_file, DexSnapshotDocument, SnapshotLoadError,
};

mod api;
mod normalize;
#[cfg(test)]
mod tests;

pub const POKEAPI_BASE_URL: &str = "https://pokeapi.co/api/v2";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PokeApiImportConfig {
    pub base_url: String,
    pub generation: Generation,
    pub version_group: VersionGroup,
    pub mechanics_flavor: MechanicsFlavor,
    pub dataset_key: String,
    pub pokemon: Vec<String>,
    pub moves: Vec<String>,
    pub abilities: Vec<String>,
    pub items: Vec<String>,
    pub fetched_at: String,
    pub upstream_revision: Option<String>,
    pub request_retries: usize,
    pub retry_backoff_ms: u64,
    pub source_cache_dir: Option<PathBuf>,
}

impl PokeApiImportConfig {
    pub fn new(
        generation: Generation,
        version_group_key: impl Into<String>,
        mechanics_flavor: MechanicsFlavor,
    ) -> Self {
        Self::try_new(generation, version_group_key, mechanics_flavor)
            .expect("unsupported generation/version-group pair")
    }

    pub fn try_new(
        generation: Generation,
        version_group_key: impl Into<String>,
        mechanics_flavor: MechanicsFlavor,
    ) -> Result<Self, ImportError> {
        let version_group = VersionGroup::supported(generation, version_group_key.into())?;
        Ok(Self {
            base_url: String::from(POKEAPI_BASE_URL),
            generation,
            dataset_key: format!("gen{}-{}", generation_number(generation), version_group.key),
            version_group,
            mechanics_flavor,
            pokemon: Vec::new(),
            moves: Vec::new(),
            abilities: Vec::new(),
            items: Vec::new(),
            fetched_at: String::new(),
            upstream_revision: None,
            request_retries: 2,
            retry_backoff_ms: 200,
            source_cache_dir: None,
        })
    }
}

#[derive(Debug, Error)]
pub enum ImportError {
    #[error("import configuration is missing fetched_at")]
    MissingFetchedAt,
    #[error("import configuration dataset_key must not be empty")]
    MissingDatasetKey,
    #[error(transparent)]
    VersionGroup(#[from] VersionGroupError),
    #[error("pokeapi request failed for {url} after {attempts} attempt(s): {source}")]
    Request {
        url: String,
        attempts: usize,
        #[source]
        source: reqwest::Error,
    },
    #[error("pokeapi request returned unsuccessful status {status} for {url} after {attempts} attempt(s)")]
    HttpStatus {
        url: String,
        status: reqwest::StatusCode,
        attempts: usize,
    },
    #[error("failed to read cached pokeapi response at {path}: {source}")]
    ReadCache {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to write cached pokeapi response at {path}: {source}")]
    WriteCache {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to parse pokeapi response from {url}: {source}")]
    ParseResponse {
        url: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("generation endpoint does not include version group {version_group}")]
    MissingVersionGroup { version_group: String },
    #[error("pokemon {pokemon} belongs to generation {found:?}, expected {expected:?}")]
    PokemonGenerationMismatch {
        pokemon: String,
        found: Generation,
        expected: Generation,
    },
    #[error("unsupported pokeapi generation {name}")]
    UnsupportedGeneration { name: String },
    #[error("unsupported pokeapi type {name}")]
    UnsupportedType { name: String },
    #[error("could not parse numeric id from pokeapi resource url {url}")]
    InvalidResourceUrl { url: String },
    #[error(transparent)]
    Snapshot(#[from] SnapshotLoadError),
}

pub fn import_pokeapi_snapshot(
    config: &PokeApiImportConfig,
) -> Result<DexSnapshotDocument, ImportError> {
    validate_config(config)?;
    normalize::import_pokeapi_snapshot(&Client::new(), config)
}

pub fn import_pokeapi_generation_snapshot(
    config: &PokeApiImportConfig,
) -> Result<DexSnapshotDocument, ImportError> {
    validate_config(config)?;
    normalize::import_pokeapi_generation_snapshot(&Client::new(), config)
}

pub fn import_pokeapi_snapshot_to_file(
    config: &PokeApiImportConfig,
    path: impl AsRef<Path>,
) -> Result<DexSnapshotDocument, ImportError> {
    let document = import_pokeapi_snapshot(config)?;
    save_snapshot_file(path, &document)?;
    Ok(document)
}

pub fn import_pokeapi_snapshot_to_dir(
    config: &PokeApiImportConfig,
    path: impl AsRef<Path>,
) -> Result<DexSnapshotDocument, ImportError> {
    let document = import_pokeapi_snapshot(config)?;
    save_snapshot_dir(path, &document)?;
    Ok(document)
}

pub fn import_pokeapi_generation_snapshot_to_file(
    config: &PokeApiImportConfig,
    path: impl AsRef<Path>,
) -> Result<DexSnapshotDocument, ImportError> {
    let document = import_pokeapi_generation_snapshot(config)?;
    save_snapshot_file(path, &document)?;
    Ok(document)
}

pub fn import_pokeapi_generation_snapshot_to_dir(
    config: &PokeApiImportConfig,
    path: impl AsRef<Path>,
) -> Result<DexSnapshotDocument, ImportError> {
    let document = import_pokeapi_generation_snapshot(config)?;
    save_snapshot_dir(path, &document)?;
    Ok(document)
}

fn validate_config(config: &PokeApiImportConfig) -> Result<(), ImportError> {
    if config.fetched_at.is_empty() {
        return Err(ImportError::MissingFetchedAt);
    }
    if config.dataset_key.is_empty() {
        return Err(ImportError::MissingDatasetKey);
    }
    Ok(())
}

fn generation_number(generation: Generation) -> u8 {
    match generation {
        Generation::Gen1 => 1,
        Generation::Gen2 => 2,
        Generation::Gen3 => 3,
        Generation::Gen4 => 4,
        Generation::Gen5 => 5,
        Generation::Gen6 => 6,
        Generation::Gen7 => 7,
        Generation::Gen8 => 8,
        Generation::Gen9 => 9,
    }
}

#[cfg(test)]
use normalize::import_pokemon_species_varieties;
