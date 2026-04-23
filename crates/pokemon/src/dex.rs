use rp_core::{AbilityId, Generation, ItemId, MoveId, PokemonId, SpeciesId, VersionGroup};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct BaseStats {
    pub hp: u16,
    pub attack: u16,
    pub defense: u16,
    pub special_attack: u16,
    pub special_defense: u16,
    pub speed: u16,
}

impl BaseStats {
    pub const fn new(
        hp: u16,
        attack: u16,
        defense: u16,
        special_attack: u16,
        special_defense: u16,
        speed: u16,
    ) -> Self {
        Self {
            hp,
            attack,
            defense,
            special_attack,
            special_defense,
            speed,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StatKind {
    Attack,
    Defense,
    SpecialAttack,
    SpecialDefense,
    Speed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Nature {
    Hardy,
    Lonely,
    Brave,
    Adamant,
    Naughty,
    Bold,
    Docile,
    Relaxed,
    Impish,
    Lax,
    Timid,
    Hasty,
    Serious,
    Jolly,
    Naive,
    Modest,
    Mild,
    Quiet,
    Bashful,
    Rash,
    Calm,
    Gentle,
    Sassy,
    Careful,
    Quirky,
}

impl Nature {
    /// Returns 110 if this nature boosts `stat`, 90 if it reduces it, 100 otherwise.
    pub fn modifier(self, stat: StatKind) -> u16 {
        let (boosted, reduced) = self.affected_stats();
        match (boosted, reduced) {
            (Some(b), Some(_)) if b == stat => 110,
            (Some(_), Some(r)) if r == stat => 90,
            _ => 100,
        }
    }

    fn affected_stats(self) -> (Option<StatKind>, Option<StatKind>) {
        match self {
            Self::Hardy | Self::Docile | Self::Serious | Self::Bashful | Self::Quirky => {
                (None, None)
            }
            Self::Lonely => (Some(StatKind::Attack), Some(StatKind::Defense)),
            Self::Brave => (Some(StatKind::Attack), Some(StatKind::Speed)),
            Self::Adamant => (Some(StatKind::Attack), Some(StatKind::SpecialAttack)),
            Self::Naughty => (Some(StatKind::Attack), Some(StatKind::SpecialDefense)),
            Self::Bold => (Some(StatKind::Defense), Some(StatKind::Attack)),
            Self::Relaxed => (Some(StatKind::Defense), Some(StatKind::Speed)),
            Self::Impish => (Some(StatKind::Defense), Some(StatKind::SpecialAttack)),
            Self::Lax => (Some(StatKind::Defense), Some(StatKind::SpecialDefense)),
            Self::Timid => (Some(StatKind::Speed), Some(StatKind::Attack)),
            Self::Hasty => (Some(StatKind::Speed), Some(StatKind::Defense)),
            Self::Jolly => (Some(StatKind::Speed), Some(StatKind::SpecialAttack)),
            Self::Naive => (Some(StatKind::Speed), Some(StatKind::SpecialDefense)),
            Self::Modest => (Some(StatKind::SpecialAttack), Some(StatKind::Attack)),
            Self::Mild => (Some(StatKind::SpecialAttack), Some(StatKind::Defense)),
            Self::Quiet => (Some(StatKind::SpecialAttack), Some(StatKind::Speed)),
            Self::Rash => (
                Some(StatKind::SpecialAttack),
                Some(StatKind::SpecialDefense),
            ),
            Self::Calm => (Some(StatKind::SpecialDefense), Some(StatKind::Attack)),
            Self::Gentle => (Some(StatKind::SpecialDefense), Some(StatKind::Defense)),
            Self::Sassy => (Some(StatKind::SpecialDefense), Some(StatKind::Speed)),
            Self::Careful => (
                Some(StatKind::SpecialDefense),
                Some(StatKind::SpecialAttack),
            ),
        }
    }
}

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
    #[serde(default)]
    pub base_stats: BaseStats,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveData {
    pub id: MoveId,
    pub name: String,
    pub generation: Generation,
    pub version_group: VersionGroup,
    pub power: Option<u16>,
    pub accuracy: Option<u8>,
    #[serde(default)]
    pub priority: i8,
    #[serde(default = "default_move_target_key")]
    pub target_key: String,
    #[serde(default)]
    pub short_effect: Option<String>,
    pub move_type: Type,
    pub is_physical: bool,
    #[serde(default)]
    pub pp: u8,
    #[serde(default)]
    pub crit_rate: u8,
    #[serde(default)]
    pub flags: Vec<String>,
}

fn default_move_target_key() -> String {
    String::from("selected-pokemon")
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
