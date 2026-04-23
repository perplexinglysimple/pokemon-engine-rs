use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use reqwest::blocking::Client;
use rp_core::VersionGroup;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::dex::{
    AbilityData, ItemData, LearnsetEntry, MoveData, PokemonData, PokemonFormData, Type, TypeMatchup,
};
use crate::snapshot::{DexSnapshot, DexSnapshotMeta, CURRENT_SNAPSHOT_SCHEMA_VERSION};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DexSnapshotDocument {
    pub meta: DexSnapshotMeta,
    pub snapshot: DexSnapshot,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct DexSnapshotDirectoryData {
    pokemon: Vec<PokemonData>,
    moves: Vec<MoveData>,
    #[serde(default)]
    abilities: Vec<AbilityData>,
    #[serde(default)]
    items: Vec<ItemData>,
    #[serde(default)]
    learnsets: Vec<LearnsetEntry>,
    #[serde(default)]
    forms: Vec<PokemonFormData>,
    #[serde(default)]
    type_chart: Vec<TypeMatchup>,
}

#[derive(Debug, Error)]
pub enum SnapshotLoadError {
    #[error("failed to fetch snapshot URL {url}: {source}")]
    FetchUrl {
        url: String,
        #[source]
        source: reqwest::Error,
    },
    #[error("remote snapshot URL returned unsuccessful status {status} for {url}")]
    HttpStatus {
        url: String,
        status: reqwest::StatusCode,
    },
    #[error("failed to read snapshot file at {path}: {source}")]
    ReadFile {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to parse snapshot JSON from {path}: {source}")]
    ParseFile {
        path: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("snapshot directory is missing required file {path}")]
    MissingFile { path: String },
    #[error("failed to create snapshot directory at {path}: {source}")]
    CreateDirectory {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to write snapshot file at {path}: {source}")]
    WriteFile {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("snapshot validation failed: {0}")]
    Validation(#[from] SnapshotValidationError),
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SnapshotValidationError {
    #[error("unsupported snapshot schema version {found}; expected {expected}")]
    UnsupportedSchemaVersion { found: u32, expected: u32 },
    #[error("snapshot dataset key must not be empty")]
    EmptyDatasetKey,
    #[error("snapshot metadata must include at least one revision")]
    MissingRevision,
    #[error("snapshot contains duplicate pokemon id {id}")]
    DuplicatePokemonId { id: u32 },
    #[error("snapshot contains duplicate move id {id}")]
    DuplicateMoveId { id: u32 },
    #[error("pokemon id {id} uses generation {pokemon_generation:?} but version group uses generation {version_group_generation:?}")]
    PokemonVersionGroupGenerationMismatch {
        id: u32,
        pokemon_generation: rp_core::Generation,
        version_group_generation: rp_core::Generation,
    },
    #[error("move id {id} uses generation {move_generation:?} but version group uses generation {version_group_generation:?}")]
    MoveVersionGroupGenerationMismatch {
        id: u32,
        move_generation: rp_core::Generation,
        version_group_generation: rp_core::Generation,
    },
    #[error("snapshot uses unsupported version group {key} for generation {generation:?}")]
    UnsupportedVersionGroup {
        generation: rp_core::Generation,
        key: String,
    },
}

pub fn load_snapshot_file(
    path: impl AsRef<Path>,
) -> Result<DexSnapshotDocument, SnapshotLoadError> {
    let path = path.as_ref();
    let file = File::open(path).map_err(|source| SnapshotLoadError::ReadFile {
        path: path.display().to_string(),
        source,
    })?;
    let reader = BufReader::new(file);
    let document =
        serde_json::from_reader(reader).map_err(|source| SnapshotLoadError::ParseFile {
            path: path.display().to_string(),
            source,
        })?;
    validate_snapshot_document(&document)?;
    Ok(document)
}

pub fn load_snapshot_dir(path: impl AsRef<Path>) -> Result<DexSnapshotDocument, SnapshotLoadError> {
    let path = path.as_ref();
    let meta_path = path.join("meta.json");
    let pokemon_path = path.join("pokemon.json");
    let moves_path = path.join("moves.json");
    let abilities_path = path.join("abilities.json");
    let items_path = path.join("items.json");
    let learnsets_path = path.join("learnsets.json");
    let forms_path = path.join("forms.json");
    let type_chart_path = path.join("type_chart.json");

    let meta: DexSnapshotMeta = load_json_file(&meta_path)?;
    let pokemon: Vec<PokemonData> = load_json_file(&pokemon_path)?;
    let moves: Vec<MoveData> = load_json_file(&moves_path)?;
    let abilities: Vec<AbilityData> = load_json_file(&abilities_path)?;
    let items: Vec<ItemData> = load_json_file(&items_path)?;
    let learnsets: Vec<LearnsetEntry> = load_json_file(&learnsets_path)?;
    let forms: Vec<PokemonFormData> = load_json_file(&forms_path)?;
    let type_chart: Vec<TypeMatchup> = load_json_file(&type_chart_path)?;

    let mut document = DexSnapshotDocument {
        meta,
        snapshot: DexSnapshotDirectoryData {
            pokemon,
            moves,
            abilities,
            items,
            learnsets,
            forms,
            type_chart,
        }
        .into(),
    };
    sort_snapshot(&mut document.snapshot);
    validate_snapshot_document(&document)?;
    Ok(document)
}

pub fn fetch_snapshot_file(url: &str) -> Result<DexSnapshotDocument, SnapshotLoadError> {
    let document: DexSnapshotDocument = fetch_json_url(url)?;
    validate_snapshot_document(&document)?;
    Ok(document)
}

pub fn refresh_snapshot_cache_dir(
    base_url: &str,
    cache_dir: impl AsRef<Path>,
) -> Result<DexSnapshotDocument, SnapshotLoadError> {
    let cache_dir = cache_dir.as_ref();
    std::fs::create_dir_all(cache_dir).map_err(|source| SnapshotLoadError::CreateDirectory {
        path: cache_dir.display().to_string(),
        source,
    })?;

    let meta: DexSnapshotMeta = fetch_json_url(&join_url(base_url, "meta.json"))?;
    let pokemon: Vec<PokemonData> = fetch_json_url(&join_url(base_url, "pokemon.json"))?;
    let moves: Vec<MoveData> = fetch_json_url(&join_url(base_url, "moves.json"))?;
    let abilities: Vec<AbilityData> = fetch_json_url(&join_url(base_url, "abilities.json"))?;
    let items: Vec<ItemData> = fetch_json_url(&join_url(base_url, "items.json"))?;
    let learnsets: Vec<LearnsetEntry> = fetch_json_url(&join_url(base_url, "learnsets.json"))?;
    let forms: Vec<PokemonFormData> = fetch_json_url(&join_url(base_url, "forms.json"))?;
    let type_chart: Vec<TypeMatchup> = fetch_json_url(&join_url(base_url, "type_chart.json"))?;

    write_json_file(&cache_dir.join("meta.json"), &meta)?;
    write_json_file(&cache_dir.join("pokemon.json"), &pokemon)?;
    write_json_file(&cache_dir.join("moves.json"), &moves)?;
    write_json_file(&cache_dir.join("abilities.json"), &abilities)?;
    write_json_file(&cache_dir.join("items.json"), &items)?;
    write_json_file(&cache_dir.join("learnsets.json"), &learnsets)?;
    write_json_file(&cache_dir.join("forms.json"), &forms)?;
    write_json_file(&cache_dir.join("type_chart.json"), &type_chart)?;

    load_snapshot_dir(cache_dir)
}

pub fn save_snapshot_file(
    path: impl AsRef<Path>,
    document: &DexSnapshotDocument,
) -> Result<(), SnapshotLoadError> {
    validate_snapshot_document(document)?;
    write_json_file(path.as_ref(), document)
}

pub fn save_snapshot_dir(
    path: impl AsRef<Path>,
    document: &DexSnapshotDocument,
) -> Result<(), SnapshotLoadError> {
    validate_snapshot_document(document)?;

    let path = path.as_ref();
    std::fs::create_dir_all(path).map_err(|source| SnapshotLoadError::CreateDirectory {
        path: path.display().to_string(),
        source,
    })?;

    write_json_file(&path.join("meta.json"), &document.meta)?;
    write_json_file(&path.join("pokemon.json"), &document.snapshot.pokemon)?;
    write_json_file(&path.join("moves.json"), &document.snapshot.moves)?;
    write_json_file(&path.join("abilities.json"), &document.snapshot.abilities)?;
    write_json_file(&path.join("items.json"), &document.snapshot.items)?;
    write_json_file(&path.join("learnsets.json"), &document.snapshot.learnsets)?;
    write_json_file(&path.join("forms.json"), &document.snapshot.forms)?;
    write_json_file(&path.join("type_chart.json"), &document.snapshot.type_chart)?;
    Ok(())
}

fn load_json_file<T>(path: &Path) -> Result<T, SnapshotLoadError>
where
    T: for<'de> Deserialize<'de>,
{
    let file = match File::open(path) {
        Ok(file) => file,
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => {
            return Err(SnapshotLoadError::MissingFile {
                path: path.display().to_string(),
            });
        }
        Err(source) => {
            return Err(SnapshotLoadError::ReadFile {
                path: path.display().to_string(),
                source,
            });
        }
    };

    let reader = BufReader::new(file);
    serde_json::from_reader(reader).map_err(|source| SnapshotLoadError::ParseFile {
        path: path.display().to_string(),
        source,
    })
}

fn fetch_json_url<T>(url: &str) -> Result<T, SnapshotLoadError>
where
    T: for<'de> Deserialize<'de>,
{
    let response = Client::new()
        .get(url)
        .send()
        .map_err(|source| SnapshotLoadError::FetchUrl {
            url: String::from(url),
            source,
        })?;

    let status = response.status();
    if !status.is_success() {
        return Err(SnapshotLoadError::HttpStatus {
            url: String::from(url),
            status,
        });
    }

    response
        .json()
        .map_err(|source| SnapshotLoadError::FetchUrl {
            url: String::from(url),
            source,
        })
}

fn write_json_file<T>(path: &Path, value: &T) -> Result<(), SnapshotLoadError>
where
    T: Serialize,
{
    let file = File::create(path).map_err(|source| SnapshotLoadError::WriteFile {
        path: path.display().to_string(),
        source,
    })?;

    serde_json::to_writer_pretty(file, value).map_err(|source| SnapshotLoadError::ParseFile {
        path: path.display().to_string(),
        source,
    })
}

fn join_url(base_url: &str, file_name: &str) -> String {
    format!("{}/{}", base_url.trim_end_matches('/'), file_name)
}

fn validate_snapshot_document(
    document: &DexSnapshotDocument,
) -> Result<(), SnapshotValidationError> {
    if document.meta.schema_version != CURRENT_SNAPSHOT_SCHEMA_VERSION {
        return Err(SnapshotValidationError::UnsupportedSchemaVersion {
            found: document.meta.schema_version,
            expected: CURRENT_SNAPSHOT_SCHEMA_VERSION,
        });
    }

    if document.meta.dataset_key.is_empty() {
        return Err(SnapshotValidationError::EmptyDatasetKey);
    }

    if document.meta.revisions.is_empty() {
        return Err(SnapshotValidationError::MissingRevision);
    }

    let mut pokemon_ids = std::collections::BTreeSet::new();
    for pokemon in &document.snapshot.pokemon {
        if !pokemon_ids.insert(pokemon.id.get()) {
            return Err(SnapshotValidationError::DuplicatePokemonId {
                id: pokemon.id.get(),
            });
        }

        if pokemon.generation != pokemon.version_group.generation {
            return Err(
                SnapshotValidationError::PokemonVersionGroupGenerationMismatch {
                    id: pokemon.id.get(),
                    pokemon_generation: pokemon.generation,
                    version_group_generation: pokemon.version_group.generation,
                },
            );
        }
        validate_version_group(&pokemon.version_group)?;
    }

    let mut move_ids = std::collections::BTreeSet::new();
    for move_data in &document.snapshot.moves {
        if !move_ids.insert(move_data.id.get()) {
            return Err(SnapshotValidationError::DuplicateMoveId {
                id: move_data.id.get(),
            });
        }

        if move_data.generation != move_data.version_group.generation {
            return Err(
                SnapshotValidationError::MoveVersionGroupGenerationMismatch {
                    id: move_data.id.get(),
                    move_generation: move_data.generation,
                    version_group_generation: move_data.version_group.generation,
                },
            );
        }
        validate_version_group(&move_data.version_group)?;
    }

    for item in &document.snapshot.items {
        validate_version_group(&item.version_group)?;
    }

    for learnset in &document.snapshot.learnsets {
        validate_version_group(&learnset.version_group)?;
    }

    Ok(())
}

fn validate_version_group(version_group: &VersionGroup) -> Result<(), SnapshotValidationError> {
    if version_group.is_supported() {
        return Ok(());
    }

    Err(SnapshotValidationError::UnsupportedVersionGroup {
        generation: version_group.generation,
        key: version_group.key.clone(),
    })
}

fn sort_snapshot(snapshot: &mut DexSnapshot) {
    snapshot.pokemon.sort_by_key(|pokemon| pokemon.id.get());
    snapshot.moves.sort_by_key(|move_data| move_data.id.get());
    snapshot.abilities.sort_by_key(|ability| ability.id.get());
    snapshot.items.sort_by_key(|item| item.id.get());
    snapshot.learnsets.sort_by_key(|entry| {
        (
            entry.pokemon_id.get(),
            entry.move_id.get(),
            entry.version_group.key.clone(),
            entry.learn_method_key.clone(),
            entry.level_learned_at,
        )
    });
    snapshot.forms.sort_by_key(|form| {
        (
            form.species_id.get(),
            form.pokemon_id.get(),
            form.name.clone(),
        )
    });
    snapshot.type_chart.sort_by_key(|entry| {
        (
            type_sort_key(entry.attacking_type),
            type_sort_key(entry.defending_type),
            entry.modifier_percent,
        )
    });
}

fn type_sort_key(value: Type) -> u8 {
    match value {
        Type::Normal => 0,
        Type::Fire => 1,
        Type::Water => 2,
        Type::Electric => 3,
        Type::Grass => 4,
        Type::Ice => 5,
        Type::Fighting => 6,
        Type::Poison => 7,
        Type::Ground => 8,
        Type::Flying => 9,
        Type::Psychic => 10,
        Type::Bug => 11,
        Type::Rock => 12,
        Type::Ghost => 13,
        Type::Dragon => 14,
        Type::Dark => 15,
        Type::Steel => 16,
        Type::Fairy => 17,
        Type::Stellar => 18,
    }
}

impl From<DexSnapshotDirectoryData> for DexSnapshot {
    fn from(value: DexSnapshotDirectoryData) -> Self {
        Self {
            pokemon: value.pokemon,
            moves: value.moves,
            abilities: value.abilities,
            items: value.items,
            learnsets: value.learnsets,
            forms: value.forms,
            type_chart: value.type_chart,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;
    use std::time::{SystemTime, UNIX_EPOCH};

    use rp_core::{Generation, MechanicsFlavor, VersionGroup};

    use super::{
        fetch_snapshot_file, load_snapshot_dir, load_snapshot_file, refresh_snapshot_cache_dir,
        DexSnapshotDocument, SnapshotLoadError,
    };
    use crate::dex::{
        AbilityData, ItemData, LearnsetEntry, MoveData, PokemonData, PokemonFormData, Type,
        TypeMatchup,
    };
    use crate::snapshot::{
        DataRevision, DexSnapshot, DexSnapshotMeta, CURRENT_SNAPSHOT_SCHEMA_VERSION,
    };
    use rp_core::{AbilityId, ItemId, MoveId, PokemonId, SpeciesId};

    #[test]
    fn loads_complete_snapshot_file() {
        let dir = create_temp_dir("snapshot-file");
        let path = dir.join("snapshot.json");
        let document = sample_document();
        fs::write(&path, serde_json::to_vec(&document).unwrap()).unwrap();

        let loaded = load_snapshot_file(&path).unwrap();

        assert_eq!(loaded, document);
    }

    #[test]
    fn loads_snapshot_directory_and_sorts_entries() {
        let dir = create_temp_dir("snapshot-dir");
        fs::write(
            dir.join("meta.json"),
            serde_json::to_vec(&sample_document().meta).unwrap(),
        )
        .unwrap();
        fs::write(
            dir.join("pokemon.json"),
            serde_json::to_vec(&vec![
                sample_pokemon(2, "Mew"),
                sample_pokemon(1, "Bulbasaur"),
            ])
            .unwrap(),
        )
        .unwrap();
        fs::write(
            dir.join("moves.json"),
            serde_json::to_vec(&vec![sample_move(2, "Tackle"), sample_move(1, "Pound")]).unwrap(),
        )
        .unwrap();
        fs::write(
            dir.join("abilities.json"),
            serde_json::to_vec(&vec![
                sample_ability(2, "Chlorophyll"),
                sample_ability(1, "Overgrow"),
            ])
            .unwrap(),
        )
        .unwrap();
        fs::write(
            dir.join("items.json"),
            serde_json::to_vec(&vec![sample_item(2, "Berry"), sample_item(1, "Potion")]).unwrap(),
        )
        .unwrap();
        fs::write(
            dir.join("learnsets.json"),
            serde_json::to_vec(&vec![
                sample_learnset_entry(2, 2),
                sample_learnset_entry(1, 1),
            ])
            .unwrap(),
        )
        .unwrap();
        fs::write(
            dir.join("forms.json"),
            serde_json::to_vec(&vec![
                sample_form(2, "ivysaur"),
                sample_form(1, "bulbasaur"),
            ])
            .unwrap(),
        )
        .unwrap();
        fs::write(
            dir.join("type_chart.json"),
            serde_json::to_vec(&vec![sample_type_matchup(200), sample_type_matchup(50)]).unwrap(),
        )
        .unwrap();

        let loaded = load_snapshot_dir(&dir).unwrap();

        assert_eq!(loaded.snapshot.pokemon[0].id.get(), 1);
        assert_eq!(loaded.snapshot.pokemon[1].id.get(), 2);
        assert_eq!(loaded.snapshot.moves[0].id.get(), 1);
        assert_eq!(loaded.snapshot.moves[1].id.get(), 2);
        assert_eq!(loaded.snapshot.learnsets[0].pokemon_id.get(), 1);
        assert_eq!(loaded.snapshot.forms[0].pokemon_id.get(), 1);
        assert_eq!(loaded.snapshot.type_chart[0].modifier_percent, 50);
    }

    #[test]
    fn rejects_generation_version_group_mismatch() {
        let dir = create_temp_dir("snapshot-mismatch");
        let mut document = sample_document();
        document.snapshot.pokemon[0].version_group =
            VersionGroup::new(Generation::Gen2, "gold-silver");
        let path = dir.join("snapshot.json");
        fs::write(&path, serde_json::to_vec(&document).unwrap()).unwrap();

        let error = load_snapshot_file(&path).unwrap_err();

        assert!(matches!(
            error,
            SnapshotLoadError::Validation(
                crate::loader::SnapshotValidationError::PokemonVersionGroupGenerationMismatch { .. }
            )
        ));
    }

    #[test]
    fn rejects_unsupported_version_group() {
        let dir = create_temp_dir("snapshot-unsupported-version-group");
        let mut document = sample_document();
        document.snapshot.pokemon[0].version_group = VersionGroup::new(Generation::Gen1, "crystal");
        let path = dir.join("snapshot.json");
        fs::write(&path, serde_json::to_vec(&document).unwrap()).unwrap();

        let error = load_snapshot_file(&path).unwrap_err();

        assert!(matches!(
            error,
            SnapshotLoadError::Validation(
                crate::loader::SnapshotValidationError::UnsupportedVersionGroup { .. }
            )
        ));
    }

    #[test]
    fn rejects_missing_required_directory_file() {
        let dir = create_temp_dir("snapshot-missing");
        fs::write(
            dir.join("meta.json"),
            serde_json::to_vec(&sample_document().meta).unwrap(),
        )
        .unwrap();
        fs::write(
            dir.join("pokemon.json"),
            serde_json::to_vec(&sample_document().snapshot.pokemon).unwrap(),
        )
        .unwrap();

        let error = load_snapshot_dir(&dir).unwrap_err();

        assert!(matches!(error, SnapshotLoadError::MissingFile { .. }));
    }

    #[test]
    fn rejects_unsupported_schema_version() {
        let dir = create_temp_dir("snapshot-schema-version");
        let mut document = sample_document();
        document.meta.schema_version = CURRENT_SNAPSHOT_SCHEMA_VERSION + 1;
        let path = dir.join("snapshot.json");
        fs::write(&path, serde_json::to_vec(&document).unwrap()).unwrap();

        let error = load_snapshot_file(&path).unwrap_err();

        assert!(matches!(
            error,
            SnapshotLoadError::Validation(
                crate::loader::SnapshotValidationError::UnsupportedSchemaVersion { .. }
            )
        ));
    }

    #[test]
    fn fetches_snapshot_file_from_http() {
        let document = sample_document();
        let body = serde_json::to_string(&document).unwrap();
        let server = spawn_http_server(vec![("/snapshot.json", body)]);

        let loaded = fetch_snapshot_file(&format!("{}/snapshot.json", server.base_url())).unwrap();

        assert_eq!(loaded, document);
        server.join();
    }

    #[test]
    fn refreshes_snapshot_cache_dir_from_http() {
        let document = sample_document();
        let server = spawn_http_server(vec![
            (
                "/snapshots/meta.json",
                serde_json::to_string(&document.meta).unwrap(),
            ),
            (
                "/snapshots/pokemon.json",
                serde_json::to_string(&vec![
                    sample_pokemon(2, "Mew"),
                    sample_pokemon(1, "Bulbasaur"),
                ])
                .unwrap(),
            ),
            (
                "/snapshots/moves.json",
                serde_json::to_string(&vec![sample_move(2, "Tackle"), sample_move(1, "Pound")])
                    .unwrap(),
            ),
            (
                "/snapshots/abilities.json",
                serde_json::to_string(&vec![
                    sample_ability(2, "Chlorophyll"),
                    sample_ability(1, "Overgrow"),
                ])
                .unwrap(),
            ),
            (
                "/snapshots/items.json",
                serde_json::to_string(&vec![sample_item(2, "Berry"), sample_item(1, "Potion")])
                    .unwrap(),
            ),
            (
                "/snapshots/learnsets.json",
                serde_json::to_string(&vec![
                    sample_learnset_entry(2, 2),
                    sample_learnset_entry(1, 1),
                ])
                .unwrap(),
            ),
            (
                "/snapshots/forms.json",
                serde_json::to_string(&vec![
                    sample_form(2, "ivysaur"),
                    sample_form(1, "bulbasaur"),
                ])
                .unwrap(),
            ),
            (
                "/snapshots/type_chart.json",
                serde_json::to_string(&vec![sample_type_matchup(200), sample_type_matchup(50)])
                    .unwrap(),
            ),
        ]);
        let dir = create_temp_dir("snapshot-refresh");

        let loaded =
            refresh_snapshot_cache_dir(&format!("{}/snapshots", server.base_url()), &dir).unwrap();

        assert_eq!(loaded.snapshot.pokemon[0].id.get(), 1);
        assert_eq!(loaded.snapshot.moves[0].id.get(), 1);
        assert!(dir.join("meta.json").exists());
        assert!(dir.join("pokemon.json").exists());
        assert!(dir.join("moves.json").exists());
        assert!(dir.join("abilities.json").exists());
        assert!(dir.join("items.json").exists());
        assert!(dir.join("learnsets.json").exists());
        assert!(dir.join("forms.json").exists());
        assert!(dir.join("type_chart.json").exists());
        server.join();
    }

    fn sample_document() -> DexSnapshotDocument {
        DexSnapshotDocument {
            meta: DexSnapshotMeta {
                schema_version: CURRENT_SNAPSHOT_SCHEMA_VERSION,
                dataset_key: String::from("gen1-red-blue"),
                generation: Generation::Gen1,
                mechanics_flavor: MechanicsFlavor::CartridgeAccurate,
                revisions: vec![DataRevision {
                    source: String::from("fixtures/sample.json"),
                    fetched_at: String::from("2026-04-17T00:00:00Z"),
                    upstream_revision: Some(String::from("sample-rev")),
                    schema_version: 1,
                }],
            },
            snapshot: DexSnapshot {
                pokemon: vec![sample_pokemon(1, "Bulbasaur")],
                moves: vec![sample_move(1, "Pound")],
                abilities: vec![sample_ability(1, "Overgrow")],
                items: vec![sample_item(1, "Potion")],
                learnsets: vec![sample_learnset_entry(1, 1)],
                forms: vec![sample_form(1, "bulbasaur")],
                type_chart: vec![sample_type_matchup(200)],
            },
        }
    }

    fn sample_pokemon(id: u32, name: &str) -> PokemonData {
        PokemonData {
            id: PokemonId::new(id),
            species_id: SpeciesId::new(id),
            name: String::from(name),
            generation: Generation::Gen1,
            version_group: VersionGroup::new(Generation::Gen1, "red-blue"),
            primary_type: Type::Grass,
            secondary_type: Some(Type::Poison),
            ability_ids: vec![AbilityId::new(1)],
            item_ids: vec![ItemId::new(1)],
            base_stats: crate::dex::BaseStats::default(),
        }
    }

    fn sample_move(id: u32, name: &str) -> MoveData {
        MoveData {
            id: MoveId::new(id),
            name: String::from(name),
            generation: Generation::Gen1,
            version_group: VersionGroup::new(Generation::Gen1, "red-blue"),
            power: Some(40),
            accuracy: Some(100),
            priority: 0,
            target_key: String::from("selected-pokemon"),
            short_effect: None,
            move_type: Type::Normal,
            is_physical: true,
            pp: 35,
            crit_rate: 0,
            flags: Vec::new(),
        }
    }

    fn sample_ability(id: u32, name: &str) -> AbilityData {
        AbilityData {
            id: AbilityId::new(id),
            name: String::from(name),
            generation: Generation::Gen1,
            is_main_series: true,
            short_effect: Some(String::from("Boosts grass-type moves in a pinch.")),
            pokemon_ids: vec![PokemonId::new(1)],
        }
    }

    fn sample_item(id: u32, name: &str) -> ItemData {
        ItemData {
            id: ItemId::new(id),
            name: String::from(name),
            generation: Generation::Gen1,
            version_group: VersionGroup::new(Generation::Gen1, "red-blue"),
            cost: 300,
            fling_power: None,
            category: String::from("medicine"),
            held_by_pokemon_ids: vec![PokemonId::new(1)],
        }
    }

    fn sample_learnset_entry(pokemon_id: u32, move_id: u32) -> LearnsetEntry {
        LearnsetEntry {
            pokemon_id: PokemonId::new(pokemon_id),
            move_id: MoveId::new(move_id),
            version_group: VersionGroup::new(Generation::Gen1, "red-blue"),
            learn_method_key: String::from("level-up"),
            level_learned_at: 7,
        }
    }

    fn sample_form(pokemon_id: u32, name: &str) -> PokemonFormData {
        PokemonFormData {
            pokemon_id: PokemonId::new(pokemon_id),
            species_id: SpeciesId::new(1),
            base_pokemon_id: Some(PokemonId::new(1)),
            name: String::from(name),
            form_name: if pokemon_id == 1 {
                String::from("default")
            } else {
                String::from("evolved")
            },
            is_default: pokemon_id == 1,
            is_battle_only: false,
            is_mega: false,
            introduced_in_version_group_key: Some(String::from("red-blue")),
            battle_mechanic: None,
            required_item_id: None,
            required_move_id: None,
            required_species_id: None,
        }
    }

    fn sample_type_matchup(modifier_percent: u16) -> TypeMatchup {
        TypeMatchup {
            attacking_type: Type::Fire,
            defending_type: if modifier_percent == 200 {
                Type::Grass
            } else {
                Type::Water
            },
            modifier_percent,
        }
    }

    fn create_temp_dir(label: &str) -> std::path::PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("rustpoke-{label}-{unique}"));
        fs::create_dir_all(&path).unwrap();
        path
    }

    struct TestHttpServer {
        base_url: String,
        handle: thread::JoinHandle<()>,
    }

    impl TestHttpServer {
        fn base_url(&self) -> &str {
            &self.base_url
        }

        fn join(self) {
            self.handle.join().unwrap();
        }
    }

    fn spawn_http_server(routes: Vec<(&'static str, String)>) -> TestHttpServer {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let base_url = format!("http://{}", address);
        let handle = thread::spawn(move || {
            for (index, (path, body)) in routes.into_iter().enumerate() {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buffer = [0u8; 2048];
                let bytes_read = stream.read(&mut buffer).unwrap();
                let request = String::from_utf8_lossy(&buffer[..bytes_read]);
                let first_line = request.lines().next().unwrap();
                let expected = format!("GET {} HTTP/1.1", path);
                assert!(
                    first_line.starts_with(&expected),
                    "unexpected request line {} at route {}",
                    first_line,
                    index
                );
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                stream.write_all(response.as_bytes()).unwrap();
                stream.flush().unwrap();
            }
        });

        TestHttpServer { base_url, handle }
    }
}
