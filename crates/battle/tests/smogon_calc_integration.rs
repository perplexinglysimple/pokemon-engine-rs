mod support;

use rp_battle::{
    mechanics::StubMechanics, BattlePokemon, BattleSideSetup, BattleState, BattleStyle, BattleTeam,
    FieldSlot, MoveOutcome, Probability, ReferenceCase, ReferenceEngine, Side, StatLine,
    StatStages, StatusCondition, TeamSlot, Terrain, Weather,
};
use rp_core::{AbilityId, Generation, MechanicsFlavor, MoveId, PokemonId, SpeciesId, VersionGroup};
use rp_pokemon::{
    calculate_hp_stat, AbilityData, DexSnapshot, ItemData, LearnsetEntry, MoveData, PokemonData,
    Type, TypeMatchup,
};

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
            current_hp: None,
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
            current_hp: None,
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
fn critical_hits_match_smogon_for_simple_gen4_damage_case() {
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
        .validate_move_against_reference_with_critical_hit(
            &LocalReference,
            Side::Left,
            FieldSlot::new(0),
            MoveId::new(3),
            true,
        )
        .unwrap()
        .local;
    let smogon = support::smogon_critical_hit_damage_range(&SmogonCalcRequest {
        generation: 4,
        attacker: SmogonPokemon {
            name: String::from("Bulbasaur"),
            level: 50,
            ivs: StatLine::new(31, 31, 31, 31, 31, 31),
            evs: StatLine::new(0, 252, 0, 0, 0, 0),
            boosts: StatStages::default(),
            current_hp: None,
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
            current_hp: None,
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
fn move_outcome_branches_match_smogon_for_simple_gen4_damage_case() {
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

    let branches = battle
        .move_outcome_branches(
            Side::Left,
            FieldSlot::new(0),
            MoveId::new(3),
            Side::Right,
            FieldSlot::new(0),
        )
        .unwrap();
    let request = SmogonCalcRequest {
        generation: 4,
        attacker: SmogonPokemon {
            name: String::from("Bulbasaur"),
            level: 50,
            ivs: StatLine::new(31, 31, 31, 31, 31, 31),
            evs: StatLine::new(0, 252, 0, 0, 0, 0),
            boosts: StatStages::default(),
            current_hp: None,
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
            current_hp: None,
            item: None,
            ability: None,
            status: None,
        },
        move_data: SmogonMove {
            name: String::from("Tackle"),
        },
        field: None,
    };

    assert_eq!(branches.normal.damage, support::smogon_damage_range(&request));
    assert_eq!(
        branches.critical.damage,
        support::smogon_critical_hit_damage_range(&request)
    );
    assert_eq!(branches.critical_hit_chance, Probability::new(1, 16));
}

#[test]
fn move_outcome_branches_match_smogon_for_stage_modified_damage() {
    let generation = Generation::Gen4;
    let version_group = "diamond-pearl";
    let snapshot = single_move_fixture(
        generation,
        version_group,
        pokemon_entry(133, "Eevee", generation, version_group, Type::Normal, None),
        pokemon_entry(300, "Skitty", generation, version_group, Type::Normal, None),
        move_entry(
            1,
            "Tackle",
            generation,
            version_group,
            35,
            Type::Normal,
            true,
        ),
        vec![],
    );
    let attacker = BattlePokemon::new(PokemonId::new(133), 200)
        .with_level(50)
        .with_moves([MoveId::new(1)])
        .with_ivs(max_ivs())
        .with_evs(StatLine::zero())
        .with_base_stats(StatLine::new(55, 55, 50, 45, 65, 55))
        .with_stat_stages(StatStages {
            attack: 2,
            ..StatStages::default()
        });
    let defender = BattlePokemon::new(PokemonId::new(300), 200)
        .with_level(50)
        .with_ivs(max_ivs())
        .with_evs(StatLine::zero())
        .with_base_stats(StatLine::new(50, 45, 45, 35, 35, 50))
        .with_stat_stages(StatStages {
            defense: 1,
            ..StatStages::default()
        });
    let request = SmogonCalcRequest {
        generation: 4,
        attacker: SmogonPokemon {
            name: String::from("Eevee"),
            level: 50,
            ivs: max_ivs(),
            evs: StatLine::zero(),
            boosts: StatStages {
                attack: 2,
                ..StatStages::default()
            },
            current_hp: None,
            item: None,
            ability: None,
            status: None,
        },
        defender: SmogonPokemon {
            name: String::from("Skitty"),
            level: 50,
            ivs: max_ivs(),
            evs: StatLine::zero(),
            boosts: StatStages {
                defense: 1,
                ..StatStages::default()
            },
            current_hp: None,
            item: None,
            ability: None,
            status: None,
        },
        move_data: SmogonMove {
            name: String::from("Tackle"),
        },
        field: None,
    };

    assert_branch_damage_matches_smogon(
        snapshot,
        generation,
        version_group,
        attacker,
        defender,
        MoveId::new(1),
        request,
        Probability::new(1, 16),
        None,
        None,
    );
}

#[test]
fn move_outcome_branches_match_smogon_when_shell_armor_blocks_crits() {
    let generation = Generation::Gen4;
    let version_group = "diamond-pearl";
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(133, "Eevee", generation, version_group, Type::Normal, None),
        pokemon_entry(370, "Luvdisc", generation, version_group, Type::Water, None)
            .with_abilities([AbilityId::new(200)]),
        move_entry(
            1,
            "Tackle",
            generation,
            version_group,
            35,
            Type::Normal,
            true,
        ),
        vec![],
        vec![ability_entry(
            200,
            "Shell Armor",
            generation,
            [PokemonId::new(370)],
        )],
        vec![],
    );
    let attacker = BattlePokemon::new(PokemonId::new(133), 200)
        .with_level(50)
        .with_moves([MoveId::new(1)])
        .with_ivs(max_ivs())
        .with_evs(StatLine::zero())
        .with_base_stats(StatLine::new(55, 55, 50, 45, 65, 55));
    let defender = BattlePokemon::new(PokemonId::new(370), 200)
        .with_level(50)
        .with_ability(AbilityId::new(200))
        .with_ivs(max_ivs())
        .with_evs(StatLine::zero())
        .with_base_stats(StatLine::new(43, 30, 55, 40, 65, 97));
    let request = SmogonCalcRequest {
        generation: 4,
        attacker: SmogonPokemon {
            name: String::from("Eevee"),
            level: 50,
            ivs: max_ivs(),
            evs: StatLine::zero(),
            boosts: StatStages::default(),
            current_hp: None,
            item: None,
            ability: None,
            status: None,
        },
        defender: SmogonPokemon {
            name: String::from("Luvdisc"),
            level: 50,
            ivs: max_ivs(),
            evs: StatLine::zero(),
            boosts: StatStages::default(),
            current_hp: None,
            item: None,
            ability: Some(String::from("Shell Armor")),
            status: None,
        },
        move_data: SmogonMove {
            name: String::from("Tackle"),
        },
        field: None,
    };

    assert_branch_damage_matches_smogon(
        snapshot,
        generation,
        version_group,
        attacker,
        defender,
        MoveId::new(1),
        request,
        Probability::never(),
        None,
        None,
    );
}

#[test]
fn move_outcome_branches_match_smogon_for_high_crit_rate_move() {
    let generation = Generation::Gen4;
    let version_group = "diamond-pearl";
    let snapshot = single_move_fixture(
        generation,
        version_group,
        pokemon_entry(133, "Eevee", generation, version_group, Type::Normal, None),
        pokemon_entry(300, "Skitty", generation, version_group, Type::Normal, None),
        move_entry_with_crit_rate(
            163,
            "Slash",
            generation,
            version_group,
            70,
            Type::Normal,
            true,
            1,
        ),
        vec![],
    );
    let attacker = BattlePokemon::new(PokemonId::new(133), 200)
        .with_level(50)
        .with_moves([MoveId::new(163)])
        .with_ivs(max_ivs())
        .with_evs(StatLine::zero())
        .with_base_stats(StatLine::new(55, 55, 50, 45, 65, 55));
    let defender = BattlePokemon::new(PokemonId::new(300), 200)
        .with_level(50)
        .with_ivs(max_ivs())
        .with_evs(StatLine::zero())
        .with_base_stats(StatLine::new(50, 45, 45, 35, 35, 50));
    let request = SmogonCalcRequest {
        generation: 4,
        attacker: SmogonPokemon {
            name: String::from("Eevee"),
            level: 50,
            ivs: max_ivs(),
            evs: StatLine::zero(),
            boosts: StatStages::default(),
            current_hp: None,
            item: None,
            ability: None,
            status: None,
        },
        defender: SmogonPokemon {
            name: String::from("Skitty"),
            level: 50,
            ivs: max_ivs(),
            evs: StatLine::zero(),
            boosts: StatStages::default(),
            current_hp: None,
            item: None,
            ability: None,
            status: None,
        },
        move_data: SmogonMove {
            name: String::from("Slash"),
        },
        field: None,
    };

    assert_branch_damage_matches_smogon(
        snapshot,
        generation,
        version_group,
        attacker,
        defender,
        MoveId::new(163),
        request,
        Probability::new(1, 8),
        None,
        None,
    );
}

#[test]
fn move_outcome_branches_match_smogon_when_battle_armor_blocks_crits() {
    let generation = Generation::Gen4;
    let version_group = "diamond-pearl";
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(133, "Eevee", generation, version_group, Type::Normal, None),
        pokemon_entry(140, "Kabuto", generation, version_group, Type::Rock, Some(Type::Water))
            .with_abilities([AbilityId::new(201)]),
        move_entry(
            1,
            "Tackle",
            generation,
            version_group,
            35,
            Type::Normal,
            true,
        ),
        vec![TypeMatchup {
            attacking_type: Type::Normal,
            defending_type: Type::Rock,
            modifier_percent: 50,
        }],
        vec![ability_entry(
            201,
            "Battle Armor",
            generation,
            [PokemonId::new(140)],
        )],
        vec![],
    );
    let attacker = BattlePokemon::new(PokemonId::new(133), 200)
        .with_level(50)
        .with_moves([MoveId::new(1)])
        .with_ivs(max_ivs())
        .with_evs(StatLine::zero())
        .with_base_stats(StatLine::new(55, 55, 50, 45, 65, 55));
    let defender = BattlePokemon::new(PokemonId::new(140), 200)
        .with_level(50)
        .with_ability(AbilityId::new(201))
        .with_ivs(max_ivs())
        .with_evs(StatLine::zero())
        .with_base_stats(StatLine::new(30, 80, 90, 55, 45, 55));
    let request = SmogonCalcRequest {
        generation: 4,
        attacker: SmogonPokemon {
            name: String::from("Eevee"),
            level: 50,
            ivs: max_ivs(),
            evs: StatLine::zero(),
            boosts: StatStages::default(),
            current_hp: None,
            item: None,
            ability: None,
            status: None,
        },
        defender: SmogonPokemon {
            name: String::from("Kabuto"),
            level: 50,
            ivs: max_ivs(),
            evs: StatLine::zero(),
            boosts: StatStages::default(),
            current_hp: None,
            item: None,
            ability: Some(String::from("Battle Armor")),
            status: None,
        },
        move_data: SmogonMove {
            name: String::from("Tackle"),
        },
        field: None,
    };

    assert_branch_damage_matches_smogon(
        snapshot,
        generation,
        version_group,
        attacker,
        defender,
        MoveId::new(1),
        request,
        Probability::never(),
        None,
        None,
    );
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
            current_hp: None,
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
            current_hp: None,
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
            current_hp: None,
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
            current_hp: None,
            item: None,
            ability: None,
            status: None,
        },
        move_data: SmogonMove {
            name: String::from("Grassy Glide"),
        },
        field: Some(SmogonField {
            terrain: Some(String::from("Grassy")),
            weather: None,
        }),
    });

    assert_eq!(local.damage, smogon);
}

#[test]
fn matches_smogon_calc_for_burned_physical_damage_reduction() {
    let generation = Generation::Gen4;
    let snapshot = single_move_fixture(
        generation,
        "diamond-pearl",
        pokemon_entry(
            133,
            "Eevee",
            generation,
            "diamond-pearl",
            Type::Normal,
            None,
        ),
        pokemon_entry(
            300,
            "Skitty",
            generation,
            "diamond-pearl",
            Type::Normal,
            None,
        ),
        move_entry(
            1,
            "Tackle",
            generation,
            "diamond-pearl",
            35,
            Type::Normal,
            true,
        ),
        vec![],
    );

    assert_damage_matches_smogon(
        "burned physical reduction",
        snapshot,
        generation,
        "diamond-pearl",
        BattlePokemon::new(PokemonId::new(133), 200)
            .with_level(50)
            .with_moves([MoveId::new(1)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(55, 55, 50, 45, 65, 55))
            .with_status_condition(StatusCondition::Burn),
        BattlePokemon::new(PokemonId::new(300), 200)
            .with_level(50)
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(50, 45, 45, 35, 35, 50)),
        MoveId::new(1),
        SmogonCalcRequest {
            generation: 4,
            attacker: SmogonPokemon {
                name: String::from("Eevee"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: Some(String::from("brn")),
            },
            defender: SmogonPokemon {
                name: String::from("Skitty"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Tackle"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_stage_modified_damage() {
    let generation = Generation::Gen4;
    let snapshot = single_move_fixture(
        generation,
        "diamond-pearl",
        pokemon_entry(
            133,
            "Eevee",
            generation,
            "diamond-pearl",
            Type::Normal,
            None,
        ),
        pokemon_entry(
            300,
            "Skitty",
            generation,
            "diamond-pearl",
            Type::Normal,
            None,
        ),
        move_entry(
            1,
            "Tackle",
            generation,
            "diamond-pearl",
            35,
            Type::Normal,
            true,
        ),
        vec![],
    );

    assert_damage_matches_smogon(
        "stage modified damage",
        snapshot,
        generation,
        "diamond-pearl",
        BattlePokemon::new(PokemonId::new(133), 200)
            .with_level(50)
            .with_moves([MoveId::new(1)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(55, 55, 50, 45, 65, 55))
            .with_stat_stages(StatStages {
                attack: 2,
                ..StatStages::default()
            }),
        BattlePokemon::new(PokemonId::new(300), 200)
            .with_level(50)
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(50, 45, 45, 35, 35, 50))
            .with_stat_stages(StatStages {
                defense: 1,
                ..StatStages::default()
            }),
        MoveId::new(1),
        SmogonCalcRequest {
            generation: 4,
            attacker: SmogonPokemon {
                name: String::from("Eevee"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages {
                    attack: 2,
                    ..StatStages::default()
                },
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Skitty"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages {
                    defense: 1,
                    ..StatStages::default()
                },
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Tackle"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_supported_weather_damage_modifiers() {
    let cases = [
        (
            Generation::Gen1,
            "red-blue",
            pokemon_entry(
                7,
                "Squirtle",
                Generation::Gen1,
                "red-blue",
                Type::Water,
                None,
            ),
            pokemon_entry(
                4,
                "Charmander",
                Generation::Gen1,
                "red-blue",
                Type::Fire,
                None,
            ),
            move_entry(
                4,
                "Water Gun",
                Generation::Gen1,
                "red-blue",
                40,
                Type::Water,
                false,
            ),
            vec![TypeMatchup {
                attacking_type: Type::Water,
                defending_type: Type::Fire,
                modifier_percent: 200,
            }],
            BattlePokemon::new(PokemonId::new(7), 200)
                .with_level(50)
                .with_moves([MoveId::new(4)])
                .with_ivs(max_ivs())
                .with_evs(StatLine::zero())
                .with_base_stats(StatLine::new(44, 48, 65, 50, 64, 43)),
            BattlePokemon::new(PokemonId::new(4), 200)
                .with_level(50)
                .with_ivs(max_ivs())
                .with_evs(StatLine::zero())
                .with_base_stats(StatLine::new(39, 52, 43, 60, 50, 65)),
            SmogonCalcRequest {
                generation: 1,
                attacker: SmogonPokemon {
                    name: String::from("Squirtle"),
                    level: 50,
                    ivs: max_ivs(),
                    evs: StatLine::zero(),
                    boosts: StatStages::default(),
                    current_hp: None,
                    item: None,
                    ability: None,
                    status: None,
                },
                defender: SmogonPokemon {
                    name: String::from("Charmander"),
                    level: 50,
                    ivs: max_ivs(),
                    evs: StatLine::zero(),
                    boosts: StatStages::default(),
                    current_hp: None,
                    item: None,
                    ability: None,
                    status: None,
                },
                move_data: SmogonMove {
                    name: String::from("Water Gun"),
                },
                field: Some(SmogonField {
                    terrain: None,
                    weather: Some(String::from("Rain")),
                }),
            },
            MoveId::new(4),
            None,
            Some(Weather::Rain { turns_remaining: 5 }),
        ),
        (
            Generation::Gen1,
            "red-blue",
            pokemon_entry(
                4,
                "Charmander",
                Generation::Gen1,
                "red-blue",
                Type::Fire,
                None,
            ),
            pokemon_entry(
                1,
                "Bulbasaur",
                Generation::Gen1,
                "red-blue",
                Type::Grass,
                Some(Type::Poison),
            ),
            move_entry(
                2,
                "Ember",
                Generation::Gen1,
                "red-blue",
                40,
                Type::Fire,
                false,
            ),
            vec![TypeMatchup {
                attacking_type: Type::Fire,
                defending_type: Type::Grass,
                modifier_percent: 200,
            }],
            BattlePokemon::new(PokemonId::new(4), 200)
                .with_level(50)
                .with_moves([MoveId::new(2)])
                .with_ivs(max_ivs())
                .with_evs(StatLine::zero())
                .with_base_stats(StatLine::new(39, 52, 43, 50, 50, 65)),
            BattlePokemon::new(PokemonId::new(1), 200)
                .with_level(50)
                .with_ivs(max_ivs())
                .with_evs(StatLine::zero())
                .with_base_stats(StatLine::new(45, 49, 49, 65, 65, 45)),
            SmogonCalcRequest {
                generation: 1,
                attacker: SmogonPokemon {
                    name: String::from("Charmander"),
                    level: 50,
                    ivs: max_ivs(),
                    evs: StatLine::zero(),
                    boosts: StatStages::default(),
                    current_hp: None,
                    item: None,
                    ability: None,
                    status: None,
                },
                defender: SmogonPokemon {
                    name: String::from("Bulbasaur"),
                    level: 50,
                    ivs: max_ivs(),
                    evs: StatLine::zero(),
                    boosts: StatStages::default(),
                    current_hp: None,
                    item: None,
                    ability: None,
                    status: None,
                },
                move_data: SmogonMove {
                    name: String::from("Ember"),
                },
                field: Some(SmogonField {
                    terrain: None,
                    weather: Some(String::from("Sun")),
                }),
            },
            MoveId::new(2),
            None,
            Some(Weather::HarshSunlight { turns_remaining: 5 }),
        ),
    ];

    for (
        generation,
        version_group,
        attacker_species,
        defender_species,
        move_data,
        type_chart,
        attacker,
        defender,
        request,
        move_id,
        terrain,
        weather,
    ) in cases
    {
        let snapshot = single_move_fixture(
            generation,
            version_group,
            attacker_species,
            defender_species,
            move_data,
            type_chart,
        );
        assert_damage_matches_smogon(
            &format!("supported weather modifier {}", request.move_data.name),
            snapshot,
            generation,
            version_group,
            attacker,
            defender,
            move_id,
            request,
            terrain,
            weather,
        );
    }
}

#[test]
fn matches_smogon_calc_for_sandstorm_rock_special_defense_boost() {
    let generation = Generation::Gen4;
    let snapshot = single_move_fixture(
        generation,
        "diamond-pearl",
        pokemon_entry(
            7,
            "Squirtle",
            generation,
            "diamond-pearl",
            Type::Water,
            None,
        ),
        pokemon_entry(
            95,
            "Onix",
            generation,
            "diamond-pearl",
            Type::Rock,
            Some(Type::Ground),
        ),
        move_entry(
            4,
            "Water Gun",
            generation,
            "diamond-pearl",
            40,
            Type::Water,
            false,
        ),
        vec![
            TypeMatchup {
                attacking_type: Type::Water,
                defending_type: Type::Rock,
                modifier_percent: 200,
            },
            TypeMatchup {
                attacking_type: Type::Water,
                defending_type: Type::Ground,
                modifier_percent: 200,
            },
        ],
    );

    assert_damage_matches_smogon(
        "sandstorm rock spdef",
        snapshot,
        generation,
        "diamond-pearl",
        BattlePokemon::new(PokemonId::new(7), 200)
            .with_level(50)
            .with_moves([MoveId::new(4)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(44, 48, 65, 50, 64, 43)),
        BattlePokemon::new(PokemonId::new(95), 200)
            .with_level(50)
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(35, 45, 160, 30, 45, 70)),
        MoveId::new(4),
        SmogonCalcRequest {
            generation: 4,
            attacker: SmogonPokemon {
                name: String::from("Squirtle"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Onix"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Water Gun"),
            },
            field: Some(SmogonField {
                terrain: None,
                weather: Some(String::from("Sand")),
            }),
        },
        None,
        Some(Weather::Sandstorm { turns_remaining: 5 }),
    );
}

#[test]
fn matches_smogon_calc_for_supported_terrain_damage_modifiers() {
    let cases = [
        (
            Generation::Gen8,
            "sword-shield",
            pokemon_entry(
                25,
                "Pikachu",
                Generation::Gen8,
                "sword-shield",
                Type::Electric,
                None,
            ),
            pokemon_entry(
                7,
                "Squirtle",
                Generation::Gen8,
                "sword-shield",
                Type::Water,
                None,
            ),
            move_entry(
                85,
                "Thunderbolt",
                Generation::Gen8,
                "sword-shield",
                90,
                Type::Electric,
                false,
            ),
            vec![TypeMatchup {
                attacking_type: Type::Electric,
                defending_type: Type::Water,
                modifier_percent: 200,
            }],
            BattlePokemon::new(PokemonId::new(25), 200)
                .with_level(50)
                .with_moves([MoveId::new(85)])
                .with_ivs(max_ivs())
                .with_evs(StatLine::zero())
                .with_base_stats(StatLine::new(35, 55, 40, 50, 50, 90)),
            BattlePokemon::new(PokemonId::new(7), 200)
                .with_level(50)
                .with_ivs(max_ivs())
                .with_evs(StatLine::zero())
                .with_base_stats(StatLine::new(44, 48, 65, 50, 64, 43)),
            SmogonCalcRequest {
                generation: 8,
                attacker: SmogonPokemon {
                    name: String::from("Pikachu"),
                    level: 50,
                    ivs: max_ivs(),
                    evs: StatLine::zero(),
                    boosts: StatStages::default(),
                    current_hp: None,
                    item: None,
                    ability: None,
                    status: None,
                },
                defender: SmogonPokemon {
                    name: String::from("Squirtle"),
                    level: 50,
                    ivs: max_ivs(),
                    evs: StatLine::zero(),
                    boosts: StatStages::default(),
                    current_hp: None,
                    item: None,
                    ability: None,
                    status: None,
                },
                move_data: SmogonMove {
                    name: String::from("Thunderbolt"),
                },
                field: Some(SmogonField {
                    terrain: Some(String::from("Electric")),
                    weather: None,
                }),
            },
            Some(Terrain::Electric { turns_remaining: 5 }),
        ),
        (
            Generation::Gen8,
            "sword-shield",
            pokemon_entry(
                63,
                "Abra",
                Generation::Gen8,
                "sword-shield",
                Type::Psychic,
                None,
            ),
            pokemon_entry(
                23,
                "Ekans",
                Generation::Gen8,
                "sword-shield",
                Type::Poison,
                None,
            ),
            move_entry(
                94,
                "Psychic",
                Generation::Gen8,
                "sword-shield",
                90,
                Type::Psychic,
                false,
            ),
            vec![TypeMatchup {
                attacking_type: Type::Psychic,
                defending_type: Type::Poison,
                modifier_percent: 200,
            }],
            BattlePokemon::new(PokemonId::new(63), 200)
                .with_level(50)
                .with_moves([MoveId::new(94)])
                .with_ivs(max_ivs())
                .with_evs(StatLine::zero())
                .with_base_stats(StatLine::new(25, 20, 15, 105, 55, 90)),
            BattlePokemon::new(PokemonId::new(23), 200)
                .with_level(50)
                .with_ivs(max_ivs())
                .with_evs(StatLine::zero())
                .with_base_stats(StatLine::new(35, 60, 44, 40, 54, 55)),
            SmogonCalcRequest {
                generation: 8,
                attacker: SmogonPokemon {
                    name: String::from("Abra"),
                    level: 50,
                    ivs: max_ivs(),
                    evs: StatLine::zero(),
                    boosts: StatStages::default(),
                    current_hp: None,
                    item: None,
                    ability: None,
                    status: None,
                },
                defender: SmogonPokemon {
                    name: String::from("Ekans"),
                    level: 50,
                    ivs: max_ivs(),
                    evs: StatLine::zero(),
                    boosts: StatStages::default(),
                    current_hp: None,
                    item: None,
                    ability: None,
                    status: None,
                },
                move_data: SmogonMove {
                    name: String::from("Psychic"),
                },
                field: Some(SmogonField {
                    terrain: Some(String::from("Psychic")),
                    weather: None,
                }),
            },
            Some(Terrain::Psychic { turns_remaining: 5 }),
        ),
        (
            Generation::Gen8,
            "sword-shield",
            pokemon_entry(
                147,
                "Dratini",
                Generation::Gen8,
                "sword-shield",
                Type::Dragon,
                None,
            ),
            pokemon_entry(
                148,
                "Dragonair",
                Generation::Gen8,
                "sword-shield",
                Type::Dragon,
                None,
            ),
            move_entry(
                225,
                "Dragon Breath",
                Generation::Gen8,
                "sword-shield",
                60,
                Type::Dragon,
                false,
            ),
            vec![TypeMatchup {
                attacking_type: Type::Dragon,
                defending_type: Type::Dragon,
                modifier_percent: 200,
            }],
            BattlePokemon::new(PokemonId::new(147), 200)
                .with_level(50)
                .with_moves([MoveId::new(225)])
                .with_ivs(max_ivs())
                .with_evs(StatLine::zero())
                .with_base_stats(StatLine::new(41, 64, 45, 50, 50, 50)),
            BattlePokemon::new(PokemonId::new(148), 200)
                .with_level(50)
                .with_ivs(max_ivs())
                .with_evs(StatLine::zero())
                .with_base_stats(StatLine::new(61, 84, 65, 70, 70, 70)),
            SmogonCalcRequest {
                generation: 8,
                attacker: SmogonPokemon {
                    name: String::from("Dratini"),
                    level: 50,
                    ivs: max_ivs(),
                    evs: StatLine::zero(),
                    boosts: StatStages::default(),
                    current_hp: None,
                    item: None,
                    ability: None,
                    status: None,
                },
                defender: SmogonPokemon {
                    name: String::from("Dragonair"),
                    level: 50,
                    ivs: max_ivs(),
                    evs: StatLine::zero(),
                    boosts: StatStages::default(),
                    current_hp: None,
                    item: None,
                    ability: None,
                    status: None,
                },
                move_data: SmogonMove {
                    name: String::from("Dragon Breath"),
                },
                field: Some(SmogonField {
                    terrain: Some(String::from("Misty")),
                    weather: None,
                }),
            },
            Some(Terrain::Misty { turns_remaining: 5 }),
        ),
    ];

    for (
        generation,
        version_group,
        attacker_species,
        defender_species,
        move_data,
        type_chart,
        attacker,
        defender,
        request,
        terrain,
    ) in cases
    {
        let move_id = move_data.id;
        let snapshot = single_move_fixture(
            generation,
            version_group,
            attacker_species,
            defender_species,
            move_data,
            type_chart,
        );
        assert_damage_matches_smogon(
            &format!("supported terrain modifier {}", request.move_data.name),
            snapshot,
            generation,
            version_group,
            attacker,
            defender,
            move_id,
            request,
            terrain,
            None,
        );
    }
}

#[test]
fn matches_smogon_calc_for_rain_weakened_solar_beam() {
    let generation = Generation::Gen4;
    let snapshot = single_move_fixture(
        generation,
        "diamond-pearl",
        pokemon_entry(
            1,
            "Bulbasaur",
            generation,
            "diamond-pearl",
            Type::Grass,
            Some(Type::Poison),
        ),
        pokemon_entry(
            7,
            "Squirtle",
            generation,
            "diamond-pearl",
            Type::Water,
            None,
        ),
        move_entry(
            76,
            "Solar Beam",
            generation,
            "diamond-pearl",
            120,
            Type::Grass,
            false,
        ),
        vec![TypeMatchup {
            attacking_type: Type::Grass,
            defending_type: Type::Water,
            modifier_percent: 200,
        }],
    );

    assert_damage_matches_smogon(
        "rain weakened solar beam",
        snapshot,
        generation,
        "diamond-pearl",
        BattlePokemon::new(PokemonId::new(1), 200)
            .with_level(50)
            .with_moves([MoveId::new(76)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(45, 49, 49, 65, 65, 45)),
        BattlePokemon::new(PokemonId::new(7), 200)
            .with_level(50)
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(44, 48, 65, 50, 64, 43)),
        MoveId::new(76),
        SmogonCalcRequest {
            generation: 4,
            attacker: SmogonPokemon {
                name: String::from("Bulbasaur"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Squirtle"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Solar Beam"),
            },
            field: Some(SmogonField {
                terrain: None,
                weather: Some(String::from("Rain")),
            }),
        },
        None,
        Some(Weather::Rain { turns_remaining: 5 }),
    );
}

#[test]
fn matches_smogon_calc_for_weather_ball_in_supported_weather() {
    let cases = [
        (
            Generation::Gen4,
            "diamond-pearl",
            Weather::Rain { turns_remaining: 5 },
            String::from("Rain"),
            pokemon_entry(
                133,
                "Eevee",
                Generation::Gen4,
                "diamond-pearl",
                Type::Normal,
                None,
            ),
            pokemon_entry(
                4,
                "Charmander",
                Generation::Gen4,
                "diamond-pearl",
                Type::Fire,
                None,
            ),
            vec![TypeMatchup {
                attacking_type: Type::Water,
                defending_type: Type::Fire,
                modifier_percent: 200,
            }],
            BattlePokemon::new(PokemonId::new(4), 200)
                .with_level(50)
                .with_ivs(max_ivs())
                .with_evs(StatLine::zero())
                .with_base_stats(StatLine::new(39, 52, 43, 60, 50, 65)),
            String::from("Charmander"),
        ),
        (
            Generation::Gen4,
            "diamond-pearl",
            Weather::HarshSunlight { turns_remaining: 5 },
            String::from("Sun"),
            pokemon_entry(
                133,
                "Eevee",
                Generation::Gen4,
                "diamond-pearl",
                Type::Normal,
                None,
            ),
            pokemon_entry(
                1,
                "Bulbasaur",
                Generation::Gen4,
                "diamond-pearl",
                Type::Grass,
                Some(Type::Poison),
            ),
            vec![TypeMatchup {
                attacking_type: Type::Fire,
                defending_type: Type::Grass,
                modifier_percent: 200,
            }],
            BattlePokemon::new(PokemonId::new(1), 200)
                .with_level(50)
                .with_ivs(max_ivs())
                .with_evs(StatLine::zero())
                .with_base_stats(StatLine::new(45, 49, 49, 65, 65, 45)),
            String::from("Bulbasaur"),
        ),
        (
            Generation::Gen4,
            "diamond-pearl",
            Weather::Sandstorm { turns_remaining: 5 },
            String::from("Sand"),
            pokemon_entry(
                133,
                "Eevee",
                Generation::Gen4,
                "diamond-pearl",
                Type::Normal,
                None,
            ),
            pokemon_entry(
                4,
                "Charmander",
                Generation::Gen4,
                "diamond-pearl",
                Type::Fire,
                None,
            ),
            vec![TypeMatchup {
                attacking_type: Type::Rock,
                defending_type: Type::Fire,
                modifier_percent: 200,
            }],
            BattlePokemon::new(PokemonId::new(4), 200)
                .with_level(50)
                .with_ivs(max_ivs())
                .with_evs(StatLine::zero())
                .with_base_stats(StatLine::new(39, 52, 43, 60, 50, 65)),
            String::from("Charmander"),
        ),
        (
            Generation::Gen8,
            "sword-shield",
            Weather::Snow { turns_remaining: 5 },
            String::from("Hail"),
            pokemon_entry(
                133,
                "Eevee",
                Generation::Gen8,
                "sword-shield",
                Type::Normal,
                None,
            ),
            pokemon_entry(
                1,
                "Bulbasaur",
                Generation::Gen8,
                "sword-shield",
                Type::Grass,
                Some(Type::Poison),
            ),
            vec![TypeMatchup {
                attacking_type: Type::Ice,
                defending_type: Type::Grass,
                modifier_percent: 200,
            }],
            BattlePokemon::new(PokemonId::new(1), 200)
                .with_level(50)
                .with_ivs(max_ivs())
                .with_evs(StatLine::zero())
                .with_base_stats(StatLine::new(45, 49, 49, 65, 65, 45)),
            String::from("Bulbasaur"),
        ),
    ];

    for (
        generation,
        version_group,
        weather,
        smogon_weather,
        attacker_species,
        defender_species,
        type_chart,
        defender,
        defender_name,
    ) in cases
    {
        let snapshot = single_move_fixture(
            generation,
            version_group,
            attacker_species,
            defender_species,
            move_entry(
                311,
                "Weather Ball",
                generation,
                version_group,
                50,
                Type::Normal,
                false,
            ),
            type_chart,
        );
        assert_damage_matches_smogon(
            &format!("weather ball {:?}", weather),
            snapshot,
            generation,
            version_group,
            BattlePokemon::new(PokemonId::new(133), 200)
                .with_level(50)
                .with_moves([MoveId::new(311)])
                .with_ivs(max_ivs())
                .with_evs(StatLine::zero())
                .with_base_stats(StatLine::new(55, 55, 50, 45, 65, 55)),
            defender,
            MoveId::new(311),
            SmogonCalcRequest {
                generation: match generation {
                    Generation::Gen4 => 4,
                    Generation::Gen8 => 8,
                    _ => unreachable!(),
                },
                attacker: SmogonPokemon {
                    name: String::from("Eevee"),
                    level: 50,
                    ivs: max_ivs(),
                    evs: StatLine::zero(),
                    boosts: StatStages::default(),
                    current_hp: None,
                    item: None,
                    ability: None,
                    status: None,
                },
                defender: SmogonPokemon {
                    name: defender_name,
                    level: 50,
                    ivs: max_ivs(),
                    evs: StatLine::zero(),
                    boosts: StatStages::default(),
                    current_hp: None,
                    item: None,
                    ability: None,
                    status: None,
                },
                move_data: SmogonMove {
                    name: String::from("Weather Ball"),
                },
                field: Some(SmogonField {
                    terrain: None,
                    weather: Some(smogon_weather),
                }),
            },
            None,
            Some(weather),
        );
    }
}

#[test]
fn matches_smogon_calc_for_adaptability_stab() {
    let generation = Generation::Gen4;
    let version_group = "diamond-pearl";
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(133, "Eevee", generation, version_group, Type::Normal, None)
            .with_abilities([AbilityId::new(91)]),
        pokemon_entry(300, "Skitty", generation, version_group, Type::Normal, None),
        move_entry(
            1,
            "Tackle",
            generation,
            version_group,
            35,
            Type::Normal,
            true,
        ),
        vec![],
        vec![ability_entry(
            91,
            "Adaptability",
            generation,
            [PokemonId::new(133)],
        )],
        vec![],
    );

    assert_damage_matches_smogon(
        "adaptability stab",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(133), 200)
            .with_level(50)
            .with_ability(AbilityId::new(91))
            .with_moves([MoveId::new(1)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(55, 55, 50, 45, 65, 55)),
        BattlePokemon::new(PokemonId::new(300), 200)
            .with_level(50)
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(50, 45, 45, 35, 35, 50)),
        MoveId::new(1),
        SmogonCalcRequest {
            generation: 4,
            attacker: SmogonPokemon {
                name: String::from("Eevee"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: Some(String::from("Adaptability")),
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Skitty"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Tackle"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_choice_band_boost() {
    let generation = Generation::Gen4;
    let version_group = "diamond-pearl";
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(133, "Eevee", generation, version_group, Type::Normal, None)
            .with_items([rp_core::ItemId::new(201)]),
        pokemon_entry(300, "Skitty", generation, version_group, Type::Normal, None),
        move_entry(
            1,
            "Tackle",
            generation,
            version_group,
            35,
            Type::Normal,
            true,
        ),
        vec![],
        vec![],
        vec![item_entry(201, "Choice Band", generation, version_group)],
    );

    assert_damage_matches_smogon(
        "choice band",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(133), 200)
            .with_level(50)
            .with_item(rp_core::ItemId::new(201))
            .with_moves([MoveId::new(1)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(55, 55, 50, 45, 65, 55)),
        BattlePokemon::new(PokemonId::new(300), 200)
            .with_level(50)
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(50, 45, 45, 35, 35, 50)),
        MoveId::new(1),
        SmogonCalcRequest {
            generation: 4,
            attacker: SmogonPokemon {
                name: String::from("Eevee"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: Some(String::from("Choice Band")),
                ability: None,
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Skitty"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Tackle"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_choice_specs_boost() {
    let generation = Generation::Gen4;
    let version_group = "diamond-pearl";
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(4, "Charmander", generation, version_group, Type::Fire, None)
            .with_items([rp_core::ItemId::new(202)]),
        pokemon_entry(
            1,
            "Bulbasaur",
            generation,
            version_group,
            Type::Grass,
            Some(Type::Poison),
        ),
        move_entry(2, "Ember", generation, version_group, 40, Type::Fire, false),
        vec![TypeMatchup {
            attacking_type: Type::Fire,
            defending_type: Type::Grass,
            modifier_percent: 200,
        }],
        vec![],
        vec![item_entry(202, "Choice Specs", generation, version_group)],
    );

    assert_damage_matches_smogon(
        "choice specs",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(4), 200)
            .with_level(50)
            .with_item(rp_core::ItemId::new(202))
            .with_moves([MoveId::new(2)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(39, 52, 43, 60, 50, 65)),
        BattlePokemon::new(PokemonId::new(1), 200)
            .with_level(50)
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(45, 49, 49, 65, 65, 45)),
        MoveId::new(2),
        SmogonCalcRequest {
            generation: 4,
            attacker: SmogonPokemon {
                name: String::from("Charmander"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: Some(String::from("Choice Specs")),
                ability: None,
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Bulbasaur"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Ember"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_life_orb_boost() {
    let generation = Generation::Gen4;
    let version_group = "diamond-pearl";
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(133, "Eevee", generation, version_group, Type::Normal, None)
            .with_items([rp_core::ItemId::new(203)]),
        pokemon_entry(300, "Skitty", generation, version_group, Type::Normal, None),
        move_entry(
            1,
            "Tackle",
            generation,
            version_group,
            35,
            Type::Normal,
            true,
        ),
        vec![],
        vec![],
        vec![item_entry(203, "Life Orb", generation, version_group)],
    );

    assert_damage_matches_smogon(
        "life orb",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(133), 200)
            .with_level(50)
            .with_item(rp_core::ItemId::new(203))
            .with_moves([MoveId::new(1)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(55, 55, 50, 45, 65, 55)),
        BattlePokemon::new(PokemonId::new(300), 200)
            .with_level(50)
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(50, 45, 45, 35, 35, 50)),
        MoveId::new(1),
        SmogonCalcRequest {
            generation: 4,
            attacker: SmogonPokemon {
                name: String::from("Eevee"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: Some(String::from("Life Orb")),
                ability: None,
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Skitty"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Tackle"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_expert_belt_super_effective_boost() {
    let generation = Generation::Gen4;
    let version_group = "diamond-pearl";
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(4, "Charmander", generation, version_group, Type::Fire, None)
            .with_items([rp_core::ItemId::new(204)]),
        pokemon_entry(
            1,
            "Bulbasaur",
            generation,
            version_group,
            Type::Grass,
            Some(Type::Poison),
        ),
        move_entry(2, "Ember", generation, version_group, 40, Type::Fire, false),
        vec![TypeMatchup {
            attacking_type: Type::Fire,
            defending_type: Type::Grass,
            modifier_percent: 200,
        }],
        vec![],
        vec![item_entry(204, "Expert Belt", generation, version_group)],
    );

    assert_damage_matches_smogon(
        "expert belt",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(4), 200)
            .with_level(50)
            .with_item(rp_core::ItemId::new(204))
            .with_moves([MoveId::new(2)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(39, 52, 43, 60, 50, 65)),
        BattlePokemon::new(PokemonId::new(1), 200)
            .with_level(50)
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(45, 49, 49, 65, 65, 45)),
        MoveId::new(2),
        SmogonCalcRequest {
            generation: 4,
            attacker: SmogonPokemon {
                name: String::from("Charmander"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: Some(String::from("Expert Belt")),
                ability: None,
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Bulbasaur"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Ember"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_filter_damage_reduction() {
    let generation = Generation::Gen4;
    let version_group = "diamond-pearl";
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(4, "Charmander", generation, version_group, Type::Fire, None),
        pokemon_entry(
            95,
            "Onix",
            generation,
            version_group,
            Type::Rock,
            Some(Type::Ground),
        )
        .with_abilities([AbilityId::new(92)]),
        move_entry(
            4,
            "Water Gun",
            generation,
            version_group,
            40,
            Type::Water,
            false,
        ),
        vec![
            TypeMatchup {
                attacking_type: Type::Water,
                defending_type: Type::Rock,
                modifier_percent: 200,
            },
            TypeMatchup {
                attacking_type: Type::Water,
                defending_type: Type::Ground,
                modifier_percent: 200,
            },
        ],
        vec![ability_entry(
            92,
            "Filter",
            generation,
            [PokemonId::new(95)],
        )],
        vec![],
    );

    assert_damage_matches_smogon(
        "filter reduction",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(4), 200)
            .with_level(50)
            .with_moves([MoveId::new(4)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(39, 52, 43, 60, 50, 65)),
        BattlePokemon::new(PokemonId::new(95), 200)
            .with_level(50)
            .with_ability(AbilityId::new(92))
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(35, 45, 160, 30, 45, 70)),
        MoveId::new(4),
        SmogonCalcRequest {
            generation: 4,
            attacker: SmogonPokemon {
                name: String::from("Charmander"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Onix"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: Some(String::from("Filter")),
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Water Gun"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_tinted_lens_on_resisted_hit() {
    let generation = Generation::Gen4;
    let version_group = "diamond-pearl";
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(
            165,
            "Ledyba",
            generation,
            version_group,
            Type::Bug,
            Some(Type::Flying),
        )
        .with_abilities([AbilityId::new(93)]),
        pokemon_entry(4, "Charmander", generation, version_group, Type::Fire, None),
        move_entry(
            450,
            "Bug Buzz",
            generation,
            version_group,
            90,
            Type::Bug,
            false,
        ),
        vec![TypeMatchup {
            attacking_type: Type::Bug,
            defending_type: Type::Fire,
            modifier_percent: 50,
        }],
        vec![ability_entry(
            93,
            "Tinted Lens",
            generation,
            [PokemonId::new(165)],
        )],
        vec![],
    );

    assert_damage_matches_smogon(
        "tinted lens",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(165), 200)
            .with_level(50)
            .with_ability(AbilityId::new(93))
            .with_moves([MoveId::new(450)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(40, 20, 30, 40, 80, 55)),
        BattlePokemon::new(PokemonId::new(4), 200)
            .with_level(50)
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(39, 52, 43, 60, 50, 65)),
        MoveId::new(450),
        SmogonCalcRequest {
            generation: 4,
            attacker: SmogonPokemon {
                name: String::from("Ledyba"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: Some(String::from("Tinted Lens")),
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Charmander"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Bug Buzz"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_thick_fat_damage_reduction() {
    let generation = Generation::Gen4;
    let version_group = "diamond-pearl";
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(4, "Charmander", generation, version_group, Type::Fire, None),
        pokemon_entry(
            39,
            "Jigglypuff",
            generation,
            version_group,
            Type::Normal,
            None,
        )
        .with_abilities([AbilityId::new(94)]),
        move_entry(2, "Ember", generation, version_group, 40, Type::Fire, false),
        vec![],
        vec![ability_entry(
            94,
            "Thick Fat",
            generation,
            [PokemonId::new(39)],
        )],
        vec![],
    );

    assert_damage_matches_smogon(
        "thick fat",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(4), 200)
            .with_level(50)
            .with_moves([MoveId::new(2)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(39, 52, 43, 60, 50, 65)),
        BattlePokemon::new(PokemonId::new(39), 200)
            .with_level(50)
            .with_ability(AbilityId::new(94))
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(115, 45, 20, 45, 25, 20)),
        MoveId::new(2),
        SmogonCalcRequest {
            generation: 4,
            attacker: SmogonPokemon {
                name: String::from("Charmander"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Jigglypuff"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: Some(String::from("Thick Fat")),
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Ember"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_levitate_immunity() {
    let generation = Generation::Gen4;
    let version_group = "diamond-pearl";
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(133, "Eevee", generation, version_group, Type::Normal, None),
        pokemon_entry(
            92,
            "Gastly",
            generation,
            version_group,
            Type::Ghost,
            Some(Type::Poison),
        )
        .with_abilities([AbilityId::new(95)]),
        move_entry(
            89,
            "Earthquake",
            generation,
            version_group,
            100,
            Type::Ground,
            true,
        ),
        vec![
            TypeMatchup {
                attacking_type: Type::Ground,
                defending_type: Type::Ghost,
                modifier_percent: 100,
            },
            TypeMatchup {
                attacking_type: Type::Ground,
                defending_type: Type::Poison,
                modifier_percent: 200,
            },
        ],
        vec![ability_entry(
            95,
            "Levitate",
            generation,
            [PokemonId::new(92)],
        )],
        vec![],
    );

    assert_damage_matches_smogon(
        "levitate immunity",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(133), 200)
            .with_level(50)
            .with_moves([MoveId::new(89)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(55, 55, 50, 45, 65, 55)),
        BattlePokemon::new(PokemonId::new(92), 200)
            .with_level(50)
            .with_ability(AbilityId::new(95))
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(30, 35, 30, 100, 35, 80)),
        MoveId::new(89),
        SmogonCalcRequest {
            generation: 4,
            attacker: SmogonPokemon {
                name: String::from("Eevee"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Gastly"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: Some(String::from("Levitate")),
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Earthquake"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_guts_burn_boost() {
    let generation = Generation::Gen4;
    let version_group = "diamond-pearl";
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(
            56,
            "Mankey",
            generation,
            version_group,
            Type::Fighting,
            None,
        )
        .with_abilities([AbilityId::new(96)]),
        pokemon_entry(300, "Skitty", generation, version_group, Type::Normal, None),
        move_entry(
            1,
            "Tackle",
            generation,
            version_group,
            35,
            Type::Normal,
            true,
        ),
        vec![],
        vec![ability_entry(96, "Guts", generation, [PokemonId::new(56)])],
        vec![],
    );

    assert_damage_matches_smogon(
        "guts burn boost",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(56), 200)
            .with_level(50)
            .with_ability(AbilityId::new(96))
            .with_status_condition(StatusCondition::Burn)
            .with_moves([MoveId::new(1)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(40, 80, 35, 35, 45, 70)),
        BattlePokemon::new(PokemonId::new(300), 200)
            .with_level(50)
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(50, 45, 45, 35, 35, 50)),
        MoveId::new(1),
        SmogonCalcRequest {
            generation: 4,
            attacker: SmogonPokemon {
                name: String::from("Mankey"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: Some(String::from("Guts")),
                status: Some(String::from("brn")),
            },
            defender: SmogonPokemon {
                name: String::from("Skitty"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Tackle"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_assault_vest_special_defense_boost() {
    let generation = Generation::Gen8;
    let version_group = "sword-shield";
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(
            25,
            "Pikachu",
            generation,
            version_group,
            Type::Electric,
            None,
        ),
        pokemon_entry(
            39,
            "Jigglypuff",
            generation,
            version_group,
            Type::Normal,
            None,
        )
        .with_items([rp_core::ItemId::new(205)]),
        move_entry(
            85,
            "Thunderbolt",
            generation,
            version_group,
            90,
            Type::Electric,
            false,
        ),
        vec![],
        vec![],
        vec![item_entry(205, "Assault Vest", generation, version_group)],
    );

    assert_damage_matches_smogon(
        "assault vest",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(25), 200)
            .with_level(50)
            .with_moves([MoveId::new(85)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(35, 55, 40, 50, 50, 90)),
        BattlePokemon::new(PokemonId::new(39), 200)
            .with_level(50)
            .with_item(rp_core::ItemId::new(205))
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(115, 45, 20, 45, 25, 20)),
        MoveId::new(85),
        SmogonCalcRequest {
            generation: 8,
            attacker: SmogonPokemon {
                name: String::from("Pikachu"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Jigglypuff"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: Some(String::from("Assault Vest")),
                ability: None,
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Thunderbolt"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_water_absorb_immunity() {
    let generation = Generation::Gen4;
    let version_group = "diamond-pearl";
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(7, "Squirtle", generation, version_group, Type::Water, None),
        pokemon_entry(258, "Mudkip", generation, version_group, Type::Water, None)
            .with_abilities([AbilityId::new(97)]),
        move_entry(
            4,
            "Water Gun",
            generation,
            version_group,
            40,
            Type::Water,
            false,
        ),
        vec![TypeMatchup {
            attacking_type: Type::Water,
            defending_type: Type::Water,
            modifier_percent: 50,
        }],
        vec![ability_entry(
            97,
            "Water Absorb",
            generation,
            [PokemonId::new(258)],
        )],
        vec![],
    );

    assert_damage_matches_smogon(
        "water absorb immunity",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(7), 200)
            .with_level(50)
            .with_moves([MoveId::new(4)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(44, 48, 65, 50, 64, 43)),
        BattlePokemon::new(PokemonId::new(258), 200)
            .with_level(50)
            .with_ability(AbilityId::new(97))
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(50, 70, 50, 50, 50, 40)),
        MoveId::new(4),
        SmogonCalcRequest {
            generation: 4,
            attacker: SmogonPokemon {
                name: String::from("Squirtle"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Mudkip"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: Some(String::from("Water Absorb")),
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Water Gun"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_volt_absorb_immunity() {
    let generation = Generation::Gen4;
    let version_group = "diamond-pearl";
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(
            25,
            "Pikachu",
            generation,
            version_group,
            Type::Electric,
            None,
        ),
        pokemon_entry(
            179,
            "Mareep",
            generation,
            version_group,
            Type::Electric,
            None,
        )
        .with_abilities([AbilityId::new(98)]),
        move_entry(
            85,
            "Thunderbolt",
            generation,
            version_group,
            90,
            Type::Electric,
            false,
        ),
        vec![TypeMatchup {
            attacking_type: Type::Electric,
            defending_type: Type::Electric,
            modifier_percent: 50,
        }],
        vec![ability_entry(
            98,
            "Volt Absorb",
            generation,
            [PokemonId::new(179)],
        )],
        vec![],
    );

    assert_damage_matches_smogon(
        "volt absorb immunity",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(25), 200)
            .with_level(50)
            .with_moves([MoveId::new(85)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(35, 55, 40, 50, 50, 90)),
        BattlePokemon::new(PokemonId::new(179), 200)
            .with_level(50)
            .with_ability(AbilityId::new(98))
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(55, 40, 40, 65, 45, 35)),
        MoveId::new(85),
        SmogonCalcRequest {
            generation: 4,
            attacker: SmogonPokemon {
                name: String::from("Pikachu"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Mareep"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: Some(String::from("Volt Absorb")),
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Thunderbolt"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_flash_fire_immunity() {
    let generation = Generation::Gen4;
    let version_group = "diamond-pearl";
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(4, "Charmander", generation, version_group, Type::Fire, None),
        pokemon_entry(37, "Vulpix", generation, version_group, Type::Fire, None)
            .with_abilities([AbilityId::new(99)]),
        move_entry(2, "Ember", generation, version_group, 40, Type::Fire, false),
        vec![TypeMatchup {
            attacking_type: Type::Fire,
            defending_type: Type::Fire,
            modifier_percent: 50,
        }],
        vec![ability_entry(
            99,
            "Flash Fire",
            generation,
            [PokemonId::new(37)],
        )],
        vec![],
    );

    assert_damage_matches_smogon(
        "flash fire immunity",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(4), 200)
            .with_level(50)
            .with_moves([MoveId::new(2)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(39, 52, 43, 60, 50, 65)),
        BattlePokemon::new(PokemonId::new(37), 200)
            .with_level(50)
            .with_ability(AbilityId::new(99))
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(38, 41, 40, 50, 65, 65)),
        MoveId::new(2),
        SmogonCalcRequest {
            generation: 4,
            attacker: SmogonPokemon {
                name: String::from("Charmander"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Vulpix"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: Some(String::from("Flash Fire")),
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Ember"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_fur_coat_physical_defense_boost() {
    let generation = Generation::Gen8;
    let version_group = "sword-shield";
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(133, "Eevee", generation, version_group, Type::Normal, None),
        pokemon_entry(700, "Sylveon", generation, version_group, Type::Fairy, None)
            .with_abilities([AbilityId::new(100)]),
        move_entry(
            1,
            "Tackle",
            generation,
            version_group,
            40,
            Type::Normal,
            true,
        ),
        vec![],
        vec![ability_entry(
            100,
            "Fur Coat",
            generation,
            [PokemonId::new(700)],
        )],
        vec![],
    );

    assert_damage_matches_smogon(
        "fur coat",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(133), 200)
            .with_level(50)
            .with_moves([MoveId::new(1)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(55, 55, 50, 45, 65, 55)),
        BattlePokemon::new(PokemonId::new(700), 200)
            .with_level(50)
            .with_ability(AbilityId::new(100))
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(95, 65, 65, 110, 130, 60)),
        MoveId::new(1),
        SmogonCalcRequest {
            generation: 8,
            attacker: SmogonPokemon {
                name: String::from("Eevee"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Sylveon"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: Some(String::from("Fur Coat")),
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Tackle"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_ice_scales_special_defense_boost() {
    let generation = Generation::Gen8;
    let version_group = "sword-shield";
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(
            25,
            "Pikachu",
            generation,
            version_group,
            Type::Electric,
            None,
        ),
        pokemon_entry(
            872,
            "Snom",
            generation,
            version_group,
            Type::Ice,
            Some(Type::Bug),
        )
        .with_abilities([AbilityId::new(101)]),
        move_entry(
            85,
            "Thunderbolt",
            generation,
            version_group,
            90,
            Type::Electric,
            false,
        ),
        vec![],
        vec![ability_entry(
            101,
            "Ice Scales",
            generation,
            [PokemonId::new(872)],
        )],
        vec![],
    );

    assert_damage_matches_smogon(
        "ice scales",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(25), 200)
            .with_level(50)
            .with_moves([MoveId::new(85)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(35, 55, 40, 50, 50, 90)),
        BattlePokemon::new(PokemonId::new(872), 200)
            .with_level(50)
            .with_ability(AbilityId::new(101))
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(30, 25, 35, 45, 30, 20)),
        MoveId::new(85),
        SmogonCalcRequest {
            generation: 8,
            attacker: SmogonPokemon {
                name: String::from("Pikachu"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Snom"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: Some(String::from("Ice Scales")),
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Thunderbolt"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_marvel_scale_with_status() {
    let generation = Generation::Gen4;
    let version_group = "diamond-pearl";
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(133, "Eevee", generation, version_group, Type::Normal, None),
        pokemon_entry(
            147,
            "Dratini",
            generation,
            version_group,
            Type::Dragon,
            None,
        )
        .with_abilities([AbilityId::new(102)]),
        move_entry(
            1,
            "Tackle",
            generation,
            version_group,
            35,
            Type::Normal,
            true,
        ),
        vec![],
        vec![ability_entry(
            102,
            "Marvel Scale",
            generation,
            [PokemonId::new(147)],
        )],
        vec![],
    );

    assert_damage_matches_smogon(
        "marvel scale",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(133), 200)
            .with_level(50)
            .with_moves([MoveId::new(1)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(55, 55, 50, 45, 65, 55)),
        BattlePokemon::new(PokemonId::new(147), 200)
            .with_level(50)
            .with_ability(AbilityId::new(102))
            .with_status_condition(StatusCondition::Burn)
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(41, 64, 45, 50, 50, 50)),
        MoveId::new(1),
        SmogonCalcRequest {
            generation: 4,
            attacker: SmogonPokemon {
                name: String::from("Eevee"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Dratini"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: Some(String::from("Marvel Scale")),
                status: Some(String::from("brn")),
            },
            move_data: SmogonMove {
                name: String::from("Tackle"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_toxic_boost_with_poison() {
    let generation = Generation::Gen5;
    let version_group = "black-white";
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(
            161,
            "Sentret",
            generation,
            version_group,
            Type::Normal,
            None,
        )
        .with_abilities([AbilityId::new(103)]),
        pokemon_entry(300, "Skitty", generation, version_group, Type::Normal, None),
        move_entry(
            1,
            "Tackle",
            generation,
            version_group,
            50,
            Type::Normal,
            true,
        ),
        vec![],
        vec![ability_entry(
            103,
            "Toxic Boost",
            generation,
            [PokemonId::new(161)],
        )],
        vec![],
    );

    assert_damage_matches_smogon(
        "toxic boost",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(161), 200)
            .with_level(50)
            .with_ability(AbilityId::new(103))
            .with_status_condition(StatusCondition::Poison)
            .with_moves([MoveId::new(1)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(35, 46, 34, 35, 45, 20)),
        BattlePokemon::new(PokemonId::new(300), 200)
            .with_level(50)
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(50, 45, 45, 35, 35, 50)),
        MoveId::new(1),
        SmogonCalcRequest {
            generation: 5,
            attacker: SmogonPokemon {
                name: String::from("Sentret"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: Some(String::from("Toxic Boost")),
                status: Some(String::from("psn")),
            },
            defender: SmogonPokemon {
                name: String::from("Skitty"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Tackle"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn local_damage_increases_for_toxic_boost_fixture() {
    let generation = Generation::Gen5;
    let version_group = "black-white";
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(
            161,
            "Sentret",
            generation,
            version_group,
            Type::Normal,
            None,
        )
        .with_abilities([AbilityId::new(103)]),
        pokemon_entry(300, "Skitty", generation, version_group, Type::Normal, None),
        move_entry(
            1,
            "Tackle",
            generation,
            version_group,
            50,
            Type::Normal,
            true,
        ),
        vec![],
        vec![ability_entry(
            103,
            "Toxic Boost",
            generation,
            [PokemonId::new(161)],
        )],
        vec![],
    );

    let version_group = VersionGroup::new(generation, version_group);
    let mechanics = StubMechanics::new(
        generation,
        MechanicsFlavor::CartridgeAccurate,
        version_group.clone(),
    );
    let baseline = BattleState::from_teams(
        snapshot.clone(),
        mechanics.clone(),
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(161), 200)
                .with_level(50)
                .with_moves([MoveId::new(1)])
                .with_ivs(max_ivs())
                .with_evs(StatLine::zero())
                .with_base_stats(StatLine::new(35, 46, 34, 35, 45, 20))]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(300), 200)
                .with_level(50)
                .with_ivs(max_ivs())
                .with_evs(StatLine::zero())
                .with_base_stats(StatLine::new(50, 45, 45, 35, 35, 50))]),
            TeamSlot::new(0),
        ),
    )
    .unwrap();
    let boosted = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(161), 200)
                .with_level(50)
                .with_ability(AbilityId::new(103))
                .with_status_condition(StatusCondition::Poison)
                .with_moves([MoveId::new(1)])
                .with_ivs(max_ivs())
                .with_evs(StatLine::zero())
                .with_base_stats(StatLine::new(35, 46, 34, 35, 45, 20))]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(300), 200)
                .with_level(50)
                .with_ivs(max_ivs())
                .with_evs(StatLine::zero())
                .with_base_stats(StatLine::new(50, 45, 45, 35, 35, 50))]),
            TeamSlot::new(0),
        ),
    )
    .unwrap();

    let baseline_damage = baseline
        .validate_move_against_reference(
            &LocalReference,
            Side::Left,
            FieldSlot::new(0),
            MoveId::new(1),
        )
        .unwrap()
        .local
        .damage;
    let boosted_damage = boosted
        .validate_move_against_reference(
            &LocalReference,
            Side::Left,
            FieldSlot::new(0),
            MoveId::new(1),
        )
        .unwrap()
        .local
        .damage;

    assert!(boosted_damage.min > baseline_damage.min);
    assert!(boosted_damage.max > baseline_damage.max);
}

#[test]
fn matches_smogon_calc_for_technician_boost() {
    let generation = Generation::Gen4;
    let version_group = "diamond-pearl";
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(52, "Meowth", generation, version_group, Type::Normal, None)
            .with_abilities([AbilityId::new(104)]),
        pokemon_entry(300, "Skitty", generation, version_group, Type::Normal, None),
        move_entry(
            98,
            "Quick Attack",
            generation,
            version_group,
            40,
            Type::Normal,
            true,
        ),
        vec![],
        vec![ability_entry(
            104,
            "Technician",
            generation,
            [PokemonId::new(52)],
        )],
        vec![],
    );

    assert_damage_matches_smogon(
        "technician",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(52), 200)
            .with_level(50)
            .with_ability(AbilityId::new(104))
            .with_moves([MoveId::new(98)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(40, 45, 35, 40, 40, 90)),
        BattlePokemon::new(PokemonId::new(300), 200)
            .with_level(50)
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(50, 45, 45, 35, 35, 50)),
        MoveId::new(98),
        SmogonCalcRequest {
            generation: 4,
            attacker: SmogonPokemon {
                name: String::from("Meowth"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: Some(String::from("Technician")),
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Skitty"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Quick Attack"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_blaze_low_hp_boost() {
    let generation = Generation::Gen4;
    let version_group = "diamond-pearl";
    let attacker_max_hp = hp_stat(39, 50);
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(4, "Charmander", generation, version_group, Type::Fire, None)
            .with_abilities([AbilityId::new(105)]),
        pokemon_entry(
            1,
            "Bulbasaur",
            generation,
            version_group,
            Type::Grass,
            Some(Type::Poison),
        ),
        move_entry(2, "Ember", generation, version_group, 40, Type::Fire, false),
        vec![TypeMatchup {
            attacking_type: Type::Fire,
            defending_type: Type::Grass,
            modifier_percent: 200,
        }],
        vec![ability_entry(105, "Blaze", generation, [PokemonId::new(4)])],
        vec![],
    );

    assert_damage_matches_smogon(
        "blaze",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(4), attacker_max_hp)
            .with_current_hp(attacker_max_hp / 3)
            .with_level(50)
            .with_ability(AbilityId::new(105))
            .with_moves([MoveId::new(2)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(39, 52, 43, 60, 50, 65)),
        BattlePokemon::new(PokemonId::new(1), 105)
            .with_level(50)
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(45, 49, 49, 65, 65, 45)),
        MoveId::new(2),
        SmogonCalcRequest {
            generation: 4,
            attacker: SmogonPokemon {
                name: String::from("Charmander"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: Some(attacker_max_hp / 3),
                item: None,
                ability: Some(String::from("Blaze")),
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Bulbasaur"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Ember"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_torrent_low_hp_boost() {
    let generation = Generation::Gen4;
    let version_group = "diamond-pearl";
    let attacker_max_hp = hp_stat(44, 50);
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(7, "Squirtle", generation, version_group, Type::Water, None)
            .with_abilities([AbilityId::new(106)]),
        pokemon_entry(4, "Charmander", generation, version_group, Type::Fire, None),
        move_entry(
            4,
            "Water Gun",
            generation,
            version_group,
            40,
            Type::Water,
            false,
        ),
        vec![TypeMatchup {
            attacking_type: Type::Water,
            defending_type: Type::Fire,
            modifier_percent: 200,
        }],
        vec![ability_entry(
            106,
            "Torrent",
            generation,
            [PokemonId::new(7)],
        )],
        vec![],
    );

    assert_damage_matches_smogon(
        "torrent",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(7), attacker_max_hp)
            .with_current_hp(attacker_max_hp / 3)
            .with_level(50)
            .with_ability(AbilityId::new(106))
            .with_moves([MoveId::new(4)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(44, 48, 65, 50, 64, 43)),
        BattlePokemon::new(PokemonId::new(4), 114)
            .with_level(50)
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(39, 52, 43, 60, 50, 65)),
        MoveId::new(4),
        SmogonCalcRequest {
            generation: 4,
            attacker: SmogonPokemon {
                name: String::from("Squirtle"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: Some(attacker_max_hp / 3),
                item: None,
                ability: Some(String::from("Torrent")),
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Charmander"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Water Gun"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_multiscale_at_full_hp() {
    let generation = Generation::Gen8;
    let version_group = "sword-shield";
    let defender_max_hp = hp_stat(91, 50);
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(
            25,
            "Pikachu",
            generation,
            version_group,
            Type::Electric,
            None,
        ),
        pokemon_entry(
            149,
            "Dragonite",
            generation,
            version_group,
            Type::Dragon,
            Some(Type::Flying),
        )
        .with_abilities([AbilityId::new(107)]),
        move_entry(
            85,
            "Thunderbolt",
            generation,
            version_group,
            90,
            Type::Electric,
            false,
        ),
        vec![
            TypeMatchup {
                attacking_type: Type::Electric,
                defending_type: Type::Dragon,
                modifier_percent: 50,
            },
            TypeMatchup {
                attacking_type: Type::Electric,
                defending_type: Type::Flying,
                modifier_percent: 200,
            },
        ],
        vec![ability_entry(
            107,
            "Multiscale",
            generation,
            [PokemonId::new(149)],
        )],
        vec![],
    );

    assert_damage_matches_smogon(
        "multiscale",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(25), 110)
            .with_level(50)
            .with_moves([MoveId::new(85)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(35, 55, 40, 50, 50, 90)),
        BattlePokemon::new(PokemonId::new(149), defender_max_hp)
            .with_current_hp(defender_max_hp)
            .with_level(50)
            .with_ability(AbilityId::new(107))
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(91, 134, 95, 100, 100, 80)),
        MoveId::new(85),
        SmogonCalcRequest {
            generation: 8,
            attacker: SmogonPokemon {
                name: String::from("Pikachu"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Dragonite"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: Some(defender_max_hp),
                item: None,
                ability: Some(String::from("Multiscale")),
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Thunderbolt"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_overgrow_low_hp_boost() {
    let generation = Generation::Gen4;
    let version_group = "diamond-pearl";
    let attacker_max_hp = hp_stat(45, 50);
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(
            1,
            "Bulbasaur",
            generation,
            version_group,
            Type::Grass,
            Some(Type::Poison),
        )
        .with_abilities([AbilityId::new(108)]),
        pokemon_entry(7, "Squirtle", generation, version_group, Type::Water, None),
        move_entry(
            22,
            "Vine Whip",
            generation,
            version_group,
            35,
            Type::Grass,
            true,
        ),
        vec![TypeMatchup {
            attacking_type: Type::Grass,
            defending_type: Type::Water,
            modifier_percent: 200,
        }],
        vec![ability_entry(
            108,
            "Overgrow",
            generation,
            [PokemonId::new(1)],
        )],
        vec![],
    );

    assert_damage_matches_smogon(
        "overgrow",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(1), attacker_max_hp)
            .with_current_hp(attacker_max_hp / 3)
            .with_level(50)
            .with_ability(AbilityId::new(108))
            .with_moves([MoveId::new(22)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(45, 49, 49, 65, 65, 45)),
        BattlePokemon::new(PokemonId::new(7), hp_stat(44, 50))
            .with_level(50)
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(44, 48, 65, 50, 64, 43)),
        MoveId::new(22),
        SmogonCalcRequest {
            generation: 4,
            attacker: SmogonPokemon {
                name: String::from("Bulbasaur"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: Some(attacker_max_hp / 3),
                item: None,
                ability: Some(String::from("Overgrow")),
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Squirtle"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Vine Whip"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_swarm_low_hp_boost() {
    let generation = Generation::Gen4;
    let version_group = "diamond-pearl";
    let attacker_max_hp = hp_stat(65, 50);
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(
            15,
            "Beedrill",
            generation,
            version_group,
            Type::Bug,
            Some(Type::Poison),
        )
        .with_abilities([AbilityId::new(109)]),
        pokemon_entry(63, "Abra", generation, version_group, Type::Psychic, None),
        move_entry(
            450,
            "Bug Bite",
            generation,
            version_group,
            60,
            Type::Bug,
            true,
        ),
        vec![TypeMatchup {
            attacking_type: Type::Bug,
            defending_type: Type::Psychic,
            modifier_percent: 200,
        }],
        vec![ability_entry(
            109,
            "Swarm",
            generation,
            [PokemonId::new(15)],
        )],
        vec![],
    );

    assert_damage_matches_smogon(
        "swarm",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(15), attacker_max_hp)
            .with_current_hp(attacker_max_hp / 3)
            .with_level(50)
            .with_ability(AbilityId::new(109))
            .with_moves([MoveId::new(450)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(65, 80, 40, 45, 80, 75)),
        BattlePokemon::new(PokemonId::new(63), hp_stat(25, 50))
            .with_level(50)
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(25, 20, 15, 105, 55, 90)),
        MoveId::new(450),
        SmogonCalcRequest {
            generation: 4,
            attacker: SmogonPokemon {
                name: String::from("Beedrill"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: Some(attacker_max_hp / 3),
                item: None,
                ability: Some(String::from("Swarm")),
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Abra"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Bug Bite"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_huge_power_attack_boost() {
    let generation = Generation::Gen4;
    let version_group = "diamond-pearl";
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(
            184,
            "Azumarill",
            generation,
            version_group,
            Type::Water,
            None,
        )
        .with_abilities([AbilityId::new(110)]),
        pokemon_entry(4, "Charmander", generation, version_group, Type::Fire, None),
        move_entry(
            127,
            "Waterfall",
            generation,
            version_group,
            80,
            Type::Water,
            true,
        ),
        vec![TypeMatchup {
            attacking_type: Type::Water,
            defending_type: Type::Fire,
            modifier_percent: 200,
        }],
        vec![ability_entry(
            110,
            "Huge Power",
            generation,
            [PokemonId::new(184)],
        )],
        vec![],
    );

    assert_damage_matches_smogon(
        "huge power",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(184), hp_stat(100, 50))
            .with_level(50)
            .with_ability(AbilityId::new(110))
            .with_moves([MoveId::new(127)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(100, 50, 80, 60, 80, 50)),
        BattlePokemon::new(PokemonId::new(4), hp_stat(39, 50))
            .with_level(50)
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(39, 52, 43, 60, 50, 65)),
        MoveId::new(127),
        SmogonCalcRequest {
            generation: 4,
            attacker: SmogonPokemon {
                name: String::from("Azumarill"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: Some(String::from("Huge Power")),
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Charmander"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Waterfall"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_defeatist_attack_drop() {
    let generation = Generation::Gen5;
    let version_group = "black-white";
    let attacker_max_hp = hp_stat(75, 50);
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(
            567,
            "Archeops",
            generation,
            version_group,
            Type::Rock,
            Some(Type::Flying),
        )
        .with_abilities([AbilityId::new(111)]),
        pokemon_entry(37, "Vulpix", generation, version_group, Type::Fire, None),
        move_entry(
            157,
            "Rock Slide",
            generation,
            version_group,
            75,
            Type::Rock,
            true,
        ),
        vec![TypeMatchup {
            attacking_type: Type::Rock,
            defending_type: Type::Fire,
            modifier_percent: 200,
        }],
        vec![ability_entry(
            111,
            "Defeatist",
            generation,
            [PokemonId::new(567)],
        )],
        vec![],
    );

    assert_damage_matches_smogon(
        "defeatist",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(567), attacker_max_hp)
            .with_current_hp(attacker_max_hp / 2)
            .with_level(50)
            .with_ability(AbilityId::new(111))
            .with_moves([MoveId::new(157)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(75, 140, 65, 112, 65, 110)),
        BattlePokemon::new(PokemonId::new(37), hp_stat(38, 50))
            .with_level(50)
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(38, 41, 40, 50, 65, 65)),
        MoveId::new(157),
        SmogonCalcRequest {
            generation: 5,
            attacker: SmogonPokemon {
                name: String::from("Archeops"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: Some(attacker_max_hp / 2),
                item: None,
                ability: Some(String::from("Defeatist")),
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Vulpix"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Rock Slide"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_sap_sipper_immunity() {
    let generation = Generation::Gen5;
    let version_group = "black-white";
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(
            1,
            "Bulbasaur",
            generation,
            version_group,
            Type::Grass,
            Some(Type::Poison),
        ),
        pokemon_entry(
            626,
            "Bouffalant",
            generation,
            version_group,
            Type::Normal,
            None,
        )
        .with_abilities([AbilityId::new(112)]),
        move_entry(
            22,
            "Vine Whip",
            generation,
            version_group,
            45,
            Type::Grass,
            true,
        ),
        vec![],
        vec![ability_entry(
            112,
            "Sap Sipper",
            generation,
            [PokemonId::new(626)],
        )],
        vec![],
    );

    assert_damage_matches_smogon(
        "sap sipper",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(1), hp_stat(45, 50))
            .with_level(50)
            .with_moves([MoveId::new(22)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(45, 49, 49, 65, 65, 45)),
        BattlePokemon::new(PokemonId::new(626), hp_stat(95, 50))
            .with_level(50)
            .with_ability(AbilityId::new(112))
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(95, 110, 95, 40, 95, 55)),
        MoveId::new(22),
        SmogonCalcRequest {
            generation: 5,
            attacker: SmogonPokemon {
                name: String::from("Bulbasaur"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Bouffalant"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: Some(String::from("Sap Sipper")),
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Vine Whip"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_lightning_rod_immunity() {
    let generation = Generation::Gen5;
    let version_group = "black-white";
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(
            25,
            "Pikachu",
            generation,
            version_group,
            Type::Electric,
            None,
        ),
        pokemon_entry(
            111,
            "Rhyhorn",
            generation,
            version_group,
            Type::Ground,
            Some(Type::Rock),
        )
        .with_abilities([AbilityId::new(113)]),
        move_entry(
            85,
            "Thunderbolt",
            generation,
            version_group,
            90,
            Type::Electric,
            false,
        ),
        vec![TypeMatchup {
            attacking_type: Type::Electric,
            defending_type: Type::Rock,
            modifier_percent: 200,
        }],
        vec![ability_entry(
            113,
            "Lightning Rod",
            generation,
            [PokemonId::new(111)],
        )],
        vec![],
    );

    assert_damage_matches_smogon(
        "lightning rod",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(25), hp_stat(35, 50))
            .with_level(50)
            .with_moves([MoveId::new(85)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(35, 55, 40, 50, 50, 90)),
        BattlePokemon::new(PokemonId::new(111), hp_stat(80, 50))
            .with_level(50)
            .with_ability(AbilityId::new(113))
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(80, 85, 95, 30, 30, 25)),
        MoveId::new(85),
        SmogonCalcRequest {
            generation: 5,
            attacker: SmogonPokemon {
                name: String::from("Pikachu"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Rhyhorn"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: Some(String::from("Lightning Rod")),
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Thunderbolt"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_storm_drain_immunity() {
    let generation = Generation::Gen5;
    let version_group = "black-white";
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(7, "Squirtle", generation, version_group, Type::Water, None),
        pokemon_entry(
            423,
            "Gastrodon",
            generation,
            version_group,
            Type::Water,
            Some(Type::Ground),
        )
        .with_abilities([AbilityId::new(114)]),
        move_entry(
            4,
            "Water Gun",
            generation,
            version_group,
            40,
            Type::Water,
            false,
        ),
        vec![TypeMatchup {
            attacking_type: Type::Water,
            defending_type: Type::Ground,
            modifier_percent: 200,
        }],
        vec![ability_entry(
            114,
            "Storm Drain",
            generation,
            [PokemonId::new(423)],
        )],
        vec![],
    );

    assert_damage_matches_smogon(
        "storm drain",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(7), hp_stat(44, 50))
            .with_level(50)
            .with_moves([MoveId::new(4)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(44, 48, 65, 50, 64, 43)),
        BattlePokemon::new(PokemonId::new(423), hp_stat(111, 50))
            .with_level(50)
            .with_ability(AbilityId::new(114))
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(111, 83, 68, 92, 82, 39)),
        MoveId::new(4),
        SmogonCalcRequest {
            generation: 5,
            attacker: SmogonPokemon {
                name: String::from("Squirtle"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Gastrodon"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: Some(String::from("Storm Drain")),
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Water Gun"),
            },
            field: None,
        },
        None,
        None,
    );
}

#[test]
fn matches_smogon_calc_for_solar_power_in_sun() {
    let generation = Generation::Gen5;
    let version_group = "black-white";
    let snapshot = single_move_fixture_with_support(
        generation,
        version_group,
        pokemon_entry(
            6,
            "Charizard",
            generation,
            version_group,
            Type::Fire,
            Some(Type::Flying),
        )
        .with_abilities([AbilityId::new(115)]),
        pokemon_entry(
            1,
            "Bulbasaur",
            generation,
            version_group,
            Type::Grass,
            Some(Type::Poison),
        ),
        move_entry(
            53,
            "Flamethrower",
            generation,
            version_group,
            95,
            Type::Fire,
            false,
        ),
        vec![TypeMatchup {
            attacking_type: Type::Fire,
            defending_type: Type::Grass,
            modifier_percent: 200,
        }],
        vec![ability_entry(
            115,
            "Solar Power",
            generation,
            [PokemonId::new(6)],
        )],
        vec![],
    );

    assert_damage_matches_smogon(
        "solar power",
        snapshot,
        generation,
        version_group,
        BattlePokemon::new(PokemonId::new(6), hp_stat(78, 50))
            .with_level(50)
            .with_ability(AbilityId::new(115))
            .with_moves([MoveId::new(53)])
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(78, 84, 78, 109, 85, 100)),
        BattlePokemon::new(PokemonId::new(1), hp_stat(45, 50))
            .with_level(50)
            .with_ivs(max_ivs())
            .with_evs(StatLine::zero())
            .with_base_stats(StatLine::new(45, 49, 49, 65, 65, 45)),
        MoveId::new(53),
        SmogonCalcRequest {
            generation: 5,
            attacker: SmogonPokemon {
                name: String::from("Charizard"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: Some(String::from("Solar Power")),
                status: None,
            },
            defender: SmogonPokemon {
                name: String::from("Bulbasaur"),
                level: 50,
                ivs: max_ivs(),
                evs: StatLine::zero(),
                boosts: StatStages::default(),
                current_hp: None,
                item: None,
                ability: None,
                status: None,
            },
            move_data: SmogonMove {
                name: String::from("Flamethrower"),
            },
            field: Some(SmogonField {
                terrain: None,
                weather: Some(String::from("Sun")),
            }),
        },
        None,
        Some(Weather::HarshSunlight { turns_remaining: 5 }),
    );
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
                base_stats: rp_pokemon::BaseStats::default(),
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
                base_stats: rp_pokemon::BaseStats::default(),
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
                priority: 0,
                target_key: String::from("selected-pokemon"),
                short_effect: None,
                move_type: Type::Dark,
                is_physical: true,
                pp: 0,
                crit_rate: 0,
                flags: Vec::new(),
            },
            MoveData {
                id: MoveId::new(33),
                name: String::from("Tackle"),
                generation: Generation::Gen3,
                version_group: VersionGroup::new(Generation::Gen3, "emerald"),
                power: Some(35),
                accuracy: Some(95),
                priority: 0,
                target_key: String::from("selected-pokemon"),
                short_effect: None,
                move_type: Type::Normal,
                is_physical: true,
                pp: 0,
                crit_rate: 0,
                flags: Vec::new(),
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
                base_stats: rp_pokemon::BaseStats::default(),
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
                base_stats: rp_pokemon::BaseStats::default(),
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
                priority: 0,
                target_key: String::from("selected-pokemon"),
                short_effect: None,
                move_type: Type::Grass,
                is_physical: true,
                pp: 0,
                crit_rate: 0,
                flags: Vec::new(),
            },
            MoveData {
                id: MoveId::new(33),
                name: String::from("Tackle"),
                generation: Generation::Gen8,
                version_group: VersionGroup::new(Generation::Gen8, "sword-shield"),
                power: Some(40),
                accuracy: Some(100),
                priority: 0,
                target_key: String::from("selected-pokemon"),
                short_effect: None,
                move_type: Type::Normal,
                is_physical: true,
                pp: 0,
                crit_rate: 0,
                flags: Vec::new(),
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

fn assert_damage_matches_smogon(
    label: &str,
    snapshot: DexSnapshot,
    generation: Generation,
    version_group_key: &str,
    attacker: BattlePokemon,
    defender: BattlePokemon,
    move_id: MoveId,
    request: SmogonCalcRequest,
    terrain: Option<Terrain>,
    weather: Option<Weather>,
) {
    let version_group = VersionGroup::new(generation, version_group_key);
    let mechanics = StubMechanics::new(
        generation,
        MechanicsFlavor::CartridgeAccurate,
        version_group.clone(),
    );
    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(BattleTeam::new(vec![attacker]), TeamSlot::new(0)),
        BattleSideSetup::singles(BattleTeam::new(vec![defender]), TeamSlot::new(0)),
    )
    .unwrap();
    if let Some(terrain) = terrain {
        battle = battle.with_terrain(terrain);
    }
    if let Some(weather) = weather {
        battle = battle.with_weather(weather);
    }

    let local = battle
        .validate_move_against_reference(&LocalReference, Side::Left, FieldSlot::new(0), move_id)
        .unwrap()
        .local;
    let smogon = support::smogon_damage_range(&request);

    assert_eq!(local.damage, smogon, "{label}");
}

fn assert_branch_damage_matches_smogon(
    snapshot: DexSnapshot,
    generation: Generation,
    version_group_key: &str,
    attacker: BattlePokemon,
    defender: BattlePokemon,
    move_id: MoveId,
    request: SmogonCalcRequest,
    expected_crit_probability: Probability,
    terrain: Option<Terrain>,
    weather: Option<Weather>,
) {
    let version_group = VersionGroup::new(generation, version_group_key);
    let mechanics = StubMechanics::new(
        generation,
        MechanicsFlavor::CartridgeAccurate,
        version_group.clone(),
    );
    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(BattleTeam::new(vec![attacker]), TeamSlot::new(0)),
        BattleSideSetup::singles(BattleTeam::new(vec![defender]), TeamSlot::new(0)),
    )
    .unwrap();
    if let Some(terrain) = terrain {
        battle = battle.with_terrain(terrain);
    }
    if let Some(weather) = weather {
        battle = battle.with_weather(weather);
    }

    let branches = battle
        .move_outcome_branches(
            Side::Left,
            FieldSlot::new(0),
            move_id,
            Side::Right,
            FieldSlot::new(0),
        )
        .unwrap();

    assert_eq!(branches.normal.damage, support::smogon_damage_range(&request));
    assert_eq!(
        branches.critical.damage,
        support::smogon_critical_hit_damage_range(&request)
    );
    assert_eq!(branches.critical_hit_chance, expected_crit_probability);
}

fn single_move_fixture(
    generation: Generation,
    version_group_key: &str,
    attacker: PokemonData,
    defender: PokemonData,
    move_data: MoveData,
    type_chart: Vec<TypeMatchup>,
) -> DexSnapshot {
    single_move_fixture_with_support(
        generation,
        version_group_key,
        attacker,
        defender,
        move_data,
        type_chart,
        Vec::new(),
        Vec::new(),
    )
}

fn single_move_fixture_with_support(
    generation: Generation,
    version_group_key: &str,
    attacker: PokemonData,
    defender: PokemonData,
    move_data: MoveData,
    type_chart: Vec<TypeMatchup>,
    abilities: Vec<AbilityData>,
    items: Vec<ItemData>,
) -> DexSnapshot {
    DexSnapshot {
        pokemon: vec![attacker.clone(), defender],
        moves: vec![move_data.clone()],
        abilities,
        items,
        learnsets: vec![LearnsetEntry {
            pokemon_id: attacker.id,
            move_id: move_data.id,
            version_group: VersionGroup::new(generation, version_group_key),
            learn_method_key: String::from("test"),
            level_learned_at: 1,
        }],
        type_chart,
        ..DexSnapshot::default()
    }
}

fn pokemon_entry(
    id: u32,
    name: &str,
    generation: Generation,
    version_group_key: &str,
    primary_type: Type,
    secondary_type: Option<Type>,
) -> PokemonData {
    PokemonData {
        id: PokemonId::new(id),
        species_id: SpeciesId::new(id),
        name: String::from(name),
        generation,
        version_group: VersionGroup::new(generation, version_group_key),
        primary_type,
        secondary_type,
        ability_ids: vec![],
        item_ids: vec![],
        base_stats: rp_pokemon::BaseStats::default(),
    }
}

trait PokemonEntryExt {
    fn with_abilities(self, ability_ids: impl IntoIterator<Item = AbilityId>) -> Self;
    fn with_items(self, item_ids: impl IntoIterator<Item = rp_core::ItemId>) -> Self;
}

impl PokemonEntryExt for PokemonData {
    fn with_abilities(mut self, ability_ids: impl IntoIterator<Item = AbilityId>) -> Self {
        self.ability_ids = ability_ids.into_iter().collect();
        self
    }

    fn with_items(mut self, item_ids: impl IntoIterator<Item = rp_core::ItemId>) -> Self {
        self.item_ids = item_ids.into_iter().collect();
        self
    }
}

fn move_entry(
    id: u32,
    name: &str,
    generation: Generation,
    version_group_key: &str,
    power: u16,
    move_type: Type,
    is_physical: bool,
) -> MoveData {
    move_entry_with_crit_rate(
        id,
        name,
        generation,
        version_group_key,
        power,
        move_type,
        is_physical,
        0,
    )
}

fn move_entry_with_crit_rate(
    id: u32,
    name: &str,
    generation: Generation,
    version_group_key: &str,
    power: u16,
    move_type: Type,
    is_physical: bool,
    crit_rate: u8,
) -> MoveData {
    MoveData {
        id: MoveId::new(id),
        name: String::from(name),
        generation,
        version_group: VersionGroup::new(generation, version_group_key),
        power: Some(power),
        accuracy: Some(100),
        priority: 0,
        target_key: String::from("selected-pokemon"),
        short_effect: None,
        move_type,
        is_physical,
        pp: 0,
        crit_rate,
        flags: Vec::new(),
    }
}

fn ability_entry(
    id: u32,
    name: &str,
    generation: Generation,
    pokemon_ids: impl IntoIterator<Item = PokemonId>,
) -> AbilityData {
    AbilityData {
        id: AbilityId::new(id),
        name: String::from(name),
        generation,
        is_main_series: true,
        short_effect: None,
        pokemon_ids: pokemon_ids.into_iter().collect(),
    }
}

fn item_entry(id: u32, name: &str, generation: Generation, version_group_key: &str) -> ItemData {
    ItemData {
        id: rp_core::ItemId::new(id),
        name: String::from(name),
        generation,
        version_group: VersionGroup::new(generation, version_group_key),
        cost: 0,
        fling_power: None,
        category: String::from("held-items"),
        held_by_pokemon_ids: Vec::new(),
    }
}

fn max_ivs() -> StatLine {
    StatLine::new(31, 31, 31, 31, 31, 31)
}

fn hp_stat(base_hp: u16, level: u8) -> u16 {
    calculate_hp_stat(base_hp, 31, 0, level)
}
