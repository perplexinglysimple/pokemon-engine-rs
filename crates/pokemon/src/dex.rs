use rp_core::{AbilityId, Generation, ItemId, MoveId, PokemonId, SpeciesId, VersionGroup};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Type {
    Normal,
    Fire,
    Water,
    Electric,
    Grass,
    Ice,
    Fighting,
    Poison,
    Ground,
    Flying,
    Psychic,
    Bug,
    Rock,
    Ghost,
    Dragon,
    Dark,
    Steel,
    Fairy,
    Stellar,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PokemonData {
    pub id: PokemonId,
    pub species_id: SpeciesId,
    pub name: String,
    pub generation: Generation,
    pub version_group: VersionGroup,
    pub primary_type: Type,
    pub secondary_type: Option<Type>,
    pub ability_ids: Vec<AbilityId>,
    pub item_ids: Vec<ItemId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveData {
    pub id: MoveId,
    pub name: String,
    pub generation: Generation,
    pub version_group: VersionGroup,
    pub power: Option<u16>,
    pub accuracy: Option<u8>,
    pub move_type: Type,
    pub is_physical: bool,
}

