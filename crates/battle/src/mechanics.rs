use rp_core::{Generation, MechanicsFlavor, VersionGroup};
use rp_pokemon::{
    calculate_non_hp_stat, combined_type_modifier_percent, same_type_attack_bonus_percent,
    DexSnapshot, MoveData, PokemonData, Type,
};

use crate::{BattlePokemon, Side, Terrain};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DamageRange {
    pub min: u16,
    pub max: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Accuracy {
    pub percent: Option<u8>,
}

impl Accuracy {
    pub const fn always_hits() -> Self {
        Self { percent: None }
    }

    pub const fn chance(percent: u8) -> Self {
        Self {
            percent: Some(percent),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MoveOutcome {
    pub damage: DamageRange,
    pub accuracy: Accuracy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveContext<'a> {
    pub snapshot: &'a DexSnapshot,
    pub attacker: MoveContextPokemon<'a>,
    pub defender: MoveContextPokemon<'a>,
    pub move_data: &'a MoveData,
    pub terrain: Option<&'a Terrain>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveContextPokemon<'a> {
    pub side: Side,
    pub dex: &'a PokemonData,
    pub battle: &'a BattlePokemon,
}

pub trait BattleMechanics {
    fn generation(&self) -> Generation;
    fn flavor(&self) -> MechanicsFlavor;
    fn version_group(&self) -> VersionGroup;

    fn move_outcome(&self, context: MoveContext<'_>) -> MoveOutcome;

    fn damage_range(&self, context: MoveContext<'_>) -> DamageRange {
        self.move_outcome(context).damage
    }

    fn accuracy(&self, context: MoveContext<'_>) -> Accuracy {
        self.move_outcome(context).accuracy
    }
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

    fn move_outcome(&self, _context: MoveContext<'_>) -> MoveOutcome {
        basic_move_outcome(_context)
    }
}

pub fn basic_move_outcome(context: MoveContext<'_>) -> MoveOutcome {
    let power = u32::from(context.move_data.power.unwrap_or(0));
    let attack = apply_stage(
        u32::from(offensive_stat(&context)),
        offensive_stage(&context),
    );
    let defense = apply_stage(
        u32::from(defensive_stat(&context)),
        defensive_stage(&context),
    )
    .max(1);

    let base = if power == 0 {
        0
    } else {
        let level = u32::from(context.attacker.battle.level.max(1));
        ((((2 * level) / 5 + 2) * power * attack) / defense / 50).saturating_add(2)
    };

    MoveOutcome {
        damage: damage_range(base, &context),
        accuracy: reported_accuracy(&context),
    }
}

pub fn reported_accuracy(context: &MoveContext<'_>) -> Accuracy {
    let Some(base_accuracy) = context.move_data.accuracy else {
        return Accuracy::always_hits();
    };

    let attacker_stage = context.attacker.battle.stat_stages.accuracy;
    let defender_stage = context.defender.battle.stat_stages.evasion;
    let modified = apply_stage_ratio(
        u32::from(base_accuracy),
        attacker_stage.saturating_sub(defender_stage),
    );

    Accuracy::chance(saturate_u8(modified.min(100)))
}

fn offensive_stat(context: &MoveContext<'_>) -> u16 {
    let level = context.attacker.battle.level;
    if uses_physical_stats(
        context.move_data.generation,
        context.move_data.move_type,
        context.move_data.is_physical,
    ) {
        calculate_non_hp_stat(
            nonzero_or(context.attacker.battle.base_stats.attack, 100),
            context.attacker.battle.ivs.attack,
            context.attacker.battle.evs.attack,
            level,
        )
    } else {
        calculate_non_hp_stat(
            nonzero_or(context.attacker.battle.base_stats.special_attack, 100),
            context.attacker.battle.ivs.special_attack,
            context.attacker.battle.evs.special_attack,
            level,
        )
    }
}

fn defensive_stat(context: &MoveContext<'_>) -> u16 {
    let level = context.defender.battle.level;
    if uses_physical_stats(
        context.move_data.generation,
        context.move_data.move_type,
        context.move_data.is_physical,
    ) {
        calculate_non_hp_stat(
            nonzero_or(context.defender.battle.base_stats.defense, 100),
            context.defender.battle.ivs.defense,
            context.defender.battle.evs.defense,
            level,
        )
    } else {
        calculate_non_hp_stat(
            nonzero_or(context.defender.battle.base_stats.special_defense, 100),
            context.defender.battle.ivs.special_defense,
            context.defender.battle.evs.special_defense,
            level,
        )
    }
}

fn is_burned_physical_attacker(context: &MoveContext<'_>) -> bool {
    uses_physical_stats(
        context.move_data.generation,
        context.move_data.move_type,
        context.move_data.is_physical,
    ) && matches!(
        context.attacker.battle.status_condition,
        Some(crate::StatusCondition::Burn)
    )
}

fn offensive_stage(context: &MoveContext<'_>) -> i8 {
    if uses_physical_stats(
        context.move_data.generation,
        context.move_data.move_type,
        context.move_data.is_physical,
    ) {
        context.attacker.battle.stat_stages.attack
    } else {
        context.attacker.battle.stat_stages.special_attack
    }
}

fn defensive_stage(context: &MoveContext<'_>) -> i8 {
    if uses_physical_stats(
        context.move_data.generation,
        context.move_data.move_type,
        context.move_data.is_physical,
    ) {
        context.defender.battle.stat_stages.defense
    } else {
        context.defender.battle.stat_stages.special_defense
    }
}

fn uses_physical_stats(generation: Generation, move_type: Type, modern_is_physical: bool) -> bool {
    match generation {
        Generation::Gen1 | Generation::Gen2 | Generation::Gen3 => !matches!(
            move_type,
            Type::Fire
                | Type::Water
                | Type::Grass
                | Type::Electric
                | Type::Ice
                | Type::Psychic
                | Type::Dragon
                | Type::Dark
        ),
        Generation::Gen4
        | Generation::Gen5
        | Generation::Gen6
        | Generation::Gen7
        | Generation::Gen8
        | Generation::Gen9 => modern_is_physical,
    }
}

fn damage_range(base_damage: u32, context: &MoveContext<'_>) -> DamageRange {
    let terrain = terrain_damage_modifier_percent(context);
    let stab = same_type_attack_bonus_percent(context.move_data.move_type, context.attacker.dex);
    let type_modifier = combined_type_modifier_percent(
        context.snapshot,
        context.move_data.move_type,
        context.defender.dex,
    );
    let burn = if is_burned_physical_attacker(context) {
        50
    } else {
        100
    };

    let mut min = u16::MAX;
    let mut max = 0u16;
    for roll in damage_rolls(context.move_data.generation) {
        let mut value = apply_fraction(base_damage, roll.numerator, roll.denominator);
        value = apply_percent(value, terrain);
        value = apply_percent(value, stab);
        value = apply_percent(value, type_modifier);
        value = apply_percent(value, burn);
        let value = saturate_u16(value);
        min = min.min(value);
        max = max.max(value);
    }

    if min == u16::MAX {
        DamageRange { min: 0, max: 0 }
    } else {
        DamageRange { min, max }
    }
}

fn damage_rolls(generation: Generation) -> Vec<DamageRoll> {
    match generation {
        Generation::Gen1 | Generation::Gen2 => (217..=255)
            .map(|numerator| DamageRoll {
                numerator,
                denominator: 255,
            })
            .collect(),
        Generation::Gen3
        | Generation::Gen4
        | Generation::Gen5
        | Generation::Gen6
        | Generation::Gen7
        | Generation::Gen8
        | Generation::Gen9 => (85..=100)
            .map(|numerator| DamageRoll {
                numerator,
                denominator: 100,
            })
            .collect(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DamageRoll {
    numerator: u32,
    denominator: u32,
}

fn terrain_damage_modifier_percent(context: &MoveContext<'_>) -> u16 {
    match context.terrain {
        Some(crate::Terrain::Grassy { .. })
            if context.move_data.move_type == Type::Grass && is_grounded(context.attacker.dex) =>
        {
            grassy_or_electric_terrain_boost(context.move_data.generation)
        }
        Some(crate::Terrain::Electric { .. })
            if context.move_data.move_type == Type::Electric
                && is_grounded(context.attacker.dex) =>
        {
            grassy_or_electric_terrain_boost(context.move_data.generation)
        }
        Some(crate::Terrain::Psychic { .. })
            if context.move_data.move_type == Type::Psychic
                && is_grounded(context.attacker.dex) =>
        {
            psychic_terrain_boost(context.move_data.generation)
        }
        Some(crate::Terrain::Misty { .. })
            if context.move_data.move_type == Type::Dragon && is_grounded(context.defender.dex) =>
        {
            misty_terrain_modifier(context.move_data.generation)
        }
        _ => 100,
    }
}

fn grassy_or_electric_terrain_boost(generation: Generation) -> u16 {
    match generation {
        Generation::Gen1
        | Generation::Gen2
        | Generation::Gen3
        | Generation::Gen4
        | Generation::Gen5 => 100,
        Generation::Gen6 | Generation::Gen7 => 150,
        Generation::Gen8 | Generation::Gen9 => 130,
    }
}

fn psychic_terrain_boost(generation: Generation) -> u16 {
    match generation {
        Generation::Gen1
        | Generation::Gen2
        | Generation::Gen3
        | Generation::Gen4
        | Generation::Gen5
        | Generation::Gen6 => 100,
        Generation::Gen7 => 150,
        Generation::Gen8 | Generation::Gen9 => 130,
    }
}

fn misty_terrain_modifier(generation: Generation) -> u16 {
    match generation {
        Generation::Gen1
        | Generation::Gen2
        | Generation::Gen3
        | Generation::Gen4
        | Generation::Gen5 => 100,
        Generation::Gen6 | Generation::Gen7 | Generation::Gen8 | Generation::Gen9 => 50,
    }
}

fn apply_stage(base: u32, stage: i8) -> u32 {
    apply_stage_ratio(base, stage).max(1)
}

fn apply_stage_ratio(base: u32, stage: i8) -> u32 {
    let clamped = stage.clamp(-6, 6);
    let (num, den) = if clamped >= 0 {
        (u32::from((2 + clamped) as u8), 2)
    } else {
        (2, u32::from((2 + (-clamped)) as u8))
    };
    (base * num) / den
}

fn nonzero_or(value: u16, fallback: u16) -> u16 {
    if value == 0 {
        fallback
    } else {
        value
    }
}

fn is_grounded(pokemon: &PokemonData) -> bool {
    pokemon.primary_type != Type::Flying && pokemon.secondary_type != Some(Type::Flying)
}

fn apply_percent(value: u32, percent: u16) -> u32 {
    (value * u32::from(percent)) / 100
}

fn apply_fraction(value: u32, numerator: u32, denominator: u32) -> u32 {
    (value * numerator) / denominator
}

fn saturate_u16(value: u32) -> u16 {
    u16::try_from(value).unwrap_or(u16::MAX)
}

fn saturate_u8(value: u32) -> u8 {
    u8::try_from(value).unwrap_or(u8::MAX)
}
