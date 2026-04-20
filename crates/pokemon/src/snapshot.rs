use rp_core::{Generation, MechanicsFlavor};
use serde::{Deserialize, Serialize};

use crate::dex::{
    AbilityData, ItemData, LearnsetEntry, MoveData, PokemonData, PokemonFormData, TypeMatchup,
};

pub const CURRENT_SNAPSHOT_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DataRevision {
    pub source: String,
    pub fetched_at: String,
    pub upstream_revision: Option<String>,
    pub schema_version: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DexSnapshotMeta {
    pub schema_version: u32,
    pub dataset_key: String,
    pub generation: Generation,
    pub mechanics_flavor: MechanicsFlavor,
    pub revisions: Vec<DataRevision>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DexSnapshot {
    pub pokemon: Vec<PokemonData>,
    pub moves: Vec<MoveData>,
    pub abilities: Vec<AbilityData>,
    pub items: Vec<ItemData>,
    pub learnsets: Vec<LearnsetEntry>,
    pub forms: Vec<PokemonFormData>,
    pub type_chart: Vec<TypeMatchup>,
}
