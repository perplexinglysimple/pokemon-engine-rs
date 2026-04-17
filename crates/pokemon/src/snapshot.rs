use rp_core::{Generation, MechanicsFlavor};
use serde::{Deserialize, Serialize};

use crate::dex::{MoveData, PokemonData};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DataRevision {
    pub source: String,
    pub fetched_at: String,
    pub upstream_revision: Option<String>,
    pub schema_version: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DexSnapshotMeta {
    pub generation: Generation,
    pub mechanics_flavor: MechanicsFlavor,
    pub revisions: Vec<DataRevision>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DexSnapshot {
    pub pokemon: Vec<PokemonData>,
    pub moves: Vec<MoveData>,
}

