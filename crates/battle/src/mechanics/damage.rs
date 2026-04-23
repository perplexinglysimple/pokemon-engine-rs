use rp_core::Generation;
use rp_pokemon::{
    calculate_non_hp_stat, combined_type_modifier_percent, same_type_attack_bonus_percent,
    DexSnapshot, PokemonData, Type,
};

use crate::{BattlePokemon, MoveContext, Weather};

use super::{
    apply_fixed_modifier, apply_fraction, apply_percent, apply_stage_ratio, is_grounded,
    nonzero_or, DamageRange,
};

pub(super) fn damage_range(context: &MoveContext<'_>) -> DamageRange {
    if is_ability_damage_immune(context) {
        return DamageRange { min: 0, max: 0 };
    }

    let mut min = u16::MAX;
    let mut max = 0u16;
    for roll in damage_rolls(context.move_data.generation) {
        let value = damage_for_known_roll(context, roll);
        min = min.min(value);
        max = max.max(value);
    }

    if min == u16::MAX {
        DamageRange { min: 0, max: 0 }
    } else {
        DamageRange { min, max }
    }
}

pub(super) fn damage_for_roll(context: &MoveContext<'_>, roll: u16) -> u16 {
    if is_ability_damage_immune(context) {
        return 0;
    }

    damage_for_known_roll(
        context,
        DamageRoll {
            numerator: u32::from(roll),
            denominator: damage_roll_denominator(context.move_data.generation),
        },
    )
}

fn damage_for_known_roll(context: &MoveContext<'_>, roll: DamageRoll) -> u16 {
    let move_type = effective_move_type(context);
    let weather = weather_damage_modifier_percent(context);
    let stab = stab_modifier_percent(context, move_type);
    let type_modifier = type_damage_modifier_percent(context, move_type);
    let burn = is_burned_physical_attacker(context);
    let (raw_base_damage, base_damage) = base_damage_components(context);
    let final_modifier = final_damage_modifier_percent(context, type_modifier);
    let thick_fat_modifier = thick_fat_final_modifier(context);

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
    saturate_u16(value)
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

pub(super) fn attacker_ability_name<'a>(context: &'a MoveContext<'a>) -> Option<&'a str> {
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

pub(super) fn is_poisoned(pokemon: &BattlePokemon) -> bool {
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

pub(super) fn final_damage_modifier_percent(context: &MoveContext<'_>, type_modifier: u16) -> u16 {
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

pub(super) fn damage_roll_denominator(generation: Generation) -> u32 {
    match generation {
        Generation::Gen1 | Generation::Gen2 => 255,
        Generation::Gen3
        | Generation::Gen4
        | Generation::Gen5
        | Generation::Gen6
        | Generation::Gen7
        | Generation::Gen8
        | Generation::Gen9 => 100,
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

fn saturate_u16(value: u32) -> u16 {
    u16::try_from(value).unwrap_or(u16::MAX)
}
