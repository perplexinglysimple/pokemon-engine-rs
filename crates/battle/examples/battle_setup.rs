use rp_battle::{
    BattleAction, BattlePokemon, BattleSideSetup, BattleState, BattleStyle, BattleTeam,
    BroughtSlot, FieldSlot, MoveOutcome, ReferenceCase, ReferenceEngine, ResolvedTurn, Side,
    StatLine, StatStages, StatusCondition, TeamSlot, Terrain, VolatileCondition,
};
use rp_core::{
    AbilityId, Generation, ItemId, MechanicsFlavor, MoveId, PokemonId, SpeciesId, VersionGroup,
};
use rp_pokemon::{AbilityData, DexSnapshot, ItemData, LearnsetEntry, MoveData, PokemonData, Type};

fn main() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = rp_battle::mechanics::StubMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
    );

    let mut battle = BattleState::from_teams(
        sample_snapshot(),
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100)
                    .with_nickname("Bulby")
                    .with_ability(AbilityId::new(1))
                    .with_item(ItemId::new(1))
                    .with_moves([MoveId::new(1)])
                    .with_ivs(StatLine::new(31, 0, 31, 31, 31, 31))
                    .with_evs(StatLine::new(4, 0, 0, 252, 0, 252))
                    .with_base_stats(StatLine::new(78, 84, 78, 100, 85, 78))
                    .with_stat_stages(StatStages {
                        special_attack: 2,
                        ..StatStages::default()
                    })
                    .with_status_condition(StatusCondition::Burn)
                    .with_volatile_conditions([
                        VolatileCondition::LeechSeed,
                        VolatileCondition::Protect,
                    ]),
                BattlePokemon::new(PokemonId::new(3), 90)
                    .with_nickname("Shell")
                    .with_moves([MoveId::new(2)])
                    .with_base_stats(StatLine::new(79, 83, 100, 85, 105, 78)),
                BattlePokemon::new(PokemonId::new(1), 100)
                    .with_nickname("Reserve-A")
                    .with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90)
                    .with_nickname("Not Brought")
                    .with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(1), 100)
                    .with_nickname("Reserve-B")
                    .with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90)
                    .with_nickname("Bench")
                    .with_moves([MoveId::new(2)]),
            ]),
            TeamSlot::new(0),
        )
        .with_brought([
            TeamSlot::new(0),
            TeamSlot::new(1),
            TeamSlot::new(2),
            TeamSlot::new(4),
        ]),
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95)
                    .with_nickname("Blaze")
                    .with_ability(AbilityId::new(2))
                    .with_moves([MoveId::new(2)])
                    .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                    .with_evs(StatLine::new(0, 0, 0, 252, 4, 252))
                    .with_base_stats(StatLine::new(78, 84, 78, 109, 85, 100))
                    .with_stat_stages(StatStages {
                        evasion: 1,
                        ..StatStages::default()
                    })
                    .with_status_condition(StatusCondition::Toxic { counter: 2 })
                    .with_volatile_conditions([VolatileCondition::Confusion {
                        turns_remaining: 2,
                    }]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            TeamSlot::new(0),
        )
        .with_brought([
            TeamSlot::new(0),
            TeamSlot::new(1),
            TeamSlot::new(3),
            TeamSlot::new(5),
        ]),
    )
    .unwrap()
    .with_terrain(Terrain::Grassy { turns_remaining: 5 });

    println!("Terrain: {:?}", battle.terrain);
    println!(
        "Left brought: {:?}",
        battle.brought_slots(Side::Left).unwrap()
    );
    println!(
        "Right brought: {:?}",
        battle.brought_slots(Side::Right).unwrap()
    );
    println!(
        "Left on-field brought slots: {:?}",
        battle.active_brought_slots(Side::Left).unwrap()
    );
    println!(
        "Right on-field brought slots: {:?}",
        battle.active_brought_slots(Side::Right).unwrap()
    );
    println!(
        "Left field slot 0 maps to team slot {:?}",
        battle
            .active_team_slot(Side::Left, FieldSlot::new(0))
            .unwrap()
    );
    println!("Left active: {:?}", battle.on_field(Side::Left).unwrap());
    println!("Right active: {:?}", battle.on_field(Side::Right).unwrap());
    println!(
        "Left brought slot 1: {:?}",
        battle
            .brought_pokemon(Side::Left, BroughtSlot::new(1))
            .unwrap()
    );

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(1),
                target_slot: FieldSlot::new(0),
            },
        )
        .unwrap();
    battle
        .queue_action(
            Side::Right,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(2),
                target_slot: FieldSlot::new(0),
            },
        )
        .unwrap();

    println!(
        "Example switch target is brought slot {:?}",
        BroughtSlot::new(1)
    );
    let reference_validation = battle
        .validate_move_against_reference(
            &ExampleReference,
            Side::Left,
            FieldSlot::new(0),
            MoveId::new(1),
        )
        .unwrap();
    println!(
        "Reference validation matches: {} (local={:?}, reference={:?})",
        reference_validation.matches(),
        reference_validation.local,
        reference_validation.reference
    );
    let resolved = battle.resolve_turn().unwrap();
    print_turn(resolved);
}

fn print_turn(resolved: ResolvedTurn) {
    println!("Resolved turn {}", resolved.turn);
    for event in resolved.events {
        println!("  {:?}", event);
    }
}

struct ExampleReference;

impl ReferenceEngine for ExampleReference {
    fn validate_move_case(&self, case: &ReferenceCase) -> MoveOutcome {
        case.expected
    }
}

fn sample_snapshot() -> DexSnapshot {
    DexSnapshot {
        pokemon: vec![
            PokemonData {
                id: PokemonId::new(1),
                species_id: SpeciesId::new(1),
                name: String::from("bulbasaur"),
                generation: Generation::Gen1,
                version_group: VersionGroup::new(Generation::Gen1, "red-blue"),
                primary_type: Type::Grass,
                secondary_type: Some(Type::Poison),
                ability_ids: vec![AbilityId::new(1)],
                item_ids: vec![ItemId::new(1)],
                base_stats: rp_pokemon::BaseStats::default(),
            },
            PokemonData {
                id: PokemonId::new(2),
                species_id: SpeciesId::new(4),
                name: String::from("charmander"),
                generation: Generation::Gen1,
                version_group: VersionGroup::new(Generation::Gen1, "red-blue"),
                primary_type: Type::Fire,
                secondary_type: None,
                ability_ids: vec![AbilityId::new(2)],
                item_ids: vec![],
                base_stats: rp_pokemon::BaseStats::default(),
            },
            PokemonData {
                id: PokemonId::new(3),
                species_id: SpeciesId::new(7),
                name: String::from("squirtle"),
                generation: Generation::Gen1,
                version_group: VersionGroup::new(Generation::Gen1, "red-blue"),
                primary_type: Type::Water,
                secondary_type: None,
                ability_ids: vec![],
                item_ids: vec![],
                base_stats: rp_pokemon::BaseStats::default(),
            },
        ],
        moves: vec![
            MoveData {
                id: MoveId::new(1),
                name: String::from("vine-whip"),
                generation: Generation::Gen1,
                version_group: VersionGroup::new(Generation::Gen1, "red-blue"),
                power: Some(40),
                accuracy: Some(95),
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
                id: MoveId::new(2),
                name: String::from("ember"),
                generation: Generation::Gen1,
                version_group: VersionGroup::new(Generation::Gen1, "red-blue"),
                power: Some(40),
                accuracy: Some(100),
                priority: 0,
                target_key: String::from("selected-pokemon"),
                short_effect: None,
                move_type: Type::Fire,
                is_physical: false,
                pp: 0,
                crit_rate: 0,
                flags: Vec::new(),
            },
        ],
        abilities: vec![
            AbilityData {
                id: AbilityId::new(1),
                name: String::from("overgrow"),
                generation: Generation::Gen3,
                is_main_series: true,
                short_effect: None,
                pokemon_ids: vec![PokemonId::new(1)],
            },
            AbilityData {
                id: AbilityId::new(2),
                name: String::from("blaze"),
                generation: Generation::Gen3,
                is_main_series: true,
                short_effect: None,
                pokemon_ids: vec![PokemonId::new(2)],
            },
        ],
        items: vec![ItemData {
            id: ItemId::new(1),
            name: String::from("oran-berry"),
            generation: Generation::Gen3,
            version_group: VersionGroup::new(Generation::Gen1, "red-blue"),
            cost: 20,
            fling_power: None,
            category: String::from("held-items"),
            held_by_pokemon_ids: vec![PokemonId::new(1)],
        }],
        learnsets: vec![
            LearnsetEntry {
                pokemon_id: PokemonId::new(1),
                move_id: MoveId::new(1),
                version_group: VersionGroup::new(Generation::Gen1, "red-blue"),
                learn_method_key: String::from("level-up"),
                level_learned_at: 1,
            },
            LearnsetEntry {
                pokemon_id: PokemonId::new(2),
                move_id: MoveId::new(2),
                version_group: VersionGroup::new(Generation::Gen1, "red-blue"),
                learn_method_key: String::from("level-up"),
                level_learned_at: 7,
            },
            LearnsetEntry {
                pokemon_id: PokemonId::new(3),
                move_id: MoveId::new(2),
                version_group: VersionGroup::new(Generation::Gen1, "red-blue"),
                learn_method_key: String::from("tm"),
                level_learned_at: 0,
            },
        ],
        forms: vec![],
        type_chart: vec![],
    }
}
