use crate::{dex::Nature, dex::StatKind, DexSnapshot, PokemonData, Type};

pub fn calculate_hp_stat(base: u16, iv: u16, ev: u16, level: u8) -> u16 {
    if base == 1 {
        return 1;
    }

    let scaled = scaled_stat_component(base, iv, ev, level);
    saturate_u16(scaled + u32::from(level) + 10)
}

pub fn calculate_non_hp_stat(base: u16, iv: u16, ev: u16, level: u8) -> u16 {
    let scaled = scaled_stat_component(base, iv, ev, level);
    saturate_u16(scaled + 5)
}

pub fn type_modifier_percent(
    snapshot: &DexSnapshot,
    attacking_type: Type,
    defending_type: Type,
) -> u16 {
    snapshot
        .type_chart
        .iter()
        .find(|entry| {
            entry.attacking_type == attacking_type && entry.defending_type == defending_type
        })
        .map(|entry| entry.modifier_percent)
        .unwrap_or(100)
}

pub fn combined_type_modifier_percent(
    snapshot: &DexSnapshot,
    attacking_type: Type,
    defender: &PokemonData,
) -> u16 {
    let primary = u32::from(type_modifier_percent(
        snapshot,
        attacking_type,
        defender.primary_type,
    ));
    let secondary = defender
        .secondary_type
        .map(|secondary_type| {
            u32::from(type_modifier_percent(
                snapshot,
                attacking_type,
                secondary_type,
            ))
        })
        .unwrap_or(100);

    saturate_u16((primary * secondary) / 100)
}

/// Applies a nature modifier to a calculated stat value.
pub fn apply_nature_modifier(stat: u16, nature: Nature, kind: StatKind) -> u16 {
    let modifier = u32::from(nature.modifier(kind));
    saturate_u16((u32::from(stat) * modifier) / 100)
}

pub fn same_type_attack_bonus_percent(move_type: Type, attacker: &PokemonData) -> u16 {
    if attacker.primary_type == move_type || attacker.secondary_type == Some(move_type) {
        150
    } else {
        100
    }
}

fn scaled_stat_component(base: u16, iv: u16, ev: u16, level: u8) -> u32 {
    let base = u32::from(base);
    let iv = u32::from(iv.min(31));
    let ev = u32::from(ev.min(252));
    let level = u32::from(level.max(1));

    (((2 * base) + iv + (ev / 4)) * level) / 100
}

fn saturate_u16(value: u32) -> u16 {
    u16::try_from(value).unwrap_or(u16::MAX)
}

#[cfg(test)]
mod tests {
    use rp_core::{AbilityId, Generation, ItemId, PokemonId, SpeciesId, VersionGroup};

    use crate::{
        dex::BaseStats, dex::Nature, dex::StatKind, DexSnapshot, PokemonData, Type, TypeMatchup,
    };

    use super::{
        apply_nature_modifier, calculate_hp_stat, calculate_non_hp_stat,
        combined_type_modifier_percent, same_type_attack_bonus_percent, type_modifier_percent,
    };

    #[test]
    fn calculates_standard_stats() {
        assert_eq!(calculate_hp_stat(78, 31, 252, 50), 185);
        assert_eq!(calculate_non_hp_stat(84, 31, 252, 50), 136);
    }

    #[test]
    fn combines_dual_type_matchups() {
        let snapshot = DexSnapshot {
            type_chart: vec![
                TypeMatchup {
                    attacking_type: Type::Grass,
                    defending_type: Type::Water,
                    modifier_percent: 200,
                },
                TypeMatchup {
                    attacking_type: Type::Grass,
                    defending_type: Type::Poison,
                    modifier_percent: 50,
                },
            ],
            ..DexSnapshot::default()
        };
        let defender = sample_pokemon(Type::Water, Some(Type::Poison));

        assert_eq!(
            type_modifier_percent(&snapshot, Type::Grass, Type::Water),
            200
        );
        assert_eq!(
            combined_type_modifier_percent(&snapshot, Type::Grass, &defender),
            100
        );
    }

    #[test]
    fn reports_stab_percent() {
        let attacker = sample_pokemon(Type::Grass, Some(Type::Poison));

        assert_eq!(same_type_attack_bonus_percent(Type::Grass, &attacker), 150);
        assert_eq!(same_type_attack_bonus_percent(Type::Fire, &attacker), 100);
    }

    #[test]
    fn nature_modifier_boosts_correct_stat() {
        assert_eq!(Nature::Adamant.modifier(StatKind::Attack), 110);
        assert_eq!(Nature::Adamant.modifier(StatKind::SpecialAttack), 90);
        assert_eq!(Nature::Adamant.modifier(StatKind::Defense), 100);
    }

    #[test]
    fn neutral_nature_gives_no_modifier() {
        for stat in [
            StatKind::Attack,
            StatKind::Defense,
            StatKind::SpecialAttack,
            StatKind::SpecialDefense,
            StatKind::Speed,
        ] {
            assert_eq!(Nature::Hardy.modifier(stat), 100);
            assert_eq!(Nature::Docile.modifier(stat), 100);
            assert_eq!(Nature::Serious.modifier(stat), 100);
            assert_eq!(Nature::Bashful.modifier(stat), 100);
            assert_eq!(Nature::Quirky.modifier(stat), 100);
        }
    }

    #[test]
    fn apply_nature_modifier_scales_stat_correctly() {
        let base = calculate_non_hp_stat(130, 31, 252, 100);
        let boosted = apply_nature_modifier(base, Nature::Modest, StatKind::SpecialAttack);
        let reduced = apply_nature_modifier(base, Nature::Modest, StatKind::Attack);
        assert!(boosted > base);
        assert!(reduced < base);
        assert_eq!(boosted, (u32::from(base) * 110 / 100) as u16);
        assert_eq!(reduced, (u32::from(base) * 90 / 100) as u16);
    }

    fn sample_pokemon(primary_type: Type, secondary_type: Option<Type>) -> PokemonData {
        PokemonData {
            id: PokemonId::new(1),
            species_id: SpeciesId::new(1),
            name: String::from("sample"),
            generation: Generation::Gen1,
            version_group: VersionGroup::new(Generation::Gen1, "red-blue"),
            primary_type,
            secondary_type,
            ability_ids: vec![AbilityId::new(1)],
            item_ids: vec![ItemId::new(1)],
            base_stats: BaseStats::default(),
        }
    }
}
