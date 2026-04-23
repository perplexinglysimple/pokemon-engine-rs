use rp_core::{Generation, MechanicsFlavor, MoveId, PokemonId, VersionGroup};

use crate::{FieldSlot, MoveOutcome, Side, TeamSlot, Terrain, Weather};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReferenceCase {
    pub generation: Generation,
    pub flavor: MechanicsFlavor,
    pub version_group: VersionGroup,
    pub description: String,
    pub attacker_side: Side,
    pub attacker_field_slot: FieldSlot,
    pub attacker_team_slot: TeamSlot,
    pub attacker_pokemon_id: PokemonId,
    pub defender_side: Side,
    pub defender_team_slot: TeamSlot,
    pub defender_pokemon_id: PokemonId,
    pub move_id: MoveId,
    pub is_critical_hit: bool,
    pub terrain: Option<Terrain>,
    pub weather: Option<Weather>,
    pub expected: MoveOutcome,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReferenceMoveValidation {
    pub case: ReferenceCase,
    pub local: MoveOutcome,
    pub reference: MoveOutcome,
}

impl ReferenceMoveValidation {
    pub fn matches(&self) -> bool {
        self.local == self.reference
    }
}

pub trait ReferenceEngine {
    fn validate_move_case(&self, case: &ReferenceCase) -> MoveOutcome;
}
