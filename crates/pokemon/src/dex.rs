use rp_core::{AbilityId, Generation, ItemId, MoveId, PokemonId, SpeciesId, VersionGroup};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AbilityData {
    pub id: AbilityId,
    pub name: String,
    pub generation: Generation,
    pub is_main_series: bool,
    pub short_effect: Option<String>,
    pub pokemon_ids: Vec<PokemonId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemData {
    pub id: ItemId,
    pub name: String,
    pub generation: Generation,
    pub version_group: VersionGroup,
    pub cost: u32,
    pub fling_power: Option<u16>,
    pub category: String,
    pub held_by_pokemon_ids: Vec<PokemonId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LearnsetEntry {
    pub pokemon_id: PokemonId,
    pub move_id: MoveId,
    pub version_group: VersionGroup,
    pub learn_method_key: String,
    pub level_learned_at: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PokemonFormData {
    pub pokemon_id: PokemonId,
    pub species_id: SpeciesId,
    #[serde(default)]
    pub base_pokemon_id: Option<PokemonId>,
    pub name: String,
    pub form_name: String,
    pub is_default: bool,
    pub is_battle_only: bool,
    pub is_mega: bool,
    #[serde(default)]
    pub introduced_in_version_group_key: Option<String>,
    #[serde(default)]
    pub battle_mechanic: Option<FormBattleMechanic>,
    #[serde(default)]
    pub required_item_id: Option<ItemId>,
    #[serde(default)]
    pub required_move_id: Option<MoveId>,
    #[serde(default)]
    pub required_species_id: Option<SpeciesId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypeMatchup {
    pub attacking_type: Type,
    pub defending_type: Type,
    pub modifier_percent: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FormBattleMechanic {
    MegaEvolution,
    Gigantamax,
}
