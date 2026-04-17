use rp_core::{Generation, MechanicsFlavor, VersionGroup};
use rp_pokemon::{DexSnapshot, MoveData, PokemonData};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DamageRange {
    pub min: u16,
    pub max: u16,
}

pub trait BattleMechanics {
    fn generation(&self) -> Generation;
    fn flavor(&self) -> MechanicsFlavor;
    fn version_group(&self) -> VersionGroup;

    fn damage_range(
        &self,
        _snapshot: &DexSnapshot,
        _attacker: &PokemonData,
        _defender: &PokemonData,
        _move_data: &MoveData,
    ) -> DamageRange;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StubMechanics {
    generation: Generation,
    flavor: MechanicsFlavor,
    version_group: VersionGroup,
}

impl StubMechanics {
    pub const fn new(
        generation: Generation,
        flavor: MechanicsFlavor,
        version_group: VersionGroup,
    ) -> Self {
        Self {
            generation,
            flavor,
            version_group,
        }
    }
}

impl BattleMechanics for StubMechanics {
    fn generation(&self) -> Generation {
        self.generation
    }

    fn flavor(&self) -> MechanicsFlavor {
        self.flavor
    }

    fn version_group(&self) -> VersionGroup {
        self.version_group.clone()
    }

    fn damage_range(
        &self,
        _snapshot: &DexSnapshot,
        _attacker: &PokemonData,
        _defender: &PokemonData,
        _move_data: &MoveData,
    ) -> DamageRange {
        DamageRange { min: 0, max: 0 }
    }
}
