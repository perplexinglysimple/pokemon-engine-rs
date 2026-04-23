use rp_core::{Generation, MechanicsFlavor, VersionGroup};
use rp_pokemon::{
    calculate_non_hp_stat, combined_type_modifier_percent, same_type_attack_bonus_percent,
    DexSnapshot, MoveData, PokemonData, Type,
};

use crate::{BattlePokemon, Side, Terrain, Weather};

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
    pub is_critical_hit: bool,
    pub terrain: Option<&'a Terrain>,
    pub weather: Option<&'a Weather>,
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
    MoveOutcome {
        damage: damage_range(&context),
        accuracy: reported_accuracy(&context),
    }
}

fn effective_power(context: &MoveContext<'_>) -> u32 {
    let base_power = u32::from(context.move_data.power.unwrap_or(0));
    let value = apply_percent(base_power, weather_power_modifier_percent(context));
    let value = apply_percent(value, terrain_power_modifier_percent(context));
    apply_percent(value, ability_power_modifier_percent(context))
}

fn effective_move_type(context: &MoveContext<'_>) -> Type {
    let move_name = context.move_data.name.to_ascii_lowercase();
    if move_name != "weather ball" {
        return context.move_data.move_type;
    }

    match context.weather {
        Some(Weather::Rain { .. }) => Type::Water,
        Some(Weather::HarshSunlight { .. }) => Type::Fire,
        Some(Weather::Sandstorm { .. }) => Type::Rock,
        Some(Weather::Hail { .. }) | Some(Weather::Snow { .. }) => Type::Ice,
        None => context.move_data.move_type,
    }
}

pub fn reported_accuracy(context: &MoveContext<'_>) -> Accuracy {
    if let Some(accuracy) = weather_accuracy_override(context) {
        return accuracy;
    }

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

fn weather_accuracy_override(context: &MoveContext<'_>) -> Option<Accuracy> {
    let move_name = context.move_data.name.to_ascii_lowercase();
    match context.weather {
        Some(Weather::Rain { .. }) if move_name == "thunder" || move_name == "hurricane" => {
            Some(Accuracy::always_hits())
        }
        Some(Weather::HarshSunlight { .. })
            if move_name == "thunder" || move_name == "hurricane" =>
        {
            Some(Accuracy::chance(50))
        }
        Some(Weather::Hail { .. }) if move_name == "blizzard" => Some(Accuracy::always_hits()),
        _ => None,
    }
}

fn weather_power_modifier_percent(context: &MoveContext<'_>) -> u16 {
    let move_name = context.move_data.name.to_ascii_lowercase();
    if move_name == "weather ball" && context.weather.is_some() {
        return 200;
    }

    if move_name != "solar beam" && move_name != "solar blade" {
        return 100;
    }

    match context.weather {
        Some(Weather::Rain { .. })
        | Some(Weather::Sandstorm { .. })
        | Some(Weather::Hail { .. }) => 50,
        _ => 100,
    }
}

fn offensive_stat(context: &MoveContext<'_>) -> u16 {
    let level = context.attacker.battle.level;
    let move_type = effective_move_type(context);
    let stat = if uses_physical_stats(
        context.move_data.generation,
        move_type,
        context.move_data.is_physical,
    ) {
        battle_non_hp_stat(
            context.move_data.generation,
            nonzero_or(context.attacker.battle.base_stats.attack, 100),
            context.attacker.battle.ivs.attack,
            context.attacker.battle.evs.attack,
            level,
        )
    } else {
        battle_non_hp_stat(
            context.move_data.generation,
            nonzero_or(context.attacker.battle.base_stats.special_attack, 100),
            context.attacker.battle.ivs.special_attack,
            context.attacker.battle.evs.special_attack,
            level,
        )
    };
    saturate_u16(apply_percent(
        u32::from(stat),
        offensive_stat_modifier_percent(context),
    ))
}

fn defensive_stat(context: &MoveContext<'_>) -> u16 {
    let level = context.defender.battle.level;
    let move_type = effective_move_type(context);
    let stat = if uses_physical_stats(
        context.move_data.generation,
        move_type,
        context.move_data.is_physical,
    ) {
        battle_non_hp_stat(
            context.move_data.generation,
            nonzero_or(context.defender.battle.base_stats.defense, 100),
            context.defender.battle.ivs.defense,
            context.defender.battle.evs.defense,
            level,
        )
    } else {
        battle_non_hp_stat(
            context.move_data.generation,
            nonzero_or(context.defender.battle.base_stats.special_defense, 100),
            context.defender.battle.ivs.special_defense,
            context.defender.battle.evs.special_defense,
            level,
        )
    };
    let value = apply_percent(
        u32::from(stat),
        weather_defensive_stat_modifier_percent(context),
    );
    saturate_u16(apply_percent(
        value,
        defensive_stat_modifier_percent(context),
    ))
}

fn is_burned_physical_attacker(context: &MoveContext<'_>) -> bool {
    let move_type = effective_move_type(context);
    uses_physical_stats(
        context.move_data.generation,
        move_type,
        context.move_data.is_physical,
    ) && matches!(
        context.attacker.battle.status_condition,
        Some(crate::StatusCondition::Burn)
    ) && ability_name(context.snapshot, context.attacker.battle) != Some("Guts")
}

fn offensive_stage(context: &MoveContext<'_>) -> i8 {
    let move_type = effective_move_type(context);
    if uses_physical_stats(
        context.move_data.generation,
        move_type,
        context.move_data.is_physical,
    ) {
        context.attacker.battle.stat_stages.attack
    } else {
        context.attacker.battle.stat_stages.special_attack
    }
}

fn defensive_stage(context: &MoveContext<'_>) -> i8 {
    let move_type = effective_move_type(context);
    if uses_physical_stats(
        context.move_data.generation,
        move_type,
        context.move_data.is_physical,
    ) {
        context.defender.battle.stat_stages.defense
    } else {
        context.defender.battle.stat_stages.special_defense
    }
}

fn offensive_stage_for_damage(context: &MoveContext<'_>) -> i8 {
    let stage = offensive_stage(context);
    if context.is_critical_hit && stage < 0 {
        0
    } else {
        stage
    }
}

fn defensive_stage_for_damage(context: &MoveContext<'_>) -> i8 {
    let stage = defensive_stage(context);
    if context.is_critical_hit && stage > 0 {
        0
    } else {
        stage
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

fn damage_range(context: &MoveContext<'_>) -> DamageRange {
    if is_ability_damage_immune(context) {
        return DamageRange { min: 0, max: 0 };
    }

    let move_type = effective_move_type(context);
    let weather = weather_damage_modifier_percent(context);
    let stab = stab_modifier_percent(context, move_type);
    let type_modifier = type_damage_modifier_percent(context, move_type);
    let burn = is_burned_physical_attacker(context);
    let (raw_base_damage, base_damage) = base_damage_components(context);
    let final_modifier = final_damage_modifier_percent(context, type_modifier);
    let thick_fat_modifier = thick_fat_final_modifier(context);

    let mut min = u16::MAX;
    let mut max = 0u16;
    for roll in damage_rolls(context.move_data.generation) {
        let mut value = match context.move_data.generation {
            Generation::Gen1 | Generation::Gen2 | Generation::Gen3 => {
                let mut value = apply_percent(base_damage, critical_hit_modifier_percent(context));
                value = apply_percent(value, weather);
                value = apply_percent(value, stab);
                value = apply_percent(value, type_modifier);
                if burn {
                    value = apply_percent(value, 50);
                }
                apply_fraction(value, roll.numerator, roll.denominator)
            }
            Generation::Gen4 => {
                let mut adjusted = apply_percent(raw_base_damage, weather);
                if burn {
                    adjusted = apply_percent(adjusted, 50);
                }
                if adjusted > 0 {
                    adjusted = adjusted.saturating_add(2);
                }
                adjusted = apply_percent(adjusted, critical_hit_modifier_percent(context));
                apply_fraction(adjusted, roll.numerator, roll.denominator)
            }
            Generation::Gen5
            | Generation::Gen6
            | Generation::Gen7
            | Generation::Gen8
            | Generation::Gen9 => {
                let adjusted = apply_percent(
                    apply_percent(base_damage, critical_hit_modifier_percent(context)),
                    weather,
                );
                let mut value = apply_fraction(adjusted, roll.numerator, roll.denominator);
                value = apply_percent(value, stab);
                value = apply_percent(value, type_modifier);
                if burn {
                    value = apply_percent(value, 50);
                }
                value
            }
        };
        if matches!(context.move_data.generation, Generation::Gen4) {
            value = apply_percent(value, stab);
            value = apply_percent(value, type_modifier);
        }
        value = apply_percent(value, final_modifier);
        if let Some(modifier) = thick_fat_modifier {
            value = apply_fixed_modifier(value, modifier);
        }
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

fn ability_name<'a>(snapshot: &'a DexSnapshot, pokemon: &BattlePokemon) -> Option<&'a str> {
    let ability_id = pokemon.ability_id?;
    snapshot
        .abilities
        .iter()
        .find(|ability| ability.id == ability_id)
        .map(|ability| ability.name.as_str())
}

fn item_name<'a>(snapshot: &'a DexSnapshot, pokemon: &BattlePokemon) -> Option<&'a str> {
    let item_id = pokemon.item_id?;
    snapshot
        .items
        .iter()
        .find(|item| item.id == item_id)
        .map(|item| item.name.as_str())
}

fn attacker_ability_name<'a>(context: &'a MoveContext<'a>) -> Option<&'a str> {
    ability_name(context.snapshot, context.attacker.battle)
}

fn defender_ability_name<'a>(context: &'a MoveContext<'a>) -> Option<&'a str> {
    ability_name(context.snapshot, context.defender.battle)
}

fn attacker_item_name<'a>(context: &'a MoveContext<'a>) -> Option<&'a str> {
    item_name(context.snapshot, context.attacker.battle)
}

fn defender_item_name<'a>(context: &'a MoveContext<'a>) -> Option<&'a str> {
    item_name(context.snapshot, context.defender.battle)
}

fn stab_modifier_percent(context: &MoveContext<'_>, move_type: Type) -> u16 {
    let stab = same_type_attack_bonus_percent(move_type, context.attacker.dex);
    if stab > 100 && attacker_ability_name(context) == Some("Adaptability") {
        200
    } else {
        stab
    }
}

fn type_damage_modifier_percent(context: &MoveContext<'_>, move_type: Type) -> u16 {
    combined_type_modifier_percent(context.snapshot, move_type, context.defender.dex)
}

fn has_nonvolatile_status(pokemon: &BattlePokemon) -> bool {
    pokemon.status_condition.is_some()
}

fn is_poisoned(pokemon: &BattlePokemon) -> bool {
    matches!(
        pokemon.status_condition,
        Some(crate::StatusCondition::Poison) | Some(crate::StatusCondition::Toxic { .. })
    )
}

fn is_at_or_below_third_hp(pokemon: &BattlePokemon) -> bool {
    u32::from(pokemon.current_hp) * 3 <= u32::from(pokemon.max_hp)
}

fn is_at_or_below_half_hp(pokemon: &BattlePokemon) -> bool {
    u32::from(pokemon.current_hp) * 2 <= u32::from(pokemon.max_hp)
}

fn is_at_full_hp(pokemon: &BattlePokemon) -> bool {
    pokemon.current_hp == pokemon.max_hp
}

fn ability_power_modifier_percent(context: &MoveContext<'_>) -> u16 {
    let mut modifier = 100;
    let base_power = context.move_data.power.unwrap_or(0);
    let move_type = effective_move_type(context);

    if attacker_ability_name(context) == Some("Technician") && base_power <= 60 {
        modifier = modifier * 150 / 100;
    }

    match (attacker_ability_name(context), move_type) {
        (Some("Blaze"), Type::Fire) if is_at_or_below_third_hp(context.attacker.battle) => {
            modifier = modifier * 150 / 100;
        }
        (Some("Overgrow"), Type::Grass) if is_at_or_below_third_hp(context.attacker.battle) => {
            modifier = modifier * 150 / 100;
        }
        (Some("Swarm"), Type::Bug) if is_at_or_below_third_hp(context.attacker.battle) => {
            modifier = modifier * 150 / 100;
        }
        (Some("Torrent"), Type::Water) if is_at_or_below_third_hp(context.attacker.battle) => {
            modifier = modifier * 150 / 100;
        }
        _ => {}
    }

    modifier
}

fn offensive_stat_modifier_percent(context: &MoveContext<'_>) -> u16 {
    let move_type = effective_move_type(context);
    let is_physical = uses_physical_stats(
        context.move_data.generation,
        move_type,
        context.move_data.is_physical,
    );

    let mut modifier = 100;
    match attacker_item_name(context) {
        Some("Choice Band") if is_physical => modifier = modifier * 150 / 100,
        Some("Choice Specs") if !is_physical => modifier = modifier * 150 / 100,
        _ => {}
    }

    match attacker_ability_name(context) {
        Some("Defeatist") if is_at_or_below_half_hp(context.attacker.battle) => {
            modifier = modifier * 50 / 100;
        }
        Some("Solar Power")
            if !is_physical && matches!(context.weather, Some(Weather::HarshSunlight { .. })) =>
        {
            modifier = modifier * 150 / 100;
        }
        Some("Guts") if is_physical && has_nonvolatile_status(context.attacker.battle) => {
            modifier = modifier * 150 / 100;
        }
        Some("Huge Power") | Some("Pure Power") if is_physical => {
            modifier = modifier * 200 / 100;
        }
        Some("Toxic Boost") if is_physical && is_poisoned(context.attacker.battle) => {
            modifier = modifier * 150 / 100;
        }
        _ => {}
    }

    modifier
}

fn defensive_stat_modifier_percent(context: &MoveContext<'_>) -> u16 {
    let move_type = effective_move_type(context);
    let is_physical = uses_physical_stats(
        context.move_data.generation,
        move_type,
        context.move_data.is_physical,
    );

    let mut modifier = 100;
    if defender_item_name(context) == Some("Assault Vest") && !is_physical {
        modifier = modifier * 150 / 100;
    }

    match defender_ability_name(context) {
        Some("Fur Coat") if is_physical => modifier = modifier * 200 / 100,
        Some("Marvel Scale") if is_physical && has_nonvolatile_status(context.defender.battle) => {
            modifier = modifier * 150 / 100;
        }
        _ => {}
    }

    modifier
}

fn is_ability_damage_immune(context: &MoveContext<'_>) -> bool {
    matches!(
        (defender_ability_name(context), effective_move_type(context)),
        (Some("Levitate"), Type::Ground)
            | (Some("Lightning Rod"), Type::Electric)
            | (Some("Sap Sipper"), Type::Grass)
            | (Some("Storm Drain"), Type::Water)
            | (Some("Water Absorb"), Type::Water)
            | (Some("Volt Absorb"), Type::Electric)
            | (Some("Flash Fire"), Type::Fire)
    )
}

fn final_damage_modifier_percent(context: &MoveContext<'_>, type_modifier: u16) -> u16 {
    let mut modifier = 100u16;
    let move_type = effective_move_type(context);

    if attacker_item_name(context) == Some("Life Orb") {
        modifier = modifier * 129 / 100;
    }
    if attacker_item_name(context) == Some("Expert Belt") && type_modifier > 100 {
        modifier = modifier * 119 / 100;
    }
    if attacker_ability_name(context) == Some("Tinted Lens") && type_modifier < 100 {
        modifier *= 2;
    }

    match defender_ability_name(context) {
        Some("Filter") if type_modifier > 100 => modifier = modifier * 75 / 100,
        Some("Ice Scales")
            if !uses_physical_stats(
                context.move_data.generation,
                move_type,
                context.move_data.is_physical,
            ) =>
        {
            modifier = modifier * 50 / 100;
        }
        Some("Multiscale") if is_at_full_hp(context.defender.battle) => {
            modifier = modifier * 50 / 100;
        }
        _ => {}
    }

    modifier
}

fn thick_fat_final_modifier(context: &MoveContext<'_>) -> Option<u32> {
    match (defender_ability_name(context), effective_move_type(context)) {
        (Some("Thick Fat"), Type::Fire | Type::Ice) => Some(2048),
        _ => None,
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

fn terrain_power_modifier_percent(context: &MoveContext<'_>) -> u16 {
    let move_type = effective_move_type(context);
    match context.terrain {
        Some(crate::Terrain::Grassy { .. })
            if move_type == Type::Grass && is_grounded(context.attacker.dex) =>
        {
            grassy_or_electric_terrain_boost(context.move_data.generation)
        }
        Some(crate::Terrain::Electric { .. })
            if move_type == Type::Electric && is_grounded(context.attacker.dex) =>
        {
            grassy_or_electric_terrain_boost(context.move_data.generation)
        }
        Some(crate::Terrain::Psychic { .. })
            if move_type == Type::Psychic && is_grounded(context.attacker.dex) =>
        {
            psychic_terrain_boost(context.move_data.generation)
        }
        Some(crate::Terrain::Misty { .. })
            if move_type == Type::Dragon && is_grounded(context.defender.dex) =>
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

fn weather_damage_modifier_percent(context: &MoveContext<'_>) -> u16 {
    let move_type = effective_move_type(context);
    match context.weather {
        Some(Weather::Rain { .. }) => match move_type {
            Type::Water => 150,
            Type::Fire => 50,
            _ => 100,
        },
        Some(Weather::HarshSunlight { .. }) => match move_type {
            Type::Fire => 150,
            Type::Water => 50,
            _ => 100,
        },
        _ => 100,
    }
}

fn weather_defensive_stat_modifier_percent(context: &MoveContext<'_>) -> u16 {
    let move_type = effective_move_type(context);
    if matches!(context.weather, Some(Weather::Sandstorm { .. }))
        && matches!(
            context.move_data.generation,
            Generation::Gen4
                | Generation::Gen5
                | Generation::Gen6
                | Generation::Gen7
                | Generation::Gen8
                | Generation::Gen9
        )
        && !uses_physical_stats(
            context.move_data.generation,
            move_type,
            context.move_data.is_physical,
        )
        && is_rock_type(context.defender.dex)
    {
        150
    } else {
        100
    }
}

fn is_rock_type(pokemon: &PokemonData) -> bool {
    pokemon.primary_type == Type::Rock || pokemon.secondary_type == Some(Type::Rock)
}

fn apply_stage(base: u32, stage: i8) -> u32 {
    apply_stage_ratio(base, stage).max(1)
}

fn battle_non_hp_stat(generation: Generation, base: u16, iv: u16, ev: u16, level: u8) -> u16 {
    match generation {
        Generation::Gen1 | Generation::Gen2 => {
            let base = u32::from(base);
            let dv = u32::from(iv.min(31) / 2);
            let stat_exp = u32::from(ev.min(252));
            let level = u32::from(level.max(1));
            let stat_exp_term = integer_sqrt(stat_exp).min(255) / 4;
            saturate_u16((((base + dv) * 2 + stat_exp_term + 63) * level) / 100 + 5)
        }
        Generation::Gen3
        | Generation::Gen4
        | Generation::Gen5
        | Generation::Gen6
        | Generation::Gen7
        | Generation::Gen8
        | Generation::Gen9 => calculate_non_hp_stat(base, iv, ev, level),
    }
}

fn base_damage_components(context: &MoveContext<'_>) -> (u32, u32) {
    let power = effective_power(context);
    let attack = apply_stage(
        u32::from(offensive_stat(context)),
        offensive_stage_for_damage(context),
    );
    let defense = apply_stage(
        u32::from(defensive_stat(context)),
        defensive_stage_for_damage(context),
    )
    .max(1);

    if power == 0 {
        return (0, 0);
    }

    let level = u32::from(context.attacker.battle.level.max(1));
    let raw = (((2 * level) / 5 + 2) * power * attack) / defense / 50;
    (raw, raw.saturating_add(2))
}

fn critical_hit_modifier_percent(context: &MoveContext<'_>) -> u16 {
    if !context.is_critical_hit {
        return 100;
    }

    match context.move_data.generation {
        Generation::Gen1
        | Generation::Gen2
        | Generation::Gen3
        | Generation::Gen4
        | Generation::Gen5 => 200,
        Generation::Gen6 | Generation::Gen7 | Generation::Gen8 | Generation::Gen9 => 150,
    }
}

fn integer_sqrt(value: u32) -> u32 {
    let mut x = value;
    let mut y = x.div_ceil(2);
    while y < x {
        x = y;
        y = (x + value / x) / 2;
    }
    x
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{StatStages, StatusCondition};
    use rp_core::{AbilityId, MoveId, PokemonId, SpeciesId, VersionGroup};
    use rp_pokemon::{AbilityData, TypeMatchup};

    #[test]
    fn rain_boosts_water_damage_and_reduces_fire_damage() {
        let no_weather_water = basic_move_outcome(sample_context(
            Generation::Gen3,
            Type::Water,
            Type::Water,
            Type::Normal,
            false,
            None,
        ));
        let rain_water = basic_move_outcome(sample_context(
            Generation::Gen3,
            Type::Water,
            Type::Water,
            Type::Normal,
            false,
            Some(Weather::Rain { turns_remaining: 5 }),
        ));
        let no_weather_fire = basic_move_outcome(sample_context(
            Generation::Gen3,
            Type::Fire,
            Type::Fire,
            Type::Normal,
            false,
            None,
        ));
        let rain_fire = basic_move_outcome(sample_context(
            Generation::Gen3,
            Type::Fire,
            Type::Fire,
            Type::Normal,
            false,
            Some(Weather::Rain { turns_remaining: 5 }),
        ));

        assert!(rain_water.damage.max > no_weather_water.damage.max);
        assert!(rain_fire.damage.max < no_weather_fire.damage.max);
    }

    #[test]
    fn harsh_sunlight_boosts_fire_damage_and_reduces_water_damage() {
        let no_weather_fire = basic_move_outcome(sample_context(
            Generation::Gen3,
            Type::Fire,
            Type::Fire,
            Type::Normal,
            false,
            None,
        ));
        let sun_fire = basic_move_outcome(sample_context(
            Generation::Gen3,
            Type::Fire,
            Type::Fire,
            Type::Normal,
            false,
            Some(Weather::HarshSunlight { turns_remaining: 5 }),
        ));
        let no_weather_water = basic_move_outcome(sample_context(
            Generation::Gen3,
            Type::Water,
            Type::Water,
            Type::Normal,
            false,
            None,
        ));
        let sun_water = basic_move_outcome(sample_context(
            Generation::Gen3,
            Type::Water,
            Type::Water,
            Type::Normal,
            false,
            Some(Weather::HarshSunlight { turns_remaining: 5 }),
        ));

        assert!(sun_fire.damage.max > no_weather_fire.damage.max);
        assert!(sun_water.damage.max < no_weather_water.damage.max);
    }

    #[test]
    fn sandstorm_boosts_rock_special_defense_for_special_moves() {
        let no_weather = basic_move_outcome(sample_context(
            Generation::Gen4,
            Type::Water,
            Type::Water,
            Type::Rock,
            false,
            None,
        ));
        let sandstorm = basic_move_outcome(sample_context(
            Generation::Gen4,
            Type::Water,
            Type::Water,
            Type::Rock,
            false,
            Some(Weather::Sandstorm { turns_remaining: 5 }),
        ));

        assert!(sandstorm.damage.max < no_weather.damage.max);
    }

    #[test]
    fn sandstorm_does_not_boost_rock_defense_for_physical_moves() {
        let no_weather = basic_move_outcome(sample_context(
            Generation::Gen4,
            Type::Rock,
            Type::Rock,
            Type::Rock,
            true,
            None,
        ));
        let sandstorm = basic_move_outcome(sample_context(
            Generation::Gen4,
            Type::Rock,
            Type::Rock,
            Type::Rock,
            true,
            Some(Weather::Sandstorm { turns_remaining: 5 }),
        ));

        assert_eq!(sandstorm.damage, no_weather.damage);
    }

    #[test]
    fn rain_makes_thunder_and_hurricane_always_hit() {
        let thunder = reported_accuracy(&sample_named_context(
            "thunder",
            80,
            70,
            Generation::Gen3,
            Type::Electric,
            Type::Electric,
            Type::Normal,
            false,
            Some(Weather::Rain { turns_remaining: 5 }),
        ));
        let hurricane = reported_accuracy(&sample_named_context(
            "hurricane",
            80,
            70,
            Generation::Gen5,
            Type::Flying,
            Type::Flying,
            Type::Normal,
            false,
            Some(Weather::Rain { turns_remaining: 5 }),
        ));

        assert_eq!(thunder, Accuracy::always_hits());
        assert_eq!(hurricane, Accuracy::always_hits());
    }

    #[test]
    fn harsh_sunlight_reduces_thunder_and_hurricane_accuracy() {
        let thunder = reported_accuracy(&sample_named_context(
            "thunder",
            80,
            70,
            Generation::Gen3,
            Type::Electric,
            Type::Electric,
            Type::Normal,
            false,
            Some(Weather::HarshSunlight { turns_remaining: 5 }),
        ));
        let hurricane = reported_accuracy(&sample_named_context(
            "hurricane",
            80,
            70,
            Generation::Gen5,
            Type::Flying,
            Type::Flying,
            Type::Normal,
            false,
            Some(Weather::HarshSunlight { turns_remaining: 5 }),
        ));

        assert_eq!(thunder, Accuracy::chance(50));
        assert_eq!(hurricane, Accuracy::chance(50));
    }

    #[test]
    fn hail_makes_blizzard_always_hit() {
        let blizzard = reported_accuracy(&sample_named_context(
            "blizzard",
            80,
            70,
            Generation::Gen3,
            Type::Ice,
            Type::Ice,
            Type::Normal,
            false,
            Some(Weather::Hail { turns_remaining: 5 }),
        ));

        assert_eq!(blizzard, Accuracy::always_hits());
    }

    #[test]
    fn rain_reduces_solar_beam_damage() {
        let no_weather = basic_move_outcome(sample_named_context(
            "solar beam",
            80,
            100,
            Generation::Gen3,
            Type::Grass,
            Type::Grass,
            Type::Normal,
            false,
            None,
        ));
        let rain = basic_move_outcome(sample_named_context(
            "solar beam",
            80,
            100,
            Generation::Gen3,
            Type::Grass,
            Type::Grass,
            Type::Normal,
            false,
            Some(Weather::Rain { turns_remaining: 5 }),
        ));

        assert!(rain.damage.max < no_weather.damage.max);
    }

    #[test]
    fn harsh_sunlight_does_not_reduce_solar_beam_damage() {
        let no_weather = basic_move_outcome(sample_named_context(
            "solar beam",
            80,
            100,
            Generation::Gen3,
            Type::Grass,
            Type::Grass,
            Type::Normal,
            false,
            None,
        ));
        let sunlight = basic_move_outcome(sample_named_context(
            "solar beam",
            80,
            100,
            Generation::Gen3,
            Type::Grass,
            Type::Grass,
            Type::Normal,
            false,
            Some(Weather::HarshSunlight { turns_remaining: 5 }),
        ));

        assert_eq!(sunlight.damage, no_weather.damage);
    }

    #[test]
    fn hail_reduces_solar_blade_damage() {
        let no_weather = basic_move_outcome(sample_named_context(
            "solar blade",
            80,
            100,
            Generation::Gen7,
            Type::Grass,
            Type::Grass,
            Type::Normal,
            true,
            None,
        ));
        let hail = basic_move_outcome(sample_named_context(
            "solar blade",
            80,
            100,
            Generation::Gen7,
            Type::Grass,
            Type::Grass,
            Type::Normal,
            true,
            Some(Weather::Hail { turns_remaining: 5 }),
        ));

        assert!(hail.damage.max < no_weather.damage.max);
    }

    #[test]
    fn rain_turns_weather_ball_into_a_boosted_water_move() {
        let weather_ball = basic_move_outcome(sample_named_context(
            "weather ball",
            50,
            100,
            Generation::Gen3,
            Type::Normal,
            Type::Normal,
            Type::Normal,
            false,
            Some(Weather::Rain { turns_remaining: 5 }),
        ));
        let water_move = basic_move_outcome(sample_named_context(
            "sample-water-move",
            100,
            100,
            Generation::Gen3,
            Type::Water,
            Type::Normal,
            Type::Normal,
            false,
            Some(Weather::Rain { turns_remaining: 5 }),
        ));

        assert_eq!(weather_ball.damage, water_move.damage);
    }

    #[test]
    fn harsh_sunlight_turns_weather_ball_into_a_boosted_fire_move() {
        let weather_ball = basic_move_outcome(sample_named_context(
            "weather ball",
            50,
            100,
            Generation::Gen3,
            Type::Normal,
            Type::Normal,
            Type::Normal,
            false,
            Some(Weather::HarshSunlight { turns_remaining: 5 }),
        ));
        let fire_move = basic_move_outcome(sample_named_context(
            "sample-fire-move",
            100,
            100,
            Generation::Gen3,
            Type::Fire,
            Type::Normal,
            Type::Normal,
            false,
            Some(Weather::HarshSunlight { turns_remaining: 5 }),
        ));

        assert_eq!(weather_ball.damage, fire_move.damage);
    }

    #[test]
    fn snow_turns_weather_ball_into_a_boosted_ice_move() {
        let weather_ball = basic_move_outcome(sample_named_context(
            "weather ball",
            50,
            100,
            Generation::Gen9,
            Type::Normal,
            Type::Normal,
            Type::Normal,
            false,
            Some(Weather::Snow { turns_remaining: 5 }),
        ));
        let ice_move = basic_move_outcome(sample_named_context(
            "sample-ice-move",
            100,
            100,
            Generation::Gen9,
            Type::Ice,
            Type::Normal,
            Type::Normal,
            false,
            Some(Weather::Snow { turns_remaining: 5 }),
        ));

        assert_eq!(weather_ball.damage, ice_move.damage);
    }

    #[test]
    fn toxic_boost_is_visible_in_modifier_lookup() {
        let context = sample_named_context_with_attacker_ability(
            "tackle",
            35,
            100,
            Generation::Gen5,
            Type::Normal,
            Type::Normal,
            Type::Normal,
            true,
            None,
            Some((
                AbilityId::new(1),
                "Toxic Boost",
                Some(StatusCondition::Poison),
            )),
        );

        assert_eq!(attacker_ability_name(&context), Some("Toxic Boost"));
        assert!(is_poisoned(context.attacker.battle));
        assert_eq!(final_damage_modifier_percent(&context, 100), 100);
    }

    #[test]
    fn toxic_boost_increases_local_damage() {
        let baseline = basic_move_outcome(sample_named_context(
            "tackle",
            35,
            100,
            Generation::Gen5,
            Type::Normal,
            Type::Normal,
            Type::Normal,
            true,
            None,
        ));
        let boosted = basic_move_outcome(sample_named_context_with_attacker_ability(
            "tackle",
            35,
            100,
            Generation::Gen5,
            Type::Normal,
            Type::Normal,
            Type::Normal,
            true,
            None,
            Some((
                AbilityId::new(1),
                "Toxic Boost",
                Some(StatusCondition::Poison),
            )),
        ));

        assert!(boosted.damage.min > baseline.damage.min);
        assert!(boosted.damage.max > baseline.damage.max);
    }

    #[test]
    fn critical_hits_increase_damage_for_simple_gen4_case() {
        let normal = basic_move_outcome(sample_named_context(
            "tackle",
            80,
            100,
            Generation::Gen4,
            Type::Normal,
            Type::Normal,
            Type::Normal,
            true,
            None,
        ));
        let critical = basic_move_outcome(sample_named_critical_hit_context(
            "tackle",
            80,
            100,
            Generation::Gen4,
            Type::Normal,
            Type::Normal,
            Type::Normal,
            true,
            None,
        ));

        assert!(critical.damage.min > normal.damage.min);
        assert!(critical.damage.max > normal.damage.max);
    }

    #[test]
    fn critical_hits_ignore_negative_attack_stages_and_positive_defense_stages() {
        let disadvantaged = basic_move_outcome(sample_named_context_with_stages(
            "tackle",
            Generation::Gen4,
            StatStages {
                attack: -2,
                ..StatStages::default()
            },
            StatStages {
                defense: 2,
                ..StatStages::default()
            },
        ));
        let critical = basic_move_outcome(sample_named_critical_hit_context_with_stages(
            "tackle",
            Generation::Gen4,
            StatStages {
                attack: -2,
                ..StatStages::default()
            },
            StatStages {
                defense: 2,
                ..StatStages::default()
            },
        ));

        assert!(critical.damage.min > disadvantaged.damage.min);
        assert!(critical.damage.max > disadvantaged.damage.max);
    }

    fn sample_context(
        generation: Generation,
        move_type: Type,
        attacker_type: Type,
        defender_type: Type,
        is_physical: bool,
        weather: Option<Weather>,
    ) -> MoveContext<'static> {
        sample_named_context(
            "sample-move",
            80,
            100,
            generation,
            move_type,
            attacker_type,
            defender_type,
            is_physical,
            weather,
        )
    }

    fn sample_named_context(
        move_name: &str,
        move_power: u16,
        move_accuracy: u8,
        generation: Generation,
        move_type: Type,
        attacker_type: Type,
        defender_type: Type,
        is_physical: bool,
        weather: Option<Weather>,
    ) -> MoveContext<'static> {
        sample_named_context_with_flags(
            move_name,
            move_power,
            move_accuracy,
            generation,
            move_type,
            attacker_type,
            defender_type,
            is_physical,
            weather,
            None,
            StatStages::default(),
            StatStages::default(),
            false,
        )
    }

    fn sample_named_critical_hit_context(
        move_name: &str,
        move_power: u16,
        move_accuracy: u8,
        generation: Generation,
        move_type: Type,
        attacker_type: Type,
        defender_type: Type,
        is_physical: bool,
        weather: Option<Weather>,
    ) -> MoveContext<'static> {
        sample_named_context_with_flags(
            move_name,
            move_power,
            move_accuracy,
            generation,
            move_type,
            attacker_type,
            defender_type,
            is_physical,
            weather,
            None,
            StatStages::default(),
            StatStages::default(),
            true,
        )
    }

    fn sample_named_context_with_stages(
        move_name: &str,
        generation: Generation,
        attacker_stages: StatStages,
        defender_stages: StatStages,
    ) -> MoveContext<'static> {
        sample_named_context_with_flags(
            move_name,
            80,
            100,
            generation,
            Type::Normal,
            Type::Normal,
            Type::Normal,
            true,
            None,
            None,
            attacker_stages,
            defender_stages,
            false,
        )
    }

    fn sample_named_critical_hit_context_with_stages(
        move_name: &str,
        generation: Generation,
        attacker_stages: StatStages,
        defender_stages: StatStages,
    ) -> MoveContext<'static> {
        sample_named_context_with_flags(
            move_name,
            80,
            100,
            generation,
            Type::Normal,
            Type::Normal,
            Type::Normal,
            true,
            None,
            None,
            attacker_stages,
            defender_stages,
            true,
        )
    }

    fn sample_named_context_with_attacker_ability(
        move_name: &str,
        move_power: u16,
        move_accuracy: u8,
        generation: Generation,
        move_type: Type,
        attacker_type: Type,
        defender_type: Type,
        is_physical: bool,
        weather: Option<Weather>,
        attacker_ability: Option<(AbilityId, &str, Option<StatusCondition>)>,
    ) -> MoveContext<'static> {
        sample_named_context_with_flags(
            move_name,
            move_power,
            move_accuracy,
            generation,
            move_type,
            attacker_type,
            defender_type,
            is_physical,
            weather,
            attacker_ability,
            StatStages::default(),
            StatStages::default(),
            false,
        )
    }

    fn sample_named_context_with_flags(
        move_name: &str,
        move_power: u16,
        move_accuracy: u8,
        generation: Generation,
        move_type: Type,
        attacker_type: Type,
        defender_type: Type,
        is_physical: bool,
        weather: Option<Weather>,
        attacker_ability: Option<(AbilityId, &str, Option<StatusCondition>)>,
        attacker_stages: StatStages,
        defender_stages: StatStages,
        is_critical_hit: bool,
    ) -> MoveContext<'static> {
        let (ability_ids, abilities) = match attacker_ability {
            Some((ability_id, ability_name, _)) => (
                vec![ability_id],
                vec![AbilityData {
                    id: ability_id,
                    name: String::from(ability_name),
                    generation,
                    is_main_series: true,
                    short_effect: None,
                    pokemon_ids: vec![PokemonId::new(1)],
                }],
            ),
            None => (vec![], vec![]),
        };
        let snapshot = Box::leak(Box::new(DexSnapshot {
            pokemon: vec![
                PokemonData {
                    id: PokemonId::new(1),
                    species_id: SpeciesId::new(1),
                    name: String::from("attacker"),
                    generation,
                    version_group: VersionGroup::new(generation, "emerald"),
                    primary_type: attacker_type,
                    secondary_type: None,
                    ability_ids,
                    item_ids: vec![],
                    base_stats: rp_pokemon::BaseStats::default(),
                },
                PokemonData {
                    id: PokemonId::new(2),
                    species_id: SpeciesId::new(2),
                    name: String::from("defender"),
                    generation,
                    version_group: VersionGroup::new(generation, "emerald"),
                    primary_type: defender_type,
                    secondary_type: None,
                    ability_ids: vec![],
                    item_ids: vec![],
                    base_stats: rp_pokemon::BaseStats::default(),
                },
            ],
            moves: vec![MoveData {
                id: MoveId::new(1),
                name: String::from(move_name),
                generation,
                version_group: VersionGroup::new(generation, "emerald"),
                power: Some(move_power),
                accuracy: Some(move_accuracy),
                priority: 0,
                target_key: String::from("selected-pokemon"),
                short_effect: None,
                move_type,
                is_physical,
                pp: 0,
                crit_rate: 0,
                flags: Vec::new(),
            }],
            type_chart: vec![TypeMatchup {
                attacking_type: move_type,
                defending_type: defender_type,
                modifier_percent: 100,
            }],
            abilities,
            ..DexSnapshot::default()
        }));
        let mut attacker_battle = BattlePokemon::new(PokemonId::new(1), 100);
        if let Some((ability_id, _, status_condition)) = attacker_ability {
            attacker_battle = attacker_battle.with_ability(ability_id);
            if let Some(status_condition) = status_condition {
                attacker_battle = attacker_battle.with_status_condition(status_condition);
            }
        }
        attacker_battle = attacker_battle.with_stat_stages(attacker_stages);
        let attacker_battle = Box::leak(Box::new(attacker_battle));
        let defender_battle = Box::leak(Box::new(
            BattlePokemon::new(PokemonId::new(2), 100).with_stat_stages(defender_stages),
        ));

        MoveContext {
            snapshot,
            attacker: MoveContextPokemon {
                side: Side::Left,
                dex: &snapshot.pokemon[0],
                battle: attacker_battle,
            },
            defender: MoveContextPokemon {
                side: Side::Right,
                dex: &snapshot.pokemon[1],
                battle: defender_battle,
            },
            move_data: &snapshot.moves[0],
            is_critical_hit,
            terrain: None,
            weather: weather
                .map(Box::new)
                .map(Box::leak)
                .map(|weather| weather as &Weather),
        }
    }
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

fn apply_fixed_modifier(value: u32, modifier: u32) -> u32 {
    (value * modifier + 2048) / 4096
}

fn saturate_u16(value: u32) -> u16 {
    u16::try_from(value).unwrap_or(u16::MAX)
}

fn saturate_u8(value: u32) -> u8 {
    u8::try_from(value).unwrap_or(u8::MAX)
}
