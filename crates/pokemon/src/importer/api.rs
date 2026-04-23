use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use reqwest::blocking::Client;
use serde::de::DeserializeOwned;
use serde::Deserialize;

use super::{ImportError, PokeApiImportConfig};

pub(super) fn fetch_resource<T>(
    client: &Client,
    config: &PokeApiImportConfig,
    endpoint: &str,
    resource: &str,
) -> Result<T, ImportError>
where
    T: DeserializeOwned,
{
    let url = format!(
        "{}/{}/{}",
        config.base_url.trim_end_matches('/'),
        endpoint,
        resource
    );
    fetch_url(client, config, &url)
}

pub(super) fn fetch_url<T>(
    client: &Client,
    config: &PokeApiImportConfig,
    url: &str,
) -> Result<T, ImportError>
where
    T: DeserializeOwned,
{
    if let Some(cache_path) = cache_path(config, url) {
        if cache_path.exists() {
            let bytes = std::fs::read(&cache_path).map_err(|source| ImportError::ReadCache {
                path: cache_path.display().to_string(),
                source,
            })?;
            return serde_json::from_slice(&bytes).map_err(|source| ImportError::ParseResponse {
                url: String::from(url),
                source,
            });
        }
    }

    let attempts = config.request_retries + 1;
    let mut last_request_error = None;
    let mut last_status = None;

    for attempt in 1..=attempts {
        match client.get(url).send() {
            Ok(response) => {
                let status = response.status();
                if !status.is_success() {
                    last_status = Some(status);
                } else {
                    let bytes = response.bytes().map_err(|source| ImportError::Request {
                        url: String::from(url),
                        attempts: attempt,
                        source,
                    })?;
                    if let Some(cache_path) = cache_path(config, url) {
                        write_cache_file(&cache_path, &bytes)?;
                    }
                    return serde_json::from_slice(&bytes).map_err(|source| {
                        ImportError::ParseResponse {
                            url: String::from(url),
                            source,
                        }
                    });
                }
            }
            Err(source) => last_request_error = Some(source),
        }

        if attempt < attempts && config.retry_backoff_ms > 0 {
            thread::sleep(Duration::from_millis(config.retry_backoff_ms));
        }
    }

    if let Some(source) = last_request_error {
        return Err(ImportError::Request {
            url: String::from(url),
            attempts,
            source,
        });
    }

    Err(ImportError::HttpStatus {
        url: String::from(url),
        status: last_status.expect("attempted at least one request"),
        attempts,
    })
}

fn cache_path(config: &PokeApiImportConfig, url: &str) -> Option<PathBuf> {
    let cache_dir = config.source_cache_dir.as_ref()?;
    Some(cache_dir.join(cache_file_name(url)))
}

fn cache_file_name(url: &str) -> String {
    let mut file_name = String::new();
    for ch in url.chars() {
        if ch.is_ascii_alphanumeric() {
            file_name.push(ch);
        } else {
            file_name.push('_');
        }
    }
    file_name.push_str(".json");
    file_name
}

fn write_cache_file(path: &Path, bytes: &[u8]) -> Result<(), ImportError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| ImportError::WriteCache {
            path: parent.display().to_string(),
            source,
        })?;
    }
    std::fs::write(path, bytes).map_err(|source| ImportError::WriteCache {
        path: path.display().to_string(),
        source,
    })
}

#[derive(Debug, Deserialize)]
pub(super) struct PokeApiNamedResourceList {
    pub next: Option<String>,
    pub results: Vec<PokeApiNameResource>,
}

#[derive(Debug, Deserialize)]
pub(super) struct PokeApiGeneration {
    pub abilities: Vec<PokeApiNameResource>,
    pub moves: Vec<PokeApiNameResource>,
    pub pokemon_species: Vec<PokeApiNameResource>,
    pub types: Vec<PokeApiNameResource>,
    pub version_groups: Vec<PokeApiNameResource>,
}

#[derive(Debug, Deserialize)]
pub(super) struct PokeApiPokemon {
    pub id: u32,
    pub name: String,
    pub abilities: Vec<PokeApiPokemonAbility>,
    pub held_items: Vec<PokeApiPokemonHeldItem>,
    #[serde(default)]
    pub moves: Vec<PokeApiPokemonMove>,
    #[serde(default)]
    pub forms: Vec<PokeApiNameResource>,
    pub types: Vec<PokeApiPokemonType>,
    #[serde(default)]
    pub stats: Vec<PokeApiPokemonStat>,
}

#[derive(Debug, Deserialize)]
pub(super) struct PokeApiPokemonStat {
    pub base_stat: u16,
    pub stat: PokeApiNameResource,
}

#[derive(Debug, Deserialize)]
pub(super) struct PokeApiPokemonAbility {
    pub ability: PokeApiIdNameResource,
}

#[derive(Debug, Deserialize)]
pub(super) struct PokeApiPokemonHeldItem {
    pub item: PokeApiIdNameResource,
    pub version_details: Vec<PokeApiPokemonHeldItemVersionDetail>,
}

#[derive(Debug, Deserialize)]
pub(super) struct PokeApiPokemonHeldItemVersionDetail {
    pub version: PokeApiNameResource,
}

#[derive(Debug, Deserialize)]
pub(super) struct PokeApiPokemonMove {
    #[serde(rename = "move")]
    pub move_resource: PokeApiIdNameResource,
    pub version_group_details: Vec<PokeApiPokemonMoveVersionGroupDetail>,
}

#[derive(Debug, Deserialize)]
pub(super) struct PokeApiPokemonMoveVersionGroupDetail {
    pub level_learned_at: u16,
    pub move_learn_method: PokeApiNameResource,
    pub version_group: PokeApiNameResource,
}

#[derive(Debug, Deserialize)]
pub(super) struct PokeApiPokemonType {
    pub slot: u8,
    #[serde(rename = "type")]
    pub type_resource: PokeApiNameResource,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct PokeApiSpecies {
    pub id: u32,
    pub generation: PokeApiNameResource,
    #[serde(default)]
    pub varieties: Vec<PokeApiSpeciesVariety>,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct PokeApiSpeciesVariety {
    pub is_default: bool,
    pub pokemon: PokeApiNameResource,
}

#[derive(Debug, Deserialize)]
pub(super) struct PokeApiMove {
    pub id: u32,
    pub name: String,
    pub accuracy: Option<u32>,
    pub power: Option<u16>,
    #[serde(default)]
    pub pp: u8,
    pub priority: i8,
    pub target: PokeApiNameResource,
    #[serde(default)]
    pub effect_entries: Vec<PokeApiAbilityEffectEntry>,
    #[serde(rename = "type")]
    pub move_type: PokeApiNameResource,
    pub damage_class: PokeApiNameResource,
    #[serde(default)]
    pub past_values: Vec<PokeApiPastMoveStatValues>,
    #[serde(default)]
    pub flags: Vec<PokeApiNameResource>,
    pub meta: Option<PokeApiMoveMeta>,
}

#[derive(Debug, Deserialize)]
pub(super) struct PokeApiMoveMeta {
    pub crit_rate: u8,
}

#[derive(Debug, Deserialize)]
pub(super) struct PokeApiPastMoveStatValues {
    pub accuracy: Option<u32>,
    pub power: Option<u16>,
    #[serde(rename = "type")]
    pub type_resource: Option<PokeApiNameResource>,
    pub version_group: PokeApiNameResource,
}

#[derive(Debug, Deserialize)]
pub(super) struct PokeApiAbility {
    pub id: u32,
    pub name: String,
    pub is_main_series: bool,
    #[serde(default)]
    pub effect_entries: Vec<PokeApiAbilityEffectEntry>,
    #[serde(default)]
    pub pokemon: Vec<PokeApiAbilityPokemon>,
}

#[derive(Debug, Deserialize)]
pub(super) struct PokeApiAbilityEffectEntry {
    pub short_effect: String,
    pub language: PokeApiNameResource,
}

#[derive(Debug, Deserialize)]
pub(super) struct PokeApiAbilityPokemon {
    pub pokemon: PokeApiIdNameResource,
}

#[derive(Debug, Deserialize)]
pub(super) struct PokeApiItem {
    pub id: u32,
    pub name: String,
    pub cost: u32,
    pub fling_power: Option<u16>,
    pub category: PokeApiNameResource,
    #[serde(default)]
    pub game_indices: Vec<PokeApiItemGameIndex>,
    #[serde(default)]
    pub held_by_pokemon: Vec<PokeApiItemHolder>,
}

#[derive(Debug, Deserialize)]
pub(super) struct PokeApiItemGameIndex {
    pub generation: PokeApiNameResource,
}

#[derive(Debug, Deserialize)]
pub(super) struct PokeApiItemHolder {
    pub pokemon: PokeApiIdNameResource,
    pub version_details: Vec<PokeApiItemHolderVersionDetail>,
}

#[derive(Debug, Deserialize)]
pub(super) struct PokeApiItemHolderVersionDetail {
    pub version: PokeApiNameResource,
}

#[derive(Debug, Deserialize)]
pub(super) struct PokeApiIdNameResource {
    pub url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct PokeApiNameResource {
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub(super) struct PokeApiPokemonForm {
    pub name: String,
    pub form_name: String,
    pub is_default: bool,
    pub is_battle_only: bool,
    pub is_mega: bool,
    pub version_group: PokeApiNameResource,
}

#[derive(Debug, Deserialize)]
pub(super) struct PokeApiType {
    pub damage_relations: PokeApiDamageRelations,
}

#[derive(Debug, Deserialize)]
pub(super) struct PokeApiDamageRelations {
    #[serde(default)]
    pub no_damage_to: Vec<PokeApiNameResource>,
    #[serde(default)]
    pub half_damage_to: Vec<PokeApiNameResource>,
    #[serde(default)]
    pub double_damage_to: Vec<PokeApiNameResource>,
}
