mod support;

use rp_battle::{
    mechanics::StubMechanics, BattlePokemon, BattleSideSetup, BattleState, BattleStyle, BattleTeam,
    FieldSlot, MoveOutcome, ReferenceCase, ReferenceEngine, Side, StatLine, StatStages,
    StatusCondition, TeamSlot,
};
use rp_core::{AbilityId, Generation, MechanicsFlavor, MoveId, PokemonId, SpeciesId, VersionGroup};
use rp_pokemon::{DexSnapshot, LearnsetEntry, MoveData, PokemonData, Type};

use support::{SmogonCalcRequest, SmogonField, SmogonMove, SmogonPokemon};

struct LocalReference;

impl ReferenceEngine for LocalReference {
    fn validate_move_case(&self, case: &ReferenceCase) -> MoveOutcome {
        case.expected
    }
}

#[test]
fn matches_smogon_calc_for_simple_gen4_damage_case() {
    let version_group = VersionGroup::new(Generation::Gen4, "diamond-pearl");
    let mechanics = StubMechanics::new(
        Generation::Gen4,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
    );
    let battle = BattleState::from_teams(
        support::load_battle_gen4_fixture(),
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(1), 120)
                .with_level(50)
                .with_moves([MoveId::new(3)])
                .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                .with_evs(StatLine::new(0, 252, 0, 0, 0, 0))
                .with_base_stats(StatLine::new(45, 49, 49, 65, 65, 45))]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(3), 151)
                .with_level(50)
                .with_moves([MoveId::new(4)])
                .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                .with_evs(StatLine::new(252, 0, 252, 0, 0, 0))
                .with_base_stats(StatLine::new(44, 48, 65, 50, 64, 43))]),
            TeamSlot::new(0),
        ),
    )
    .unwrap();

    let local = battle
        .validate_move_against_reference(
            &LocalReference,
            Side::Left,
            FieldSlot::new(0),
            MoveId::new(3),
        )
        .unwrap()
        .local;
    let smogon = support::smogon_damage_range(&SmogonCalcRequest {
        generation: 4,
        attacker: SmogonPokemon {
            name: String::from("Bulbasaur"),
            level: 50,
            ivs: StatLine::new(31, 31, 31, 31, 31, 31),
            evs: StatLine::new(0, 252, 0, 0, 0, 0),
            boosts: StatStages::default(),
            item: None,
            ability: None,
            status: None,
        },
        defender: SmogonPokemon {
            name: String::from("Squirtle"),
            level: 50,
            ivs: StatLine::new(31, 31, 31, 31, 31, 31),
            evs: StatLine::new(252, 0, 252, 0, 0, 0),
            boosts: StatStages::default(),
            item: None,
            ability: None,
            status: None,
        },
        move_data: SmogonMove {
            name: String::from("Tackle"),
        },
        field: None,
    });

    assert_eq!(local.damage, smogon);
}

#[test]
fn matches_smogon_calc_for_pre_split_special_move_damage() {
    let version_group = VersionGroup::new(Generation::Gen3, "emerald");
    let mechanics = StubMechanics::new(
        Generation::Gen3,
        MechanicsFlavor::CartridgeAccurate,
        version_group.clone(),
    );
    let battle = BattleState::from_teams(
        gen3_bite_fixture(),
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(229), 181)
                .with_level(50)
                .with_moves([MoveId::new(44)])
                .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                .with_evs(StatLine::new(0, 0, 0, 252, 0, 0))
                .with_base_stats(StatLine::new(75, 90, 50, 110, 80, 95))
                .with_status_condition(StatusCondition::Burn)]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(95), 141)
                .with_level(50)
                .with_moves([MoveId::new(33)])
                .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                .with_evs(StatLine::new(0, 0, 0, 0, 252, 0))
                .with_base_stats(StatLine::new(35, 45, 160, 30, 45, 70))]),
            TeamSlot::new(0),
        ),
    )
    .unwrap();

    let local = battle
        .validate_move_against_reference(
            &LocalReference,
            Side::Left,
            FieldSlot::new(0),
            MoveId::new(44),
        )
        .unwrap()
        .local;
    let smogon = support::smogon_damage_range(&SmogonCalcRequest {
        generation: 3,
        attacker: SmogonPokemon {
            name: String::from("Houndoom"),
            level: 50,
            ivs: StatLine::new(31, 31, 31, 31, 31, 31),
            evs: StatLine::new(0, 0, 0, 252, 0, 0),
            boosts: StatStages::default(),
            item: None,
            ability: None,
            status: Some(String::from("brn")),
        },
        defender: SmogonPokemon {
            name: String::from("Onix"),
            level: 50,
            ivs: StatLine::new(31, 31, 31, 31, 31, 31),
            evs: StatLine::new(0, 0, 0, 0, 252, 0),
            boosts: StatStages::default(),
            item: None,
            ability: None,
            status: None,
        },
        move_data: SmogonMove {
            name: String::from("Bite"),
        },
        field: None,
    });

    assert_eq!(local.damage, smogon);
}

#[test]
fn matches_smogon_calc_for_generation_aware_terrain_boost() {
    let version_group = VersionGroup::new(Generation::Gen8, "sword-shield");
    let mechanics = StubMechanics::new(
        Generation::Gen8,
        MechanicsFlavor::CartridgeAccurate,
        version_group.clone(),
    );
    let battle = BattleState::from_teams(
        gen8_grassy_glide_fixture(),
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(812), 176)
                .with_level(50)
                .with_moves([MoveId::new(803)])
                .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                .with_evs(StatLine::new(0, 252, 0, 0, 0, 0))
                .with_base_stats(StatLine::new(100, 125, 90, 60, 70, 85))]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(7), 151)
                .with_level(50)
                .with_moves([MoveId::new(33)])
                .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                .with_evs(StatLine::new(252, 0, 252, 0, 0, 0))
                .with_base_stats(StatLine::new(44, 48, 65, 50, 64, 43))]),
            TeamSlot::new(0),
        ),
    )
    .unwrap()
    .with_terrain(rp_battle::Terrain::Grassy { turns_remaining: 5 });

    let local = battle
        .validate_move_against_reference(
            &LocalReference,
            Side::Left,
            FieldSlot::new(0),
            MoveId::new(803),
        )
        .unwrap()
        .local;
    let smogon = support::smogon_damage_range(&SmogonCalcRequest {
        generation: 8,
        attacker: SmogonPokemon {
            name: String::from("Rillaboom"),
            level: 50,
            ivs: StatLine::new(31, 31, 31, 31, 31, 31),
            evs: StatLine::new(0, 252, 0, 0, 0, 0),
            boosts: StatStages::default(),
            item: None,
            ability: None,
            status: None,
        },
        defender: SmogonPokemon {
            name: String::from("Squirtle"),
            level: 50,
            ivs: StatLine::new(31, 31, 31, 31, 31, 31),
            evs: StatLine::new(252, 0, 252, 0, 0, 0),
            boosts: StatStages::default(),
            item: None,
            ability: None,
            status: None,
        },
        move_data: SmogonMove {
            name: String::from("Grassy Glide"),
        },
        field: Some(SmogonField {
            terrain: String::from("Grassy"),
        }),
    });

    assert_eq!(local.damage, smogon);
}

fn gen3_bite_fixture() -> DexSnapshot {
    DexSnapshot {
        pokemon: vec![
            PokemonData {
                id: PokemonId::new(229),
                species_id: SpeciesId::new(229),
                name: String::from("Houndoom"),
                generation: Generation::Gen3,
                version_group: VersionGroup::new(Generation::Gen3, "emerald"),
                primary_type: Type::Dark,
                secondary_type: Some(Type::Fire),
                ability_ids: vec![AbilityId::new(1)],
                item_ids: vec![],
            },
            PokemonData {
                id: PokemonId::new(95),
                species_id: SpeciesId::new(95),
                name: String::from("Onix"),
                generation: Generation::Gen3,
                version_group: VersionGroup::new(Generation::Gen3, "emerald"),
                primary_type: Type::Rock,
                secondary_type: Some(Type::Ground),
                ability_ids: vec![AbilityId::new(2)],
                item_ids: vec![],
            },
        ],
        moves: vec![
            MoveData {
                id: MoveId::new(44),
                name: String::from("Bite"),
                generation: Generation::Gen3,
                version_group: VersionGroup::new(Generation::Gen3, "emerald"),
                power: Some(60),
                accuracy: Some(100),
                move_type: Type::Dark,
                is_physical: true,
            },
            MoveData {
                id: MoveId::new(33),
                name: String::from("Tackle"),
                generation: Generation::Gen3,
                version_group: VersionGroup::new(Generation::Gen3, "emerald"),
                power: Some(35),
                accuracy: Some(95),
                move_type: Type::Normal,
                is_physical: true,
            },
        ],
        learnsets: vec![
            LearnsetEntry {
                pokemon_id: PokemonId::new(229),
                move_id: MoveId::new(44),
                version_group: VersionGroup::new(Generation::Gen3, "emerald"),
                learn_method_key: String::from("test"),
                level_learned_at: 1,
            },
            LearnsetEntry {
                pokemon_id: PokemonId::new(95),
                move_id: MoveId::new(33),
                version_group: VersionGroup::new(Generation::Gen3, "emerald"),
                learn_method_key: String::from("test"),
                level_learned_at: 1,
            },
        ],
        ..DexSnapshot::default()
    }
}

fn gen8_grassy_glide_fixture() -> DexSnapshot {
    DexSnapshot {
        pokemon: vec![
            PokemonData {
                id: PokemonId::new(812),
                species_id: SpeciesId::new(812),
                name: String::from("Rillaboom"),
                generation: Generation::Gen8,
                version_group: VersionGroup::new(Generation::Gen8, "sword-shield"),
                primary_type: Type::Grass,
                secondary_type: None,
                ability_ids: vec![AbilityId::new(3)],
                item_ids: vec![],
            },
            PokemonData {
                id: PokemonId::new(7),
                species_id: SpeciesId::new(7),
                name: String::from("Squirtle"),
                generation: Generation::Gen8,
                version_group: VersionGroup::new(Generation::Gen8, "sword-shield"),
                primary_type: Type::Water,
                secondary_type: None,
                ability_ids: vec![AbilityId::new(4)],
                item_ids: vec![],
            },
        ],
        moves: vec![
            MoveData {
                id: MoveId::new(803),
                name: String::from("Grassy Glide"),
                generation: Generation::Gen8,
                version_group: VersionGroup::new(Generation::Gen8, "sword-shield"),
                power: Some(70),
                accuracy: Some(100),
                move_type: Type::Grass,
                is_physical: true,
            },
            MoveData {
                id: MoveId::new(33),
                name: String::from("Tackle"),
                generation: Generation::Gen8,
                version_group: VersionGroup::new(Generation::Gen8, "sword-shield"),
                power: Some(40),
                accuracy: Some(100),
                move_type: Type::Normal,
                is_physical: true,
            },
        ],
        learnsets: vec![
            LearnsetEntry {
                pokemon_id: PokemonId::new(812),
                move_id: MoveId::new(803),
                version_group: VersionGroup::new(Generation::Gen8, "sword-shield"),
                learn_method_key: String::from("test"),
                level_learned_at: 1,
            },
            LearnsetEntry {
                pokemon_id: PokemonId::new(7),
                move_id: MoveId::new(33),
                version_group: VersionGroup::new(Generation::Gen8, "sword-shield"),
                learn_method_key: String::from("test"),
                level_learned_at: 1,
            },
        ],
        type_chart: vec![rp_pokemon::TypeMatchup {
            attacking_type: Type::Grass,
            defending_type: Type::Water,
            modifier_percent: 200,
        }],
        ..DexSnapshot::default()
    }
}
