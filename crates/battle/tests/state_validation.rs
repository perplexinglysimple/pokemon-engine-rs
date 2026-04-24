mod support;

use rp_battle::{
    Accuracy, BattleAction, BattleMechanics, BattlePokemon, BattleSideSetup, BattleState,
    BattleStateError, BattleStyle, BattleTeam, BattleTurnEvent, BroughtSlot, DamageRange,
    FieldSlot, MoveOutcome, Probability, Side, StatLine, StatStages, StatusCondition, TeamSlot,
    Terrain, VolatileCondition, Weather,
};
use rp_core::{AbilityId, Generation, ItemId, MechanicsFlavor, MoveId, PokemonId, VersionGroup};
use rp_pokemon::{MoveData, Type};

use rp_battle::mechanics::StubMechanics;

#[test]
fn interface_example_models_team_preview_brought_subset_and_field_state() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 10, max: 10 },
        Accuracy::chance(100),
    );

    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        preview_left_side(),
        preview_right_side(),
    )
    .unwrap()
    .with_terrain(Terrain::Grassy { turns_remaining: 5 });

    assert_eq!(battle.terrain, Some(Terrain::Grassy { turns_remaining: 5 }));
    assert_eq!(battle.team(Side::Left).unwrap().pokemon.len(), 6);
    assert_eq!(
        battle.brought_slots(Side::Left).unwrap(),
        vec![
            TeamSlot::new(0),
            TeamSlot::new(1),
            TeamSlot::new(2),
            TeamSlot::new(4)
        ]
    );
    assert_eq!(
        battle.brought_slots(Side::Right).unwrap(),
        vec![
            TeamSlot::new(0),
            TeamSlot::new(1),
            TeamSlot::new(3),
            TeamSlot::new(5)
        ]
    );
    assert_eq!(
        battle.active_brought_slots(Side::Left).unwrap(),
        [BroughtSlot::new(0)]
    );
    assert_eq!(
        battle
            .active_team_slot(Side::Left, FieldSlot::new(0))
            .unwrap(),
        TeamSlot::new(0)
    );
    assert_eq!(
        battle
            .brought_pokemon(Side::Left, BroughtSlot::new(1))
            .unwrap()
            .pokemon_id,
        PokemonId::new(3)
    );

    let left_active = battle.on_field(Side::Left).unwrap();
    assert_eq!(left_active[0].pokemon_id, PokemonId::new(1));
    assert_eq!(left_active[0].status_condition, Some(StatusCondition::Burn));
    assert_eq!(
        left_active[0].volatile_conditions,
        vec![VolatileCondition::LeechSeed, VolatileCondition::Protect]
    );
    assert_eq!(left_active[0].ivs.speed, 31);
    assert_eq!(left_active[0].evs.special_attack, 252);
    assert_eq!(left_active[0].base_stats.special_attack, 100);
    assert_eq!(left_active[0].stat_stages.special_attack, 2);

    assert_eq!(
        battle.on_field(Side::Right).unwrap()[0].pokemon_id,
        PokemonId::new(2)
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

    let resolved = battle.resolve_turn().unwrap();

    assert_eq!(
        resolved.events,
        vec![
            BattleTurnEvent::MoveBlockedByProtect {
                side: Side::Right,
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(2),
                target_side: Side::Left,
                target_slot: FieldSlot::new(0),
            },
            BattleTurnEvent::MoveUsed {
                side: Side::Left,
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(1),
                target_side: Side::Right,
                target_slot: FieldSlot::new(0),
                outcome: MoveOutcome {
                    damage: DamageRange { min: 10, max: 10 },
                    accuracy: Accuracy::chance(100),
                },
                target_hp_before: 95,
                target_hp_after: 85,
            },
            BattleTurnEvent::StatusConditionDamage {
                side: Side::Left,
                active_slot: FieldSlot::new(0),
                team_slot: TeamSlot::new(0),
                status_condition: StatusCondition::Burn,
                hp_before: 100,
                hp_after: 94,
            },
            BattleTurnEvent::StatusConditionDamage {
                side: Side::Right,
                active_slot: FieldSlot::new(0),
                team_slot: TeamSlot::new(0),
                status_condition: StatusCondition::Toxic { counter: 2 },
                hp_before: 85,
                hp_after: 74,
            },
        ]
    );
}

#[test]
fn rejects_on_field_pokemon_outside_brought_subset() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 10, max: 10 },
        Accuracy::chance(100),
    );

    let error = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            TeamSlot::new(1),
        )
        .with_brought([TeamSlot::new(0)]),
        sample_right_side(95),
    )
    .unwrap_err();

    assert_eq!(
        error,
        BattleStateError::OnFieldPokemonNotBrought {
            side: Side::Left,
            team_slot: TeamSlot::new(1),
        }
    );
}

#[test]
fn legal_actions_include_known_moves_and_available_switches() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 10, max: 10 },
        Accuracy::chance(100),
    );
    let battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        preview_left_side(),
        preview_right_side(),
    )
    .unwrap();

    let actions = battle.legal_actions(Side::Left).unwrap();

    assert_eq!(
        actions,
        vec![
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(1),
                target_slot: FieldSlot::new(0),
            },
            BattleAction::Switch {
                active_slot: FieldSlot::new(0),
                target: BroughtSlot::new(1),
            },
            BattleAction::Switch {
                active_slot: FieldSlot::new(0),
                target: BroughtSlot::new(2),
            },
            BattleAction::Switch {
                active_slot: FieldSlot::new(0),
                target: BroughtSlot::new(3),
            },
        ]
    );
}

#[test]
fn legal_actions_drop_moves_for_fainted_active_pokemon() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 10, max: 10 },
        Accuracy::chance(100),
    );
    let battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100)
                    .with_current_hp(0)
                    .with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            TeamSlot::new(0),
        ),
        sample_right_side(95),
    )
    .unwrap();

    let actions = battle.legal_actions(Side::Left).unwrap();

    assert_eq!(
        actions,
        vec![BattleAction::Switch {
            active_slot: FieldSlot::new(0),
            target: BroughtSlot::new(1),
        }]
    );
}

#[test]
fn legal_actions_skip_moves_with_no_pp() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 10, max: 10 },
        Accuracy::chance(100),
    );
    let battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100)
                    .with_moves([MoveId::new(1), MoveId::new(3)])
                    .with_current_pp([0, 1]),
            ]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)])]),
            TeamSlot::new(0),
        ),
    )
    .unwrap();

    assert_eq!(
        battle.legal_actions(Side::Left).unwrap(),
        vec![BattleAction::UseMove {
            active_slot: FieldSlot::new(0),
            move_id: MoveId::new(3),
            target_slot: FieldSlot::new(0),
        }]
    );
}

#[test]
fn legal_actions_use_struggle_when_all_moves_are_out_of_pp() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group.clone(),
        DamageRange { min: 10, max: 10 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    snapshot.moves.push(MoveData {
        id: MoveId::new(99),
        name: String::from("Struggle"),
        generation: Generation::Gen1,
        version_group,
        power: Some(50),
        accuracy: None,
        priority: 0,
        target_key: String::from("selected-pokemon"),
        short_effect: Some(String::from("Used only if all PP are gone.")),
        move_type: Type::Normal,
        is_physical: true,
        pp: 1,
        crit_rate: 0,
        flags: Vec::new(),
    });
    let battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100)
                    .with_moves([MoveId::new(1), MoveId::new(3)])
                    .with_current_pp([0, 0]),
            ]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)])]),
            TeamSlot::new(0),
        ),
    )
    .unwrap();

    assert_eq!(
        battle.legal_actions(Side::Left).unwrap(),
        vec![BattleAction::UseMove {
            active_slot: FieldSlot::new(0),
            move_id: MoveId::new(99),
            target_slot: FieldSlot::new(0),
        }]
    );
}

#[test]
fn queue_action_rejects_moves_with_no_pp() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 10, max: 10 },
        Accuracy::chance(100),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100)
                    .with_moves([MoveId::new(1)])
                    .with_current_pp([0]),
            ]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)])]),
            TeamSlot::new(0),
        ),
    )
    .unwrap();

    let error = battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(1),
                target_slot: FieldSlot::new(0),
            },
        )
        .unwrap_err();

    assert_eq!(
        error,
        BattleStateError::MoveOutOfPp {
            pokemon_id: PokemonId::new(1),
            move_id: MoveId::new(1),
        }
    );
}

#[test]
fn exhausted_pokemon_can_resolve_struggle_turns() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group.clone(),
        DamageRange { min: 10, max: 10 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    snapshot.moves.push(MoveData {
        id: MoveId::new(99),
        name: String::from("Struggle"),
        generation: Generation::Gen1,
        version_group,
        power: Some(50),
        accuracy: None,
        priority: 0,
        target_key: String::from("selected-pokemon"),
        short_effect: Some(String::from("Used only if all PP are gone.")),
        move_type: Type::Normal,
        is_physical: true,
        pp: 1,
        crit_rate: 0,
        flags: Vec::new(),
    });
    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100)
                    .with_moves([MoveId::new(1)])
                    .with_current_pp([0]),
            ]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)])]),
            TeamSlot::new(0),
        ),
    )
    .unwrap();

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(99),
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

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved.events.contains(&BattleTurnEvent::MoveUsed {
        side: Side::Left,
        active_slot: FieldSlot::new(0),
        move_id: MoveId::new(99),
        target_side: Side::Right,
        target_slot: FieldSlot::new(0),
        outcome: MoveOutcome {
            damage: DamageRange { min: 10, max: 10 },
            accuracy: Accuracy::chance(100),
        },
        target_hp_before: 95,
        target_hp_after: 85,
    }));
}

#[test]
fn legal_actions_support_doubles_active_slots() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 10, max: 10 },
        Accuracy::chance(100),
    );
    let battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap();

    let actions = battle.legal_actions(Side::Left).unwrap();

    assert_eq!(
        actions,
        vec![
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(1),
                target_slot: FieldSlot::new(0),
            },
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(1),
                target_slot: FieldSlot::new(1),
            },
            BattleAction::Switch {
                active_slot: FieldSlot::new(0),
                target: BroughtSlot::new(2),
            },
            BattleAction::Switch {
                active_slot: FieldSlot::new(0),
                target: BroughtSlot::new(3),
            },
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(4),
                target_slot: FieldSlot::new(0),
            },
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(4),
                target_slot: FieldSlot::new(1),
            },
            BattleAction::Switch {
                active_slot: FieldSlot::new(1),
                target: BroughtSlot::new(2),
            },
            BattleAction::Switch {
                active_slot: FieldSlot::new(1),
                target: BroughtSlot::new(3),
            },
        ]
    );
}

#[test]
fn legal_actions_generate_self_targets_for_user_moves() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 10, max: 10 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap()
        .target_key = String::from("user");
    let battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap();

    let actions = battle.legal_actions(Side::Left).unwrap();

    assert!(actions.contains(&BattleAction::UseMove {
        active_slot: FieldSlot::new(1),
        move_id: MoveId::new(4),
        target_slot: FieldSlot::new(1),
    }));
    assert!(!actions.contains(&BattleAction::UseMove {
        active_slot: FieldSlot::new(1),
        move_id: MoveId::new(4),
        target_slot: FieldSlot::new(0),
    }));
}

#[test]
fn rejects_invalid_target_slot_for_user_moves() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 10, max: 10 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap()
        .target_key = String::from("user");
    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap();

    let error = battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(4),
                target_slot: FieldSlot::new(0),
            },
        )
        .unwrap_err();

    assert_eq!(
        error,
        BattleStateError::InvalidMoveTarget {
            move_id: MoveId::new(4),
            target_key: String::from("user"),
            active_slot: FieldSlot::new(1),
            target_slot: FieldSlot::new(0),
        }
    );
}

#[test]
fn user_target_moves_resolve_against_the_same_side() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap()
        .target_key = String::from("user");
    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap();

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(1),
                target_slot: FieldSlot::new(1),
            },
        )
        .unwrap();
    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(4),
                target_slot: FieldSlot::new(1),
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
    battle
        .queue_action(
            Side::Right,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(2),
                target_slot: FieldSlot::new(0),
            },
        )
        .unwrap();

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved.events.contains(&BattleTurnEvent::MoveUsed {
        side: Side::Left,
        active_slot: FieldSlot::new(1),
        move_id: MoveId::new(4),
        target_side: Side::Left,
        target_slot: FieldSlot::new(1),
        outcome: MoveOutcome {
            damage: DamageRange { min: 0, max: 0 },
            accuracy: Accuracy::chance(100),
        },
        target_hp_before: 90,
        target_hp_after: 90,
    }));
}

#[test]
fn user_or_ally_moves_can_target_a_teammate() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap()
        .target_key = String::from("user-or-ally");
    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap();

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(1),
                target_slot: FieldSlot::new(1),
            },
        )
        .unwrap();
    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(4),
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
    battle
        .queue_action(
            Side::Right,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(2),
                target_slot: FieldSlot::new(0),
            },
        )
        .unwrap();

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved.events.contains(&BattleTurnEvent::MoveUsed {
        side: Side::Left,
        active_slot: FieldSlot::new(1),
        move_id: MoveId::new(4),
        target_side: Side::Left,
        target_slot: FieldSlot::new(0),
        outcome: MoveOutcome {
            damage: DamageRange { min: 0, max: 0 },
            accuracy: Accuracy::chance(100),
        },
        target_hp_before: 100,
        target_hp_after: 100,
    }));
}

#[test]
fn ally_moves_reject_self_targets() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 10, max: 10 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap()
        .target_key = String::from("ally");
    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap();

    let error = battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(4),
                target_slot: FieldSlot::new(1),
            },
        )
        .unwrap_err();

    assert_eq!(
        error,
        BattleStateError::InvalidMoveTarget {
            move_id: MoveId::new(4),
            target_key: String::from("ally"),
            active_slot: FieldSlot::new(1),
            target_slot: FieldSlot::new(1),
        }
    );
}

#[test]
fn legal_actions_generate_one_choice_for_all_opponents_moves() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 10, max: 10 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(1))
        .unwrap()
        .target_key = String::from("all-opponents");
    let battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap();

    let actions = battle.legal_actions(Side::Left).unwrap();

    assert!(actions.contains(&BattleAction::UseMove {
        active_slot: FieldSlot::new(0),
        move_id: MoveId::new(1),
        target_slot: FieldSlot::new(0),
    }));
    assert!(!actions.contains(&BattleAction::UseMove {
        active_slot: FieldSlot::new(0),
        move_id: MoveId::new(1),
        target_slot: FieldSlot::new(1),
    }));
}

#[test]
fn all_opponents_moves_hit_each_live_opposing_slot() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 10, max: 10 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(1))
        .unwrap()
        .target_key = String::from("all-opponents");
    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap();

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(1),
                target_slot: FieldSlot::new(1),
            },
        )
        .unwrap();
    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(4),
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
    battle
        .queue_action(
            Side::Right,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(2),
                target_slot: FieldSlot::new(0),
            },
        )
        .unwrap();

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved.events.contains(&BattleTurnEvent::MoveUsed {
        side: Side::Left,
        active_slot: FieldSlot::new(0),
        move_id: MoveId::new(1),
        target_side: Side::Right,
        target_slot: FieldSlot::new(0),
        outcome: MoveOutcome {
            damage: DamageRange { min: 10, max: 10 },
            accuracy: Accuracy::chance(100),
        },
        target_hp_before: 95,
        target_hp_after: 85,
    }));
    assert!(resolved.events.contains(&BattleTurnEvent::MoveUsed {
        side: Side::Left,
        active_slot: FieldSlot::new(0),
        move_id: MoveId::new(1),
        target_side: Side::Right,
        target_slot: FieldSlot::new(1),
        outcome: MoveOutcome {
            damage: DamageRange { min: 10, max: 10 },
            accuracy: Accuracy::chance(100),
        },
        target_hp_before: 95,
        target_hp_after: 85,
    }));
}

#[test]
fn all_opponents_moves_can_queue_against_a_fainted_selected_slot() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 10, max: 10 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(1))
        .unwrap()
        .target_key = String::from("all-opponents");
    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95)
                    .with_current_hp(0)
                    .with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap();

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
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(4),
                target_slot: FieldSlot::new(1),
            },
        )
        .unwrap();
    battle
        .queue_action(
            Side::Right,
            BattleAction::Switch {
                active_slot: FieldSlot::new(0),
                target: BroughtSlot::new(2),
            },
        )
        .unwrap();
    battle
        .queue_action(
            Side::Right,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(2),
                target_slot: FieldSlot::new(0),
            },
        )
        .unwrap();

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved.events.contains(&BattleTurnEvent::MoveUsed {
        side: Side::Left,
        active_slot: FieldSlot::new(0),
        move_id: MoveId::new(1),
        target_side: Side::Right,
        target_slot: FieldSlot::new(1),
        outcome: MoveOutcome {
            damage: DamageRange { min: 10, max: 10 },
            accuracy: Accuracy::chance(100),
        },
        target_hp_before: 95,
        target_hp_after: 85,
    }));
}

#[test]
fn user_and_allies_moves_hit_each_live_friendly_slot() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap()
        .target_key = String::from("user-and-allies");
    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap();

    let actions = battle.legal_actions(Side::Left).unwrap();
    assert!(actions.contains(&BattleAction::UseMove {
        active_slot: FieldSlot::new(1),
        move_id: MoveId::new(4),
        target_slot: FieldSlot::new(1),
    }));
    assert!(!actions.contains(&BattleAction::UseMove {
        active_slot: FieldSlot::new(1),
        move_id: MoveId::new(4),
        target_slot: FieldSlot::new(0),
    }));

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(1),
                target_slot: FieldSlot::new(1),
            },
        )
        .unwrap();
    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(4),
                target_slot: FieldSlot::new(1),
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
    battle
        .queue_action(
            Side::Right,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(2),
                target_slot: FieldSlot::new(0),
            },
        )
        .unwrap();

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved.events.contains(&BattleTurnEvent::MoveUsed {
        side: Side::Left,
        active_slot: FieldSlot::new(1),
        move_id: MoveId::new(4),
        target_side: Side::Left,
        target_slot: FieldSlot::new(0),
        outcome: MoveOutcome {
            damage: DamageRange { min: 0, max: 0 },
            accuracy: Accuracy::chance(100),
        },
        target_hp_before: 100,
        target_hp_after: 100,
    }));
    assert!(resolved.events.contains(&BattleTurnEvent::MoveUsed {
        side: Side::Left,
        active_slot: FieldSlot::new(1),
        move_id: MoveId::new(4),
        target_side: Side::Left,
        target_slot: FieldSlot::new(1),
        outcome: MoveOutcome {
            damage: DamageRange { min: 0, max: 0 },
            accuracy: Accuracy::chance(100),
        },
        target_hp_before: 90,
        target_hp_after: 90,
    }));
}

#[test]
fn legal_actions_generate_one_choice_for_all_allies_moves() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap()
        .target_key = String::from("all-allies");
    let battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap();

    let actions = battle.legal_actions(Side::Left).unwrap();

    assert!(actions.contains(&BattleAction::UseMove {
        active_slot: FieldSlot::new(1),
        move_id: MoveId::new(4),
        target_slot: FieldSlot::new(0),
    }));
    assert!(!actions.contains(&BattleAction::UseMove {
        active_slot: FieldSlot::new(1),
        move_id: MoveId::new(4),
        target_slot: FieldSlot::new(1),
    }));
}

#[test]
fn all_allies_moves_hit_each_live_friendly_slot_except_the_user() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap()
        .target_key = String::from("all-allies");
    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap();

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(1),
                target_slot: FieldSlot::new(1),
            },
        )
        .unwrap();
    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(4),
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
    battle
        .queue_action(
            Side::Right,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(2),
                target_slot: FieldSlot::new(0),
            },
        )
        .unwrap();

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved.events.contains(&BattleTurnEvent::MoveUsed {
        side: Side::Left,
        active_slot: FieldSlot::new(1),
        move_id: MoveId::new(4),
        target_side: Side::Left,
        target_slot: FieldSlot::new(0),
        outcome: MoveOutcome {
            damage: DamageRange { min: 0, max: 0 },
            accuracy: Accuracy::chance(100),
        },
        target_hp_before: 100,
        target_hp_after: 100,
    }));
    assert!(!resolved.events.iter().any(|event| {
        matches!(
            event,
            BattleTurnEvent::MoveUsed {
                side: Side::Left,
                active_slot,
                move_id,
                target_side: Side::Left,
                target_slot,
                ..
            } if *active_slot == FieldSlot::new(1)
                && *move_id == MoveId::new(4)
                && *target_slot == FieldSlot::new(1)
        )
    }));
}

#[test]
fn legal_actions_generate_one_choice_for_users_field_moves() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap()
        .target_key = String::from("users-field");
    let battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap();

    let actions = battle.legal_actions(Side::Left).unwrap();

    assert!(actions.contains(&BattleAction::UseMove {
        active_slot: FieldSlot::new(1),
        move_id: MoveId::new(4),
        target_slot: FieldSlot::new(0),
    }));
    assert!(!actions.contains(&BattleAction::UseMove {
        active_slot: FieldSlot::new(1),
        move_id: MoveId::new(4),
        target_slot: FieldSlot::new(1),
    }));
}

#[test]
fn users_field_moves_emit_field_events_without_damage() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap()
        .target_key = String::from("users-field");
    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap();

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(1),
                target_slot: FieldSlot::new(1),
            },
        )
        .unwrap();
    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(4),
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
    battle
        .queue_action(
            Side::Right,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(2),
                target_slot: FieldSlot::new(0),
            },
        )
        .unwrap();

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved.events.contains(&BattleTurnEvent::FieldMoveUsed {
        side: Side::Left,
        active_slot: FieldSlot::new(1),
        move_id: MoveId::new(4),
        target_side: Side::Left,
        outcome: MoveOutcome {
            damage: DamageRange { min: 0, max: 0 },
            accuracy: Accuracy::chance(100),
        },
    }));
}

#[test]
fn opponents_field_moves_emit_field_events_against_the_opposing_side() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(1))
        .unwrap()
        .target_key = String::from("opponents-field");
    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Singles,
        sample_left_side(),
        sample_right_side(95),
    )
    .unwrap();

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

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved.events.contains(&BattleTurnEvent::FieldMoveUsed {
        side: Side::Left,
        active_slot: FieldSlot::new(0),
        move_id: MoveId::new(1),
        target_side: Side::Right,
        outcome: MoveOutcome {
            damage: DamageRange { min: 0, max: 0 },
            accuracy: Accuracy::chance(100),
        },
    }));
}

#[test]
fn legal_actions_generate_one_choice_for_all_pokemon_moves() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap()
        .target_key = String::from("all-pokemon");
    let battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap();

    let actions = battle.legal_actions(Side::Left).unwrap();

    assert!(actions.contains(&BattleAction::UseMove {
        active_slot: FieldSlot::new(1),
        move_id: MoveId::new(4),
        target_slot: FieldSlot::new(0),
    }));
    assert!(!actions.contains(&BattleAction::UseMove {
        active_slot: FieldSlot::new(1),
        move_id: MoveId::new(4),
        target_slot: FieldSlot::new(1),
    }));
}

#[test]
fn all_other_pokemon_moves_hit_every_live_active_except_the_user() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap()
        .target_key = String::from("all-other-pokemon");
    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap();

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(1),
                target_slot: FieldSlot::new(1),
            },
        )
        .unwrap();
    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(4),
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
    battle
        .queue_action(
            Side::Right,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(2),
                target_slot: FieldSlot::new(0),
            },
        )
        .unwrap();

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved.events.contains(&BattleTurnEvent::MoveUsed {
        side: Side::Left,
        active_slot: FieldSlot::new(1),
        move_id: MoveId::new(4),
        target_side: Side::Left,
        target_slot: FieldSlot::new(0),
        outcome: MoveOutcome {
            damage: DamageRange { min: 0, max: 0 },
            accuracy: Accuracy::chance(100),
        },
        target_hp_before: 100,
        target_hp_after: 100,
    }));
    assert!(resolved.events.contains(&BattleTurnEvent::MoveUsed {
        side: Side::Left,
        active_slot: FieldSlot::new(1),
        move_id: MoveId::new(4),
        target_side: Side::Right,
        target_slot: FieldSlot::new(0),
        outcome: MoveOutcome {
            damage: DamageRange { min: 0, max: 0 },
            accuracy: Accuracy::chance(100),
        },
        target_hp_before: 95,
        target_hp_after: 95,
    }));
    assert!(resolved.events.contains(&BattleTurnEvent::MoveUsed {
        side: Side::Left,
        active_slot: FieldSlot::new(1),
        move_id: MoveId::new(4),
        target_side: Side::Right,
        target_slot: FieldSlot::new(1),
        outcome: MoveOutcome {
            damage: DamageRange { min: 0, max: 0 },
            accuracy: Accuracy::chance(100),
        },
        target_hp_before: 95,
        target_hp_after: 95,
    }));
    assert!(!resolved.events.iter().any(|event| {
        matches!(
            event,
            BattleTurnEvent::MoveUsed {
                side: Side::Left,
                active_slot,
                move_id,
                target_side: Side::Left,
                target_slot,
                ..
            } if *active_slot == FieldSlot::new(1)
                && *move_id == MoveId::new(4)
                && *target_slot == FieldSlot::new(1)
        )
    }));
}

#[test]
fn legal_actions_generate_one_choice_for_entire_field_moves() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap()
        .target_key = String::from("entire-field");
    let battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap();

    let actions = battle.legal_actions(Side::Left).unwrap();

    assert!(actions.contains(&BattleAction::UseMove {
        active_slot: FieldSlot::new(1),
        move_id: MoveId::new(4),
        target_slot: FieldSlot::new(0),
    }));
    assert!(!actions.contains(&BattleAction::UseMove {
        active_slot: FieldSlot::new(1),
        move_id: MoveId::new(4),
        target_slot: FieldSlot::new(1),
    }));
}

#[test]
fn entire_field_moves_emit_entire_field_events_without_damage() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap()
        .target_key = String::from("entire-field");
    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap();

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(1),
                target_slot: FieldSlot::new(1),
            },
        )
        .unwrap();
    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(4),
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
    battle
        .queue_action(
            Side::Right,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(2),
                target_slot: FieldSlot::new(0),
            },
        )
        .unwrap();

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved
        .events
        .contains(&BattleTurnEvent::EntireFieldMoveUsed {
            side: Side::Left,
            active_slot: FieldSlot::new(1),
            move_id: MoveId::new(4),
            outcome: MoveOutcome {
                damage: DamageRange { min: 0, max: 0 },
                accuracy: Accuracy::chance(100),
            },
        }));
}

#[test]
fn terrain_setting_move_updates_battle_terrain_from_short_effect() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    let terrain_move = snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap();
    terrain_move.target_key = String::from("entire-field");
    terrain_move.short_effect = Some(String::from(
        "The terrain becomes Grassy Terrain for 5 turns.",
    ));

    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap();

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(1),
                target_slot: FieldSlot::new(1),
            },
        )
        .unwrap();
    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(4),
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
    battle
        .queue_action(
            Side::Right,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(2),
                target_slot: FieldSlot::new(0),
            },
        )
        .unwrap();

    battle.resolve_turn().unwrap();

    assert_eq!(battle.terrain, Some(Terrain::Grassy { turns_remaining: 5 }));
}

#[test]
fn terrain_setting_move_overwrites_existing_terrain() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    let terrain_move = snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap();
    terrain_move.target_key = String::from("entire-field");
    terrain_move.short_effect = Some(String::from("Summons Psychic Terrain for 5 turns."));

    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap()
    .with_terrain(Terrain::Electric { turns_remaining: 5 });

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(1),
                target_slot: FieldSlot::new(1),
            },
        )
        .unwrap();
    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(4),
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
    battle
        .queue_action(
            Side::Right,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(2),
                target_slot: FieldSlot::new(0),
            },
        )
        .unwrap();

    battle.resolve_turn().unwrap();

    assert_eq!(
        battle.terrain,
        Some(Terrain::Psychic { turns_remaining: 5 })
    );
}

#[test]
fn weather_setting_move_updates_battle_weather_from_short_effect() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    let weather_move = snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap();
    weather_move.target_key = String::from("entire-field");
    weather_move.short_effect = Some(String::from("Summons rain for 5 turns."));

    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap();

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(1),
                target_slot: FieldSlot::new(1),
            },
        )
        .unwrap();
    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(4),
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
    battle
        .queue_action(
            Side::Right,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(2),
                target_slot: FieldSlot::new(0),
            },
        )
        .unwrap();

    battle.resolve_turn().unwrap();

    assert_eq!(battle.weather, Some(Weather::Rain { turns_remaining: 5 }));
}

#[test]
fn weather_setting_move_overwrites_existing_weather() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    let weather_move = snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap();
    weather_move.target_key = String::from("entire-field");
    weather_move.short_effect = Some(String::from(
        "The weather becomes harsh sunlight for 5 turns.",
    ));

    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap()
    .with_weather(Weather::Sandstorm { turns_remaining: 5 });

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(1),
                target_slot: FieldSlot::new(1),
            },
        )
        .unwrap();
    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(4),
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
    battle
        .queue_action(
            Side::Right,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(2),
                target_slot: FieldSlot::new(0),
            },
        )
        .unwrap();

    battle.resolve_turn().unwrap();

    assert_eq!(
        battle.weather,
        Some(Weather::HarshSunlight { turns_remaining: 5 })
    );
}

#[test]
fn user_recovery_moves_restore_half_max_hp() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    let recovery_move = snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap();
    recovery_move.name = String::from("Recover");
    recovery_move.target_key = String::from("user");
    recovery_move.short_effect = Some(String::from("Heals the user by 50% of its max HP."));

    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(3), 100)
                .with_current_hp(40)
                .with_moves([MoveId::new(4)])]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)])
            ]),
            TeamSlot::new(0),
        ),
    )
    .unwrap();

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(4),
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

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved.events.contains(&BattleTurnEvent::PokemonHealed {
        side: Side::Left,
        active_slot: FieldSlot::new(0),
        move_id: MoveId::new(4),
        target_side: Side::Left,
        target_slot: FieldSlot::new(0),
        hp_before: 40,
        hp_after: 90,
    }));
    assert_eq!(battle.on_field(Side::Left).unwrap()[0].current_hp, 90);
}

#[test]
fn harsh_sunlight_boosts_morning_sun_style_recovery() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    let recovery_move = snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap();
    recovery_move.name = String::from("Morning Sun");
    recovery_move.target_key = String::from("user");
    recovery_move.short_effect = Some(String::from("Heals the user."));

    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(3), 99)
                .with_current_hp(1)
                .with_moves([MoveId::new(4)])]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)])
            ]),
            TeamSlot::new(0),
        ),
    )
    .unwrap()
    .with_weather(Weather::HarshSunlight { turns_remaining: 5 });

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(4),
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

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved.events.contains(&BattleTurnEvent::PokemonHealed {
        side: Side::Left,
        active_slot: FieldSlot::new(0),
        move_id: MoveId::new(4),
        target_side: Side::Left,
        target_slot: FieldSlot::new(0),
        hp_before: 1,
        hp_after: 67,
    }));
    assert_eq!(battle.on_field(Side::Left).unwrap()[0].current_hp, 67);
}

#[test]
fn adverse_weather_reduces_moonlight_style_recovery() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    let recovery_move = snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap();
    recovery_move.name = String::from("Moonlight");
    recovery_move.target_key = String::from("user");
    recovery_move.short_effect = Some(String::from("Heals the user."));

    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(3), 100)
                .with_current_hp(20)
                .with_moves([MoveId::new(4)])]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)])
            ]),
            TeamSlot::new(0),
        ),
    )
    .unwrap()
    .with_weather(Weather::Rain { turns_remaining: 5 });

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(4),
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

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved.events.contains(&BattleTurnEvent::PokemonHealed {
        side: Side::Left,
        active_slot: FieldSlot::new(0),
        move_id: MoveId::new(4),
        target_side: Side::Left,
        target_slot: FieldSlot::new(0),
        hp_before: 20,
        hp_after: 45,
    }));
    assert_eq!(battle.on_field(Side::Left).unwrap()[0].current_hp, 45);
}

#[test]
fn protect_blocks_incoming_moves_for_the_rest_of_the_turn() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 10, max: 10 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    let protect_move = snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap();
    protect_move.name = String::from("Protect");
    protect_move.target_key = String::from("user");
    protect_move.priority = 4;
    protect_move.short_effect = Some(String::from(
        "Enables the user to evade all attacks this turn.",
    ));

    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(3), 100)
                .with_moves([MoveId::new(4), MoveId::new(3)])]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)])
            ]),
            TeamSlot::new(0),
        ),
    )
    .unwrap();

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(4),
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

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved.events.contains(&BattleTurnEvent::ProtectStarted {
        side: Side::Left,
        active_slot: FieldSlot::new(0),
        move_id: MoveId::new(4),
    }));
    assert!(resolved
        .events
        .contains(&BattleTurnEvent::MoveBlockedByProtect {
            side: Side::Right,
            active_slot: FieldSlot::new(0),
            move_id: MoveId::new(2),
            target_side: Side::Left,
            target_slot: FieldSlot::new(0),
        }));
    assert_eq!(battle.on_field(Side::Left).unwrap()[0].current_hp, 100);
    assert!(!battle.on_field(Side::Left).unwrap()[0]
        .volatile_conditions
        .contains(&VolatileCondition::Protect));
}

#[test]
fn protect_expires_at_end_of_turn() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 10, max: 10 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    let protect_move = snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap();
    protect_move.name = String::from("Protect");
    protect_move.target_key = String::from("user");
    protect_move.priority = 4;
    protect_move.short_effect = Some(String::from(
        "Enables the user to evade all attacks this turn.",
    ));

    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(3), 100)
                .with_moves([MoveId::new(4), MoveId::new(3)])]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)])
            ]),
            TeamSlot::new(0),
        ),
    )
    .unwrap();

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(4),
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
    battle.resolve_turn().unwrap();

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(3),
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

    let resolved = battle.resolve_turn().unwrap();

    assert!(!resolved
        .events
        .iter()
        .any(|event| { matches!(event, BattleTurnEvent::MoveBlockedByProtect { .. }) }));
    assert_eq!(battle.on_field(Side::Left).unwrap()[0].current_hp, 90);
}

#[test]
fn user_stat_boost_moves_apply_their_stage_change() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    let boost_move = snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap();
    boost_move.name = String::from("Swords Dance");
    boost_move.target_key = String::from("user");
    boost_move.power = Some(0);
    boost_move.short_effect = Some(String::from("Raises the user's Attack by 2 stages."));

    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(3), 100).with_moves([MoveId::new(4)])
            ]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)])
            ]),
            TeamSlot::new(0),
        ),
    )
    .unwrap();

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(4),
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

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved
        .events
        .contains(&BattleTurnEvent::StatStagesChanged {
            side: Side::Left,
            active_slot: FieldSlot::new(0),
            move_id: MoveId::new(4),
            target_side: Side::Left,
            target_slot: FieldSlot::new(0),
            before: StatStages::default(),
            after: StatStages {
                attack: 2,
                ..StatStages::default()
            },
        }));
    assert_eq!(
        battle.on_field(Side::Left).unwrap()[0].stat_stages.attack,
        2
    );
}

#[test]
fn user_stat_boost_moves_clamp_at_plus_six() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    let boost_move = snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap();
    boost_move.name = String::from("Swords Dance");
    boost_move.target_key = String::from("user");
    boost_move.power = Some(0);
    boost_move.short_effect = Some(String::from("Raises the user's Attack by 2 stages."));

    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(3), 100)
                .with_moves([MoveId::new(4)])
                .with_stat_stages(StatStages {
                    attack: 5,
                    ..StatStages::default()
                })]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)])
            ]),
            TeamSlot::new(0),
        ),
    )
    .unwrap();

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(4),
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

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved
        .events
        .contains(&BattleTurnEvent::StatStagesChanged {
            side: Side::Left,
            active_slot: FieldSlot::new(0),
            move_id: MoveId::new(4),
            target_side: Side::Left,
            target_slot: FieldSlot::new(0),
            before: StatStages {
                attack: 5,
                ..StatStages::default()
            },
            after: StatStages {
                attack: 6,
                ..StatStages::default()
            },
        }));
    assert_eq!(
        battle.on_field(Side::Left).unwrap()[0].stat_stages.attack,
        6
    );
}

#[test]
fn target_stat_drop_moves_apply_their_stage_change() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    let drop_move = snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap();
    drop_move.name = String::from("Tail Whip");
    drop_move.target_key = String::from("selected-pokemon");
    drop_move.power = Some(0);
    drop_move.short_effect = Some(String::from("Lowers the target's Defense by 1 stage."));

    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(3), 100).with_moves([MoveId::new(4)])
            ]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)])
            ]),
            TeamSlot::new(0),
        ),
    )
    .unwrap();

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(4),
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

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved
        .events
        .contains(&BattleTurnEvent::StatStagesChanged {
            side: Side::Left,
            active_slot: FieldSlot::new(0),
            move_id: MoveId::new(4),
            target_side: Side::Right,
            target_slot: FieldSlot::new(0),
            before: StatStages::default(),
            after: StatStages {
                defense: -1,
                ..StatStages::default()
            },
        }));
    assert_eq!(
        battle.on_field(Side::Right).unwrap()[0].stat_stages.defense,
        -1
    );
}

#[test]
fn target_stat_drop_moves_clamp_at_minus_six() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    let drop_move = snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap();
    drop_move.name = String::from("Tail Whip");
    drop_move.target_key = String::from("selected-pokemon");
    drop_move.power = Some(0);
    drop_move.short_effect = Some(String::from("Lowers the target's Defense by 1 stage."));

    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(3), 100).with_moves([MoveId::new(4)])
            ]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(2), 95)
                .with_moves([MoveId::new(2)])
                .with_stat_stages(StatStages {
                    defense: -6,
                    ..StatStages::default()
                })]),
            TeamSlot::new(0),
        ),
    )
    .unwrap();

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(4),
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

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved
        .events
        .contains(&BattleTurnEvent::StatStagesChanged {
            side: Side::Left,
            active_slot: FieldSlot::new(0),
            move_id: MoveId::new(4),
            target_side: Side::Right,
            target_slot: FieldSlot::new(0),
            before: StatStages {
                defense: -6,
                ..StatStages::default()
            },
            after: StatStages {
                defense: -6,
                ..StatStages::default()
            },
        }));
    assert_eq!(
        battle.on_field(Side::Right).unwrap()[0].stat_stages.defense,
        -6
    );
}

#[test]
fn target_status_moves_apply_burn() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    let status_move = snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap();
    status_move.name = String::from("Will-O-Wisp");
    status_move.target_key = String::from("selected-pokemon");
    status_move.power = Some(0);
    status_move.short_effect = Some(String::from("Burns the target."));

    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(3), 100).with_moves([MoveId::new(4)])
            ]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)])
            ]),
            TeamSlot::new(0),
        ),
    )
    .unwrap();

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(4),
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

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved
        .events
        .contains(&BattleTurnEvent::StatusConditionApplied {
            side: Side::Left,
            active_slot: FieldSlot::new(0),
            move_id: MoveId::new(4),
            target_side: Side::Right,
            target_slot: FieldSlot::new(0),
            status_condition: StatusCondition::Burn,
        }));
    assert_eq!(
        battle.on_field(Side::Right).unwrap()[0].status_condition,
        Some(StatusCondition::Burn)
    );
}

#[test]
fn target_status_moves_apply_toxic_with_initial_counter() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    let status_move = snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap();
    status_move.name = String::from("Toxic");
    status_move.target_key = String::from("selected-pokemon");
    status_move.power = Some(0);
    status_move.short_effect = Some(String::from("Badly poisons the target."));

    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(3), 100).with_moves([MoveId::new(4)])
            ]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)])
            ]),
            TeamSlot::new(0),
        ),
    )
    .unwrap();

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(4),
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

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved
        .events
        .contains(&BattleTurnEvent::StatusConditionApplied {
            side: Side::Left,
            active_slot: FieldSlot::new(0),
            move_id: MoveId::new(4),
            target_side: Side::Right,
            target_slot: FieldSlot::new(0),
            status_condition: StatusCondition::Toxic { counter: 1 },
        }));
    assert_eq!(
        battle.on_field(Side::Right).unwrap()[0].status_condition,
        Some(StatusCondition::Toxic { counter: 2 })
    );
}

#[test]
fn rest_like_moves_heal_to_full_and_apply_sleep() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    let rest_move = snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap();
    rest_move.name = String::from("Rest");
    rest_move.target_key = String::from("user");
    rest_move.power = Some(0);
    rest_move.short_effect = Some(String::from(
        "The user sleeps for 2 turns, but user is fully healed.",
    ));

    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(3), 100)
                .with_current_hp(25)
                .with_moves([MoveId::new(4)])]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)])
            ]),
            TeamSlot::new(0),
        ),
    )
    .unwrap();

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(4),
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

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved.events.contains(&BattleTurnEvent::PokemonHealed {
        side: Side::Left,
        active_slot: FieldSlot::new(0),
        move_id: MoveId::new(4),
        target_side: Side::Left,
        target_slot: FieldSlot::new(0),
        hp_before: 25,
        hp_after: 100,
    }));
    assert!(resolved
        .events
        .contains(&BattleTurnEvent::StatusConditionApplied {
            side: Side::Left,
            active_slot: FieldSlot::new(0),
            move_id: MoveId::new(4),
            target_side: Side::Left,
            target_slot: FieldSlot::new(0),
            status_condition: StatusCondition::Sleep { turns_remaining: 2 },
        }));
    assert_eq!(battle.on_field(Side::Left).unwrap()[0].current_hp, 100);
    assert_eq!(
        battle.on_field(Side::Left).unwrap()[0].status_condition,
        Some(StatusCondition::Sleep { turns_remaining: 2 })
    );
}

#[test]
fn rest_like_moves_replace_existing_status_with_sleep() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    let rest_move = snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(4))
        .unwrap();
    rest_move.name = String::from("Rest");
    rest_move.target_key = String::from("user");
    rest_move.power = Some(0);
    rest_move.short_effect = Some(String::from(
        "The user sleeps for 2 turns, but user is fully healed.",
    ));

    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(3), 100)
                .with_current_hp(100)
                .with_status_condition(StatusCondition::Burn)
                .with_moves([MoveId::new(4)])]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)])
            ]),
            TeamSlot::new(0),
        ),
    )
    .unwrap();

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(4),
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

    let resolved = battle.resolve_turn().unwrap();

    assert!(!resolved
        .events
        .iter()
        .any(|event| { matches!(event, BattleTurnEvent::PokemonHealed { .. }) }));
    assert!(resolved
        .events
        .contains(&BattleTurnEvent::StatusConditionApplied {
            side: Side::Left,
            active_slot: FieldSlot::new(0),
            move_id: MoveId::new(4),
            target_side: Side::Left,
            target_slot: FieldSlot::new(0),
            status_condition: StatusCondition::Sleep { turns_remaining: 2 },
        }));
    assert_eq!(
        battle.on_field(Side::Left).unwrap()[0].status_condition,
        Some(StatusCondition::Sleep { turns_remaining: 2 })
    );
}

#[test]
fn existing_terrain_and_weather_decrement_at_end_of_turn() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        sample_left_side(),
        sample_right_side(95),
    )
    .unwrap()
    .with_terrain(Terrain::Grassy { turns_remaining: 5 })
    .with_weather(Weather::Rain { turns_remaining: 5 });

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

    battle.resolve_turn().unwrap();

    assert_eq!(battle.terrain, Some(Terrain::Grassy { turns_remaining: 4 }));
    assert_eq!(battle.weather, Some(Weather::Rain { turns_remaining: 4 }));
}

#[test]
fn sleeping_pokemon_cannot_act_during_turn_resolution() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 10, max: 10 },
        Accuracy::chance(100),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(1), 100)
                .with_moves([MoveId::new(1)])
                .with_status_condition(StatusCondition::Sleep { turns_remaining: 2 })]),
            TeamSlot::new(0),
        ),
        sample_right_side(95),
    )
    .unwrap();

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

    let resolved = battle.resolve_turn().unwrap();

    assert!(
        resolved.events.iter().all(|event| !matches!(
            event,
            BattleTurnEvent::MoveUsed {
                side: Side::Left,
                ..
            }
        )),
        "sleeping attacker should not produce a move-used event"
    );
    assert_eq!(battle.on_field(Side::Right).unwrap()[0].current_hp, 95);
    assert_eq!(battle.on_field(Side::Left).unwrap()[0].current_hp, 90);
}

#[test]
fn sleeping_pokemon_decrements_sleep_counter_while_still_asleep() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 10, max: 10 },
        Accuracy::chance(100),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(1), 100)
                .with_moves([MoveId::new(1)])
                .with_status_condition(StatusCondition::Sleep { turns_remaining: 2 })]),
            TeamSlot::new(0),
        ),
        sample_right_side(95),
    )
    .unwrap();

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

    let resolved = battle
        .resolve_turn_with_status_rolls_per_slot([[100, 100], [100, 100]])
        .unwrap();

    assert!(
        resolved.events.iter().all(|event| !matches!(
            event,
            BattleTurnEvent::MoveUsed {
                side: Side::Left,
                ..
            }
        ))
    );
    assert_eq!(
        battle.on_field(Side::Left).unwrap()[0].status_condition,
        Some(StatusCondition::Sleep { turns_remaining: 1 })
    );
}

#[test]
fn sleeping_pokemon_wakes_when_sleep_counter_expires_and_can_act() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 10, max: 10 },
        Accuracy::chance(100),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(1), 100)
                .with_moves([MoveId::new(1)])
                .with_status_condition(StatusCondition::Sleep { turns_remaining: 1 })]),
            TeamSlot::new(0),
        ),
        sample_right_side(95),
    )
    .unwrap();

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

    let resolved = battle
        .resolve_turn_with_status_rolls_per_slot([[100, 100], [100, 100]])
        .unwrap();

    assert!(resolved.events.iter().any(|event| matches!(
        event,
        BattleTurnEvent::MoveUsed {
            side: Side::Left,
            ..
        }
    )));
    assert_eq!(battle.on_field(Side::Right).unwrap()[0].current_hp, 85);
    assert_eq!(battle.on_field(Side::Left).unwrap()[0].status_condition, None);
}

#[test]
fn frozen_pokemon_cannot_act_during_turn_resolution() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 10, max: 10 },
        Accuracy::chance(100),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(1), 100)
                .with_moves([MoveId::new(1)])
                .with_status_condition(StatusCondition::Freeze)]),
            TeamSlot::new(0),
        ),
        sample_right_side(95),
    )
    .unwrap();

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

    let resolved = battle.resolve_turn().unwrap();

    assert!(
        resolved.events.iter().all(|event| !matches!(
            event,
            BattleTurnEvent::MoveUsed {
                side: Side::Left,
                ..
            }
        )),
        "frozen attacker should not produce a move-used event"
    );
    assert_eq!(battle.on_field(Side::Right).unwrap()[0].current_hp, 95);
    assert_eq!(battle.on_field(Side::Left).unwrap()[0].current_hp, 90);
}

#[test]
fn frozen_pokemon_can_thaw_and_act_on_a_successful_status_roll() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 10, max: 10 },
        Accuracy::chance(100),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(1), 100)
                .with_moves([MoveId::new(1)])
                .with_status_condition(StatusCondition::Freeze)]),
            TeamSlot::new(0),
        ),
        sample_right_side(95),
    )
    .unwrap();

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

    let resolved = battle
        .resolve_turn_with_status_rolls_per_slot([[20, 100], [100, 100]])
        .unwrap();

    assert!(resolved.events.iter().any(|event| matches!(
        event,
        BattleTurnEvent::MoveUsed {
            side: Side::Left,
            ..
        }
    )));
    assert_eq!(battle.on_field(Side::Right).unwrap()[0].current_hp, 85);
    assert_eq!(battle.on_field(Side::Left).unwrap()[0].status_condition, None);
}

#[test]
fn terrain_and_weather_expire_when_their_last_turn_ends() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        sample_left_side(),
        sample_right_side(95),
    )
    .unwrap()
    .with_terrain(Terrain::Electric { turns_remaining: 1 })
    .with_weather(Weather::Sandstorm { turns_remaining: 1 });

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

    battle.resolve_turn().unwrap();

    assert_eq!(battle.terrain, None);
    assert_eq!(battle.weather, None);
}

#[test]
fn sandstorm_damages_non_resistant_active_pokemon_at_end_of_turn() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        sample_left_side(),
        sample_right_side(95),
    )
    .unwrap()
    .with_weather(Weather::Sandstorm { turns_remaining: 5 });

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

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved.events.contains(&BattleTurnEvent::WeatherDamage {
        side: Side::Left,
        active_slot: FieldSlot::new(0),
        team_slot: TeamSlot::new(0),
        weather: Weather::Sandstorm { turns_remaining: 5 },
        hp_before: 100,
        hp_after: 94,
    }));
    assert!(resolved.events.contains(&BattleTurnEvent::WeatherDamage {
        side: Side::Right,
        active_slot: FieldSlot::new(0),
        team_slot: TeamSlot::new(0),
        weather: Weather::Sandstorm { turns_remaining: 5 },
        hp_before: 95,
        hp_after: 90,
    }));
}

#[test]
fn burn_damages_active_pokemon_at_end_of_turn() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(1), 100)
                .with_status_condition(StatusCondition::Burn)
                .with_moves([MoveId::new(1)])]),
            TeamSlot::new(0),
        ),
        sample_right_side(95),
    )
    .unwrap();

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

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved
        .events
        .contains(&BattleTurnEvent::StatusConditionDamage {
            side: Side::Left,
            active_slot: FieldSlot::new(0),
            team_slot: TeamSlot::new(0),
            status_condition: StatusCondition::Burn,
            hp_before: 100,
            hp_after: 94,
        }));
    assert_eq!(
        battle.on_field(Side::Left).unwrap()[0].status_condition,
        Some(StatusCondition::Burn)
    );
    assert_eq!(battle.on_field(Side::Left).unwrap()[0].current_hp, 94);
}

#[test]
fn toxic_damage_scales_and_advances_counter_at_end_of_turn() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(1), 100)
                .with_status_condition(StatusCondition::Toxic { counter: 2 })
                .with_moves([MoveId::new(1)])]),
            TeamSlot::new(0),
        ),
        sample_right_side(95),
    )
    .unwrap();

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

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved
        .events
        .contains(&BattleTurnEvent::StatusConditionDamage {
            side: Side::Left,
            active_slot: FieldSlot::new(0),
            team_slot: TeamSlot::new(0),
            status_condition: StatusCondition::Toxic { counter: 2 },
            hp_before: 100,
            hp_after: 88,
        }));
    assert_eq!(
        battle.on_field(Side::Left).unwrap()[0].status_condition,
        Some(StatusCondition::Toxic { counter: 3 })
    );
    assert_eq!(battle.on_field(Side::Left).unwrap()[0].current_hp, 88);
}

#[test]
fn hail_does_not_damage_ice_type_pokemon() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    snapshot
        .pokemon
        .iter_mut()
        .find(|pokemon| pokemon.id == PokemonId::new(1))
        .unwrap()
        .primary_type = rp_pokemon::Type::Ice;

    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Singles,
        sample_left_side(),
        sample_right_side(95),
    )
    .unwrap()
    .with_weather(Weather::Hail { turns_remaining: 5 });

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

    let resolved = battle.resolve_turn().unwrap();

    assert!(!resolved.events.iter().any(|event| {
        matches!(
            event,
            BattleTurnEvent::WeatherDamage {
                side: Side::Left,
                active_slot,
                ..
            } if *active_slot == FieldSlot::new(0)
        )
    }));
    assert!(resolved.events.contains(&BattleTurnEvent::WeatherDamage {
        side: Side::Right,
        active_slot: FieldSlot::new(0),
        team_slot: TeamSlot::new(0),
        weather: Weather::Hail { turns_remaining: 5 },
        hp_before: 95,
        hp_after: 90,
    }));
}

#[test]
fn legal_action_sets_filter_conflicting_doubles_switches() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 10, max: 10 },
        Accuracy::chance(100),
    );
    let battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap();

    let action_sets = battle.legal_action_sets(Side::Left).unwrap();

    assert_eq!(action_sets.len(), 14);
    assert!(!action_sets.iter().any(|actions| {
        actions
            == &vec![
                BattleAction::Switch {
                    active_slot: FieldSlot::new(0),
                    target: BroughtSlot::new(2),
                },
                BattleAction::Switch {
                    active_slot: FieldSlot::new(1),
                    target: BroughtSlot::new(2),
                },
            ]
    }));
    assert!(action_sets.contains(&vec![
        BattleAction::UseMove {
            active_slot: FieldSlot::new(0),
            move_id: MoveId::new(1),
            target_slot: FieldSlot::new(0),
        },
        BattleAction::UseMove {
            active_slot: FieldSlot::new(1),
            move_id: MoveId::new(4),
            target_slot: FieldSlot::new(0),
        },
    ]));
    assert!(action_sets.contains(&vec![
        BattleAction::UseMove {
            active_slot: FieldSlot::new(0),
            move_id: MoveId::new(1),
            target_slot: FieldSlot::new(1),
        },
        BattleAction::UseMove {
            active_slot: FieldSlot::new(1),
            move_id: MoveId::new(4),
            target_slot: FieldSlot::new(0),
        },
    ]));
    assert!(action_sets.contains(&vec![
        BattleAction::Switch {
            active_slot: FieldSlot::new(0),
            target: BroughtSlot::new(2),
        },
        BattleAction::Switch {
            active_slot: FieldSlot::new(1),
            target: BroughtSlot::new(3),
        },
    ]));
}

#[test]
fn rejects_two_doubles_switches_into_same_target() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 10, max: 10 },
        Accuracy::chance(100),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap();

    battle
        .queue_action(
            Side::Left,
            BattleAction::Switch {
                active_slot: FieldSlot::new(0),
                target: BroughtSlot::new(2),
            },
        )
        .unwrap();

    let error = battle
        .queue_action(
            Side::Left,
            BattleAction::Switch {
                active_slot: FieldSlot::new(1),
                target: BroughtSlot::new(2),
            },
        )
        .unwrap_err();

    assert_eq!(
        error,
        BattleStateError::SwitchTargetAlreadyQueued {
            side: Side::Left,
            target: BroughtSlot::new(2),
        }
    );
}

#[test]
fn doubles_resolution_respects_target_slots() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 10, max: 10 },
        Accuracy::chance(100),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap();

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(1),
                target_slot: FieldSlot::new(1),
            },
        )
        .unwrap();
    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(4),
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
    battle
        .queue_action(
            Side::Right,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(2),
                target_slot: FieldSlot::new(0),
            },
        )
        .unwrap();

    let resolved = battle.resolve_turn().unwrap();

    assert_eq!(
        resolved.events,
        vec![
            BattleTurnEvent::MoveUsed {
                side: Side::Left,
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(1),
                target_side: Side::Right,
                target_slot: FieldSlot::new(1),
                outcome: MoveOutcome {
                    damage: DamageRange { min: 10, max: 10 },
                    accuracy: Accuracy::chance(100),
                },
                target_hp_before: 95,
                target_hp_after: 85,
            },
            BattleTurnEvent::MoveUsed {
                side: Side::Left,
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(4),
                target_side: Side::Right,
                target_slot: FieldSlot::new(0),
                outcome: MoveOutcome {
                    damage: DamageRange { min: 10, max: 10 },
                    accuracy: Accuracy::chance(100),
                },
                target_hp_before: 95,
                target_hp_after: 85,
            },
            BattleTurnEvent::MoveUsed {
                side: Side::Right,
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(2),
                target_side: Side::Left,
                target_slot: FieldSlot::new(0),
                outcome: MoveOutcome {
                    damage: DamageRange { min: 10, max: 10 },
                    accuracy: Accuracy::chance(100),
                },
                target_hp_before: 100,
                target_hp_after: 90,
            },
            BattleTurnEvent::MoveUsed {
                side: Side::Right,
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(2),
                target_side: Side::Left,
                target_slot: FieldSlot::new(0),
                outcome: MoveOutcome {
                    damage: DamageRange { min: 10, max: 10 },
                    accuracy: Accuracy::chance(100),
                },
                target_hp_before: 90,
                target_hp_after: 80,
            },
        ]
    );
}

#[test]
fn doubles_single_target_moves_retarget_to_remaining_opponent_when_original_target_faints() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 100, max: 100 },
        Accuracy::chance(100),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100)
                    .with_level(50)
                    .with_moves([MoveId::new(1)])
                    .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                    .with_evs(StatLine::new(0, 0, 0, 0, 0, 252))
                    .with_base_stats(StatLine::new(45, 49, 49, 65, 65, 90)),
                BattlePokemon::new(PokemonId::new(3), 200)
                    .with_level(50)
                    .with_moves([MoveId::new(4)])
                    .with_current_hp(200)
                    .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                    .with_evs(StatLine::new(0, 0, 0, 0, 0, 0))
                    .with_base_stats(StatLine::new(79, 83, 100, 85, 105, 60)),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95)
                    .with_level(50)
                    .with_moves([MoveId::new(2)])
                    .with_current_hp(95)
                    .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                    .with_evs(StatLine::new(0, 0, 0, 0, 0, 0))
                    .with_base_stats(StatLine::new(39, 52, 43, 60, 50, 30)),
                BattlePokemon::new(PokemonId::new(2), 95)
                    .with_level(50)
                    .with_moves([MoveId::new(2)])
                    .with_current_hp(95)
                    .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                    .with_evs(StatLine::new(0, 0, 0, 0, 0, 0))
                    .with_base_stats(StatLine::new(39, 52, 43, 60, 50, 30)),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap();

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
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(4),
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
    battle
        .queue_action(
            Side::Right,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(2),
                target_slot: FieldSlot::new(1),
            },
        )
        .unwrap();

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved.events.contains(&BattleTurnEvent::Fainted {
        side: Side::Right,
        team_slot: TeamSlot::new(0),
    }));
    assert!(resolved.events.contains(&BattleTurnEvent::MoveUsed {
        side: Side::Left,
        active_slot: FieldSlot::new(1),
        move_id: MoveId::new(4),
        target_side: Side::Right,
        target_slot: FieldSlot::new(1),
        outcome: MoveOutcome {
            damage: DamageRange { min: 100, max: 100 },
            accuracy: Accuracy::chance(100),
        },
        target_hp_before: 95,
        target_hp_after: 0,
    }));
}

#[test]
fn forced_switch_after_ko_only_offers_replacement_actions_to_fainted_side() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 100, max: 100 },
        Accuracy::chance(100),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            TeamSlot::new(0),
        ),
    )
    .unwrap();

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

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved.events.contains(&BattleTurnEvent::Fainted {
        side: Side::Right,
        team_slot: TeamSlot::new(0),
    }));
    assert_eq!(
        battle.legal_actions(Side::Right).unwrap(),
        vec![BattleAction::Switch {
            active_slot: FieldSlot::new(0),
            target: BroughtSlot::new(1),
        }]
    );
    assert!(battle.legal_actions(Side::Left).unwrap().is_empty());
}

#[test]
fn resolve_turn_allows_replacement_only_phase_after_ko_without_advancing_turn() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 100, max: 100 },
        Accuracy::chance(100),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            TeamSlot::new(0),
        ),
    )
    .unwrap();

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

    let first_turn = battle.resolve_turn().unwrap();
    assert_eq!(first_turn.turn, 1);

    battle
        .queue_action(
            Side::Right,
            BattleAction::Switch {
                active_slot: FieldSlot::new(0),
                target: BroughtSlot::new(1),
            },
        )
        .unwrap();

    let replacement = battle.resolve_turn().unwrap();

    assert_eq!(
        replacement.events,
        vec![BattleTurnEvent::Switched {
            side: Side::Right,
            active_slot: FieldSlot::new(0),
            from_brought_slot: BroughtSlot::new(0),
            to_brought_slot: BroughtSlot::new(1),
            from_team_slot: TeamSlot::new(0),
            to_team_slot: TeamSlot::new(1),
        }]
    );
    assert_eq!(replacement.turn, 1);
    assert_eq!(battle.turn, 1);
    assert_eq!(
        battle.active_brought_slots(Side::Right).unwrap(),
        [BroughtSlot::new(1)]
    );
}

#[test]
fn doubles_forced_switch_after_ko_only_offers_replacement_actions_for_fainted_slot() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 100, max: 100 },
        Accuracy::chance(100),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100)
                    .with_level(50)
                    .with_moves([MoveId::new(1)])
                    .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                    .with_evs(StatLine::new(0, 0, 0, 0, 0, 252))
                    .with_base_stats(StatLine::new(45, 49, 49, 65, 65, 90)),
                BattlePokemon::new(PokemonId::new(3), 200)
                    .with_level(50)
                    .with_moves([MoveId::new(4)])
                    .with_current_hp(200)
                    .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                    .with_evs(StatLine::new(0, 0, 0, 0, 0, 0))
                    .with_base_stats(StatLine::new(79, 83, 100, 85, 105, 60)),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95)
                    .with_level(50)
                    .with_moves([MoveId::new(2)])
                    .with_current_hp(95)
                    .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                    .with_evs(StatLine::new(0, 0, 0, 0, 0, 0))
                    .with_base_stats(StatLine::new(39, 52, 43, 60, 50, 30)),
                BattlePokemon::new(PokemonId::new(2), 200)
                    .with_level(50)
                    .with_moves([MoveId::new(2)])
                    .with_current_hp(200)
                    .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                    .with_evs(StatLine::new(0, 0, 0, 0, 0, 0))
                    .with_base_stats(StatLine::new(39, 52, 43, 60, 50, 30)),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap();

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
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(4),
                target_slot: FieldSlot::new(1),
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
    battle
        .queue_action(
            Side::Right,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(2),
                target_slot: FieldSlot::new(1),
            },
        )
        .unwrap();

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved.events.contains(&BattleTurnEvent::Fainted {
        side: Side::Right,
        team_slot: TeamSlot::new(0),
    }));
    assert_eq!(
        battle.legal_actions(Side::Right).unwrap(),
        vec![
            BattleAction::Switch {
                active_slot: FieldSlot::new(0),
                target: BroughtSlot::new(2),
            },
            BattleAction::Switch {
                active_slot: FieldSlot::new(0),
                target: BroughtSlot::new(3),
            },
        ]
    );
    assert!(battle.legal_actions(Side::Left).unwrap().is_empty());
}

#[test]
fn doubles_replacement_phase_after_ko_does_not_advance_turn() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 100, max: 100 },
        Accuracy::chance(100),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100)
                    .with_level(50)
                    .with_moves([MoveId::new(1)])
                    .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                    .with_evs(StatLine::new(0, 0, 0, 0, 0, 252))
                    .with_base_stats(StatLine::new(45, 49, 49, 65, 65, 90)),
                BattlePokemon::new(PokemonId::new(3), 200)
                    .with_level(50)
                    .with_moves([MoveId::new(4)])
                    .with_current_hp(200)
                    .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                    .with_evs(StatLine::new(0, 0, 0, 0, 0, 0))
                    .with_base_stats(StatLine::new(79, 83, 100, 85, 105, 60)),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95)
                    .with_level(50)
                    .with_moves([MoveId::new(2)])
                    .with_current_hp(95)
                    .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                    .with_evs(StatLine::new(0, 0, 0, 0, 0, 0))
                    .with_base_stats(StatLine::new(39, 52, 43, 60, 50, 30)),
                BattlePokemon::new(PokemonId::new(2), 200)
                    .with_level(50)
                    .with_moves([MoveId::new(2)])
                    .with_current_hp(200)
                    .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                    .with_evs(StatLine::new(0, 0, 0, 0, 0, 0))
                    .with_base_stats(StatLine::new(39, 52, 43, 60, 50, 30)),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap();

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
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(4),
                target_slot: FieldSlot::new(1),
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
    battle
        .queue_action(
            Side::Right,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(2),
                target_slot: FieldSlot::new(1),
            },
        )
        .unwrap();

    let first_turn = battle.resolve_turn().unwrap();
    assert_eq!(first_turn.turn, 1);

    battle
        .queue_action(
            Side::Right,
            BattleAction::Switch {
                active_slot: FieldSlot::new(0),
                target: BroughtSlot::new(2),
            },
        )
        .unwrap();

    let replacement = battle.resolve_turn().unwrap();

    assert_eq!(
        replacement.events,
        vec![BattleTurnEvent::Switched {
            side: Side::Right,
            active_slot: FieldSlot::new(0),
            from_brought_slot: BroughtSlot::new(0),
            to_brought_slot: BroughtSlot::new(2),
            from_team_slot: TeamSlot::new(0),
            to_team_slot: TeamSlot::new(2),
        }]
    );
    assert_eq!(replacement.turn, 1);
    assert_eq!(battle.turn, 1);
    assert_eq!(
        battle.active_brought_slots(Side::Right).unwrap(),
        [BroughtSlot::new(2), BroughtSlot::new(1)]
    );
}

#[test]
fn doubles_double_ko_only_offers_non_conflicting_replacement_sets() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 100, max: 100 },
        Accuracy::chance(100),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100)
                    .with_level(50)
                    .with_moves([MoveId::new(1)])
                    .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                    .with_evs(StatLine::new(0, 0, 0, 0, 0, 252))
                    .with_base_stats(StatLine::new(45, 49, 49, 65, 65, 90)),
                BattlePokemon::new(PokemonId::new(3), 200)
                    .with_level(50)
                    .with_moves([MoveId::new(4)])
                    .with_current_hp(200)
                    .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                    .with_evs(StatLine::new(0, 0, 0, 0, 0, 0))
                    .with_base_stats(StatLine::new(79, 83, 100, 85, 105, 60)),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95)
                    .with_level(50)
                    .with_moves([MoveId::new(2)])
                    .with_current_hp(95)
                    .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                    .with_evs(StatLine::new(0, 0, 0, 0, 0, 0))
                    .with_base_stats(StatLine::new(39, 52, 43, 60, 50, 30)),
                BattlePokemon::new(PokemonId::new(2), 95)
                    .with_level(50)
                    .with_moves([MoveId::new(2)])
                    .with_current_hp(95)
                    .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                    .with_evs(StatLine::new(0, 0, 0, 0, 0, 0))
                    .with_base_stats(StatLine::new(39, 52, 43, 60, 50, 30)),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap();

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
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(4),
                target_slot: FieldSlot::new(1),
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
    battle
        .queue_action(
            Side::Right,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(2),
                target_slot: FieldSlot::new(1),
            },
        )
        .unwrap();

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved.events.contains(&BattleTurnEvent::Fainted {
        side: Side::Right,
        team_slot: TeamSlot::new(0),
    }));
    assert!(resolved.events.contains(&BattleTurnEvent::Fainted {
        side: Side::Right,
        team_slot: TeamSlot::new(1),
    }));

    let action_sets = battle.legal_action_sets(Side::Right).unwrap();

    assert_eq!(action_sets.len(), 2);
    assert!(action_sets.contains(&vec![
        BattleAction::Switch {
            active_slot: FieldSlot::new(0),
            target: BroughtSlot::new(2),
        },
        BattleAction::Switch {
            active_slot: FieldSlot::new(1),
            target: BroughtSlot::new(3),
        },
    ]));
    assert!(action_sets.contains(&vec![
        BattleAction::Switch {
            active_slot: FieldSlot::new(0),
            target: BroughtSlot::new(3),
        },
        BattleAction::Switch {
            active_slot: FieldSlot::new(1),
            target: BroughtSlot::new(2),
        },
    ]));
    assert!(battle.legal_actions(Side::Left).unwrap().is_empty());
}

#[test]
fn doubles_double_ko_replacement_phase_switches_both_slots_without_advancing_turn() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 100, max: 100 },
        Accuracy::chance(100),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100)
                    .with_level(50)
                    .with_moves([MoveId::new(1)])
                    .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                    .with_evs(StatLine::new(0, 0, 0, 0, 0, 252))
                    .with_base_stats(StatLine::new(45, 49, 49, 65, 65, 90)),
                BattlePokemon::new(PokemonId::new(3), 200)
                    .with_level(50)
                    .with_moves([MoveId::new(4)])
                    .with_current_hp(200)
                    .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                    .with_evs(StatLine::new(0, 0, 0, 0, 0, 0))
                    .with_base_stats(StatLine::new(79, 83, 100, 85, 105, 60)),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95)
                    .with_level(50)
                    .with_moves([MoveId::new(2)])
                    .with_current_hp(95)
                    .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                    .with_evs(StatLine::new(0, 0, 0, 0, 0, 0))
                    .with_base_stats(StatLine::new(39, 52, 43, 60, 50, 30)),
                BattlePokemon::new(PokemonId::new(2), 95)
                    .with_level(50)
                    .with_moves([MoveId::new(2)])
                    .with_current_hp(95)
                    .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                    .with_evs(StatLine::new(0, 0, 0, 0, 0, 0))
                    .with_base_stats(StatLine::new(39, 52, 43, 60, 50, 30)),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap();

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
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(4),
                target_slot: FieldSlot::new(1),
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
    battle
        .queue_action(
            Side::Right,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(2),
                target_slot: FieldSlot::new(1),
            },
        )
        .unwrap();

    let first_turn = battle.resolve_turn().unwrap();
    assert_eq!(first_turn.turn, 1);

    battle
        .queue_action(
            Side::Right,
            BattleAction::Switch {
                active_slot: FieldSlot::new(0),
                target: BroughtSlot::new(2),
            },
        )
        .unwrap();
    battle
        .queue_action(
            Side::Right,
            BattleAction::Switch {
                active_slot: FieldSlot::new(1),
                target: BroughtSlot::new(3),
            },
        )
        .unwrap();

    let replacement = battle.resolve_turn().unwrap();

    assert_eq!(
        replacement.events,
        vec![
            BattleTurnEvent::Switched {
                side: Side::Right,
                active_slot: FieldSlot::new(0),
                from_brought_slot: BroughtSlot::new(0),
                to_brought_slot: BroughtSlot::new(2),
                from_team_slot: TeamSlot::new(0),
                to_team_slot: TeamSlot::new(2),
            },
            BattleTurnEvent::Switched {
                side: Side::Right,
                active_slot: FieldSlot::new(1),
                from_brought_slot: BroughtSlot::new(1),
                to_brought_slot: BroughtSlot::new(3),
                from_team_slot: TeamSlot::new(1),
                to_team_slot: TeamSlot::new(3),
            },
        ]
    );
    assert_eq!(replacement.turn, 1);
    assert_eq!(battle.turn, 1);
    assert_eq!(
        battle.active_brought_slots(Side::Right).unwrap(),
        [BroughtSlot::new(2), BroughtSlot::new(3)]
    );
}

#[test]
fn doubles_accuracy_rolls_apply_per_active_slot() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 10, max: 10 },
        Accuracy::chance(95),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Doubles,
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
                BattlePokemon::new(PokemonId::new(1), 100).with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
        BattleSideSetup::doubles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
                BattlePokemon::new(PokemonId::new(2), 95).with_moves([MoveId::new(2)]),
            ]),
            [TeamSlot::new(0), TeamSlot::new(1)],
        ),
    )
    .unwrap();

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(1),
                target_slot: FieldSlot::new(1),
            },
        )
        .unwrap();
    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(4),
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
    battle
        .queue_action(
            Side::Right,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(2),
                target_slot: FieldSlot::new(0),
            },
        )
        .unwrap();

    let resolved = battle
        .resolve_turn_with_accuracy_rolls_per_slot([[96, 1], [1, 1]])
        .unwrap();

    assert_eq!(
        resolved.events,
        vec![
            BattleTurnEvent::MoveMissed {
                side: Side::Left,
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(1),
                target_side: Side::Right,
                target_slot: FieldSlot::new(1),
                accuracy: Accuracy::chance(95),
            },
            BattleTurnEvent::MoveUsed {
                side: Side::Left,
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(4),
                target_side: Side::Right,
                target_slot: FieldSlot::new(0),
                outcome: MoveOutcome {
                    damage: DamageRange { min: 10, max: 10 },
                    accuracy: Accuracy::chance(95),
                },
                target_hp_before: 95,
                target_hp_after: 85,
            },
            BattleTurnEvent::MoveUsed {
                side: Side::Right,
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(2),
                target_side: Side::Left,
                target_slot: FieldSlot::new(0),
                outcome: MoveOutcome {
                    damage: DamageRange { min: 10, max: 10 },
                    accuracy: Accuracy::chance(95),
                },
                target_hp_before: 100,
                target_hp_after: 90,
            },
            BattleTurnEvent::MoveUsed {
                side: Side::Right,
                active_slot: FieldSlot::new(1),
                move_id: MoveId::new(2),
                target_side: Side::Left,
                target_slot: FieldSlot::new(0),
                outcome: MoveOutcome {
                    damage: DamageRange { min: 10, max: 10 },
                    accuracy: Accuracy::chance(95),
                },
                target_hp_before: 90,
                target_hp_after: 80,
            },
        ]
    );
}

#[test]
fn switch_happens_before_moves() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 8, max: 8 },
        Accuracy::chance(100),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        sample_left_side(),
        sample_right_side(95),
    )
    .unwrap();

    battle
        .queue_action(
            Side::Left,
            BattleAction::Switch {
                active_slot: FieldSlot::new(0),
                target: BroughtSlot::new(1),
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

    let resolved = battle.resolve_turn().unwrap();

    assert_eq!(
        resolved.events[0],
        BattleTurnEvent::Switched {
            side: Side::Left,
            active_slot: FieldSlot::new(0),
            from_brought_slot: BroughtSlot::new(0),
            to_brought_slot: BroughtSlot::new(1),
            from_team_slot: TeamSlot::new(0),
            to_team_slot: TeamSlot::new(1),
        }
    );
    assert_eq!(
        battle.on_field(Side::Left).unwrap()[0].pokemon_id,
        PokemonId::new(3)
    );
    assert_eq!(battle.on_field(Side::Left).unwrap()[0].current_hp, 82);
}

#[test]
fn faster_side_moves_first_and_can_prevent_return_move() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 100, max: 100 },
        Accuracy::chance(100),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(1), 100)
                .with_level(50)
                .with_moves([MoveId::new(1)])
                .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                .with_evs(StatLine::new(0, 0, 0, 0, 0, 0))
                .with_base_stats(StatLine::new(45, 49, 49, 65, 65, 45))]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(2), 95)
                .with_level(50)
                .with_moves([MoveId::new(2)])
                .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                .with_evs(StatLine::new(0, 0, 0, 0, 0, 252))
                .with_base_stats(StatLine::new(39, 52, 43, 60, 50, 65))]),
            TeamSlot::new(0),
        ),
    )
    .unwrap();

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

    let resolved = battle.resolve_turn().unwrap();

    assert_eq!(
        resolved.events,
        vec![
            BattleTurnEvent::MoveUsed {
                side: Side::Right,
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(2),
                target_side: Side::Left,
                target_slot: FieldSlot::new(0),
                outcome: MoveOutcome {
                    damage: DamageRange { min: 100, max: 100 },
                    accuracy: Accuracy::chance(100),
                },
                target_hp_before: 100,
                target_hp_after: 0,
            },
            BattleTurnEvent::Fainted {
                side: Side::Left,
                team_slot: TeamSlot::new(0),
            },
        ]
    );
}

#[test]
fn higher_priority_move_beats_faster_opponent() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 12, max: 12 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    snapshot
        .moves
        .iter_mut()
        .find(|move_data| move_data.id == MoveId::new(1))
        .unwrap()
        .priority = 1;

    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(1), 100)
                .with_level(50)
                .with_moves([MoveId::new(1)])
                .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                .with_evs(StatLine::new(0, 0, 0, 0, 0, 0))
                .with_base_stats(StatLine::new(45, 49, 49, 65, 65, 45))]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(2), 95)
                .with_level(50)
                .with_moves([MoveId::new(2)])
                .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                .with_evs(StatLine::new(0, 0, 0, 0, 0, 252))
                .with_base_stats(StatLine::new(39, 52, 43, 60, 50, 65))]),
            TeamSlot::new(0),
        ),
    )
    .unwrap();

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

    let resolved = battle.resolve_turn().unwrap();

    assert_eq!(
        resolved.events[0],
        BattleTurnEvent::MoveUsed {
            side: Side::Left,
            active_slot: FieldSlot::new(0),
            move_id: MoveId::new(1),
            target_side: Side::Right,
            target_slot: FieldSlot::new(0),
            outcome: MoveOutcome {
                damage: DamageRange { min: 12, max: 12 },
                accuracy: Accuracy::chance(100),
            },
            target_hp_before: 95,
            target_hp_after: 83,
        }
    );
}

#[test]
fn speed_ties_resolve_left_before_right() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 7, max: 7 },
        Accuracy::chance(100),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(1), 100)
                .with_level(50)
                .with_moves([MoveId::new(1)])
                .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                .with_evs(StatLine::new(0, 0, 0, 0, 0, 0))
                .with_base_stats(StatLine::new(45, 49, 49, 65, 65, 45))]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(2), 95)
                .with_level(50)
                .with_moves([MoveId::new(2)])
                .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                .with_evs(StatLine::new(0, 0, 0, 0, 0, 0))
                .with_base_stats(StatLine::new(39, 52, 43, 60, 50, 45))]),
            TeamSlot::new(0),
        ),
    )
    .unwrap();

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

    let resolved = battle.resolve_turn().unwrap();

    assert_eq!(
        resolved.events[0],
        BattleTurnEvent::MoveUsed {
            side: Side::Left,
            active_slot: FieldSlot::new(0),
            move_id: MoveId::new(1),
            target_side: Side::Right,
            target_slot: FieldSlot::new(0),
            outcome: MoveOutcome {
                damage: DamageRange { min: 7, max: 7 },
                accuracy: Accuracy::chance(100),
            },
            target_hp_before: 95,
            target_hp_after: 88,
        }
    );
}

#[test]
fn paralysis_reduces_speed_for_move_order() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 10, max: 10 },
        Accuracy::chance(100),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(1), 100)
                .with_level(50)
                .with_status_condition(StatusCondition::Paralysis)
                .with_moves([MoveId::new(1)])
                .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                .with_evs(StatLine::new(0, 0, 0, 0, 0, 252))
                .with_base_stats(StatLine::new(45, 49, 49, 65, 65, 90))]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(2), 95)
                .with_level(50)
                .with_moves([MoveId::new(2)])
                .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                .with_evs(StatLine::new(0, 0, 0, 0, 0, 0))
                .with_base_stats(StatLine::new(39, 52, 43, 60, 50, 65))]),
            TeamSlot::new(0),
        ),
    )
    .unwrap();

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

    let resolved = battle.resolve_turn().unwrap();

    assert_eq!(
        resolved.events[0],
        BattleTurnEvent::MoveUsed {
            side: Side::Right,
            active_slot: FieldSlot::new(0),
            move_id: MoveId::new(2),
            target_side: Side::Left,
            target_slot: FieldSlot::new(0),
            outcome: MoveOutcome {
                damage: DamageRange { min: 10, max: 10 },
                accuracy: Accuracy::chance(100),
            },
            target_hp_before: 100,
            target_hp_after: 90,
        }
    );
}

#[test]
fn paralysis_can_prevent_action_for_a_turn() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 10, max: 10 },
        Accuracy::chance(100),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(1), 100)
                .with_status_condition(StatusCondition::Paralysis)
                .with_moves([MoveId::new(1)])]),
            TeamSlot::new(0),
        ),
        sample_right_side(95),
    )
    .unwrap();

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

    let resolved = battle
        .resolve_turn_with_status_rolls_per_slot([[25, 100], [100, 100]])
        .unwrap();

    assert!(
        resolved.events.iter().all(|event| !matches!(
            event,
            BattleTurnEvent::MoveUsed {
                side: Side::Left,
                ..
            }
        ))
    );
    assert_eq!(battle.on_field(Side::Right).unwrap()[0].current_hp, 95);
    assert_eq!(
        battle.on_field(Side::Left).unwrap()[0].status_condition,
        Some(StatusCondition::Paralysis)
    );
}

#[test]
fn guaranteed_miss_emits_missed_event_without_damage() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 25, max: 25 },
        Accuracy::chance(0),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        sample_left_side(),
        sample_right_side(95),
    )
    .unwrap();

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

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved.events.contains(&BattleTurnEvent::MoveMissed {
        side: Side::Left,
        active_slot: FieldSlot::new(0),
        move_id: MoveId::new(1),
        target_side: Side::Right,
        target_slot: FieldSlot::new(0),
        accuracy: Accuracy::chance(0),
    }));
    assert!(resolved.events.contains(&BattleTurnEvent::MoveMissed {
        side: Side::Right,
        active_slot: FieldSlot::new(0),
        move_id: MoveId::new(2),
        target_side: Side::Left,
        target_slot: FieldSlot::new(0),
        accuracy: Accuracy::chance(0),
    }));
    assert_eq!(battle.on_field(Side::Left).unwrap()[0].current_hp, 100);
    assert_eq!(battle.on_field(Side::Right).unwrap()[0].current_hp, 95);
}

#[test]
fn accuracy_rolls_can_force_a_non_guaranteed_miss() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 20, max: 20 },
        Accuracy::chance(95),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        sample_left_side(),
        sample_right_side(95),
    )
    .unwrap();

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

    let resolved = battle.resolve_turn_with_accuracy_rolls([96, 1]).unwrap();

    assert_eq!(
        resolved.events,
        vec![
            BattleTurnEvent::MoveMissed {
                side: Side::Left,
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(1),
                target_side: Side::Right,
                target_slot: FieldSlot::new(0),
                accuracy: Accuracy::chance(95),
            },
            BattleTurnEvent::MoveUsed {
                side: Side::Right,
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(2),
                target_side: Side::Left,
                target_slot: FieldSlot::new(0),
                outcome: MoveOutcome {
                    damage: DamageRange { min: 20, max: 20 },
                    accuracy: Accuracy::chance(95),
                },
                target_hp_before: 100,
                target_hp_after: 80,
            },
        ]
    );
}

#[test]
fn rejects_out_of_range_accuracy_rolls() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 20, max: 20 },
        Accuracy::chance(95),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        sample_left_side(),
        sample_right_side(95),
    )
    .unwrap();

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

    let error = battle.resolve_turn_with_accuracy_rolls([0, 1]).unwrap_err();

    assert_eq!(
        error,
        BattleStateError::InvalidAccuracyRoll {
            side: Side::Left,
            roll: 0,
        }
    );
}

#[test]
fn immunity_emits_no_effect_event_without_damage() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 30, max: 30 },
        Accuracy::chance(100),
    );
    let mut snapshot = support::load_battle_fixture();
    snapshot
        .type_chart
        .iter_mut()
        .find(|entry| {
            entry.attacking_type == rp_pokemon::Type::Grass
                && entry.defending_type == rp_pokemon::Type::Fire
        })
        .unwrap()
        .modifier_percent = 0;

    let mut battle = BattleState::from_teams(
        snapshot,
        mechanics,
        BattleStyle::Singles,
        sample_left_side(),
        sample_right_side(95),
    )
    .unwrap();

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

    let resolved = battle.resolve_turn().unwrap();

    assert!(resolved.events.contains(&BattleTurnEvent::MoveHadNoEffect {
        side: Side::Left,
        active_slot: FieldSlot::new(0),
        move_id: MoveId::new(1),
        target_side: Side::Right,
        target_slot: FieldSlot::new(0),
        outcome: MoveOutcome {
            damage: DamageRange { min: 30, max: 30 },
            accuracy: Accuracy::chance(100),
        },
    }));
    assert_eq!(battle.on_field(Side::Left).unwrap()[0].current_hp, 70);
    assert_eq!(battle.on_field(Side::Right).unwrap()[0].current_hp, 95);
}

#[test]
fn rejects_moves_not_in_learnset() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 5, max: 5 },
        Accuracy::chance(95),
    );

    let error = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(1), 100)
                .with_ability(AbilityId::new(1))
                .with_moves([MoveId::new(2)])]),
            TeamSlot::new(0),
        ),
        sample_right_side(95),
    )
    .unwrap_err();

    assert_eq!(
        error,
        BattleStateError::MoveNotLearned {
            pokemon_id: PokemonId::new(1),
            move_id: MoveId::new(2),
            version_group: String::from("red-blue"),
        }
    );
}

#[test]
fn rejects_switch_to_fainted_teammate() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 5, max: 5 },
        Accuracy::chance(95),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![
                BattlePokemon::new(PokemonId::new(1), 100)
                    .with_ability(AbilityId::new(1))
                    .with_moves([MoveId::new(1)]),
                BattlePokemon::new(PokemonId::new(3), 90)
                    .with_current_hp(0)
                    .with_moves([MoveId::new(4)]),
            ]),
            TeamSlot::new(0),
        ),
        sample_right_side(95),
    )
    .unwrap();

    let error = battle
        .queue_action(
            Side::Left,
            BattleAction::Switch {
                active_slot: FieldSlot::new(0),
                target: BroughtSlot::new(1),
            },
        )
        .unwrap_err();

    assert_eq!(
        error,
        BattleStateError::SwitchTargetFainted {
            side: Side::Left,
            target: BroughtSlot::new(1),
        }
    );
}

#[test]
fn stub_mechanics_reports_accuracy_and_damage_from_battle_state() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = StubMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
    );
    let battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(1), 100)
                .with_level(50)
                .with_moves([MoveId::new(1)])
                .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                .with_evs(StatLine::new(0, 252, 0, 0, 0, 252))
                .with_base_stats(StatLine::new(45, 49, 49, 65, 65, 45))
                .with_stat_stages(StatStages {
                    accuracy: 1,
                    ..StatStages::default()
                })]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(3), 100)
                .with_level(50)
                .with_moves([MoveId::new(4)])
                .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                .with_evs(StatLine::new(252, 0, 252, 0, 0, 0))
                .with_base_stats(StatLine::new(44, 48, 65, 50, 64, 43))
                .with_stat_stages(StatStages {
                    evasion: 2,
                    ..StatStages::default()
                })]),
            TeamSlot::new(0),
        ),
    )
    .unwrap()
    .with_terrain(Terrain::Grassy { turns_remaining: 5 });

    let validation = battle
        .validate_move_against_reference(
            &KnownLocalReference,
            Side::Left,
            FieldSlot::new(0),
            MoveId::new(1),
        )
        .unwrap();

    assert_eq!(
        validation.local,
        MoveOutcome {
            damage: DamageRange { min: 52, max: 62 },
            accuracy: Accuracy::chance(66),
        }
    );
}

#[test]
fn damage_rolls_change_live_damage_under_stub_mechanics() {
    let battle = || {
        BattleState::from_teams(
            support::load_battle_gen4_fixture(),
            StubMechanics::new(
                Generation::Gen4,
                MechanicsFlavor::CartridgeAccurate,
                VersionGroup::new(Generation::Gen4, "diamond-pearl"),
            ),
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
        .unwrap()
    };

    let mut low_roll_battle = battle();
    low_roll_battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(3),
                target_slot: FieldSlot::new(0),
            },
        )
        .unwrap();
    low_roll_battle
        .queue_action(
            Side::Right,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(4),
                target_slot: FieldSlot::new(0),
            },
        )
        .unwrap();
    let _low_roll = low_roll_battle
        .resolve_turn_with_damage_rolls_per_slot([[85, 100], [100, 100]])
        .unwrap();

    let mut high_roll_battle = battle();
    high_roll_battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(3),
                target_slot: FieldSlot::new(0),
            },
        )
        .unwrap();
    high_roll_battle
        .queue_action(
            Side::Right,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(4),
                target_slot: FieldSlot::new(0),
            },
        )
        .unwrap();
    let _high_roll = high_roll_battle
        .resolve_turn_with_damage_rolls_per_slot([[100, 100], [100, 100]])
        .unwrap();

    assert_eq!(low_roll_battle.on_field(Side::Right).unwrap()[0].current_hp, 139);
    assert_eq!(high_roll_battle.on_field(Side::Right).unwrap()[0].current_hp, 136);
}

#[test]
fn critical_hits_change_live_damage_under_stub_mechanics() {
    let version_group = VersionGroup::new(Generation::Gen4, "diamond-pearl");
    let mechanics = StubMechanics::new(
        Generation::Gen4,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
    );

    let battle = || {
        BattleState::from_teams(
            support::load_battle_gen4_fixture(),
            mechanics.clone(),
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
        .unwrap()
    };

    let mut normal_battle = battle();
    normal_battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(3),
                target_slot: FieldSlot::new(0),
            },
        )
        .unwrap();
    normal_battle
        .queue_action(
            Side::Right,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(4),
                target_slot: FieldSlot::new(0),
            },
        )
        .unwrap();
    let normal = normal_battle
        .resolve_turn_with_critical_hits_per_slot([[false, false], [false, false]])
        .unwrap();

    let mut critical_battle = battle();
    critical_battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(3),
                target_slot: FieldSlot::new(0),
            },
        )
        .unwrap();
    critical_battle
        .queue_action(
            Side::Right,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(4),
                target_slot: FieldSlot::new(0),
            },
        )
        .unwrap();
    let critical = critical_battle
        .resolve_turn_with_critical_hits_per_slot([[true, false], [false, false]])
        .unwrap();

    let normal_outcome = normal
        .events
        .iter()
        .find_map(|event| match event {
            BattleTurnEvent::MoveUsed {
                side: Side::Left,
                outcome,
                ..
            } => Some(*outcome),
            _ => None,
        })
        .unwrap();
    let critical_outcome = critical
        .events
        .iter()
        .find_map(|event| match event {
            BattleTurnEvent::MoveUsed {
                side: Side::Left,
                outcome,
                ..
            } => Some(*outcome),
            _ => None,
        })
        .unwrap();

    assert!(critical_outcome.damage.max > normal_outcome.damage.max);
    assert!(
        critical_battle.on_field(Side::Right).unwrap()[0].current_hp
            < normal_battle.on_field(Side::Right).unwrap()[0].current_hp
    );
}

#[test]
fn battle_is_over_when_one_side_has_no_remaining_brought_pokemon() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 95, max: 95 },
        Accuracy::chance(100),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        sample_left_side(),
        sample_right_side(95),
    )
    .unwrap();

    assert!(!battle.is_over());
    assert_eq!(battle.winner(), None);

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

    let _resolved = battle.resolve_turn().unwrap();

    assert!(battle.is_over());
    assert_eq!(battle.winner(), Some(Side::Left));
}

#[test]
fn battle_has_no_winner_when_both_sides_lose_last_pokemon() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 0, max: 0 },
        Accuracy::chance(100),
    );
    let mut battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(1), 100)
                .with_current_hp(1)
                .with_status_condition(StatusCondition::Burn)
                .with_moves([MoveId::new(1)])]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(2), 95)
                .with_current_hp(1)
                .with_status_condition(StatusCondition::Poison)
                .with_moves([MoveId::new(2)])]),
            TeamSlot::new(0),
        ),
    )
    .unwrap();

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

    let _resolved = battle.resolve_turn().unwrap();

    assert!(battle.is_over());
    assert_eq!(battle.winner(), None);
}

#[test]
fn move_outcome_branches_report_normal_crit_and_probability() {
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

    assert_eq!(branches.critical_hit_chance, Probability::new(1, 16));
    assert!(branches.critical.damage.max > branches.normal.damage.max);
    assert_eq!(branches.pick(false), branches.normal);
    assert_eq!(branches.pick(true), branches.critical);
}

#[test]
fn rejects_out_of_range_damage_rolls() {
    let version_group = VersionGroup::new(Generation::Gen4, "diamond-pearl");
    let mechanics = StubMechanics::new(
        Generation::Gen4,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
    );
    let mut battle = BattleState::from_teams(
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

    battle
        .queue_action(
            Side::Left,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(3),
                target_slot: FieldSlot::new(0),
            },
        )
        .unwrap();
    battle
        .queue_action(
            Side::Right,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(4),
                target_slot: FieldSlot::new(0),
            },
        )
        .unwrap();

    let error = battle
        .resolve_turn_with_damage_rolls_per_slot([[84, 100], [100, 100]])
        .unwrap_err();

    assert_eq!(
        error,
        BattleStateError::InvalidAccuracyRoll {
            side: Side::Left,
            roll: 84,
        }
    );
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FixedDamageMechanics {
    generation: Generation,
    flavor: MechanicsFlavor,
    version_group: VersionGroup,
    damage: DamageRange,
    accuracy: Accuracy,
}

impl FixedDamageMechanics {
    fn new(
        generation: Generation,
        flavor: MechanicsFlavor,
        version_group: VersionGroup,
        damage: DamageRange,
        accuracy: Accuracy,
    ) -> Self {
        Self {
            generation,
            flavor,
            version_group,
            damage,
            accuracy,
        }
    }
}

impl BattleMechanics for FixedDamageMechanics {
    fn generation(&self) -> Generation {
        self.generation
    }

    fn flavor(&self) -> MechanicsFlavor {
        self.flavor
    }

    fn version_group(&self) -> VersionGroup {
        self.version_group.clone()
    }

    fn move_outcome(&self, _context: rp_battle::MoveContext<'_>) -> MoveOutcome {
        MoveOutcome {
            damage: self.damage,
            accuracy: self.accuracy,
        }
    }
}

struct KnownLocalReference;

impl rp_battle::ReferenceEngine for KnownLocalReference {
    fn validate_move_case(&self, case: &rp_battle::ReferenceCase) -> MoveOutcome {
        case.expected
    }
}

fn sample_left_side() -> BattleSideSetup {
    BattleSideSetup::singles(
        BattleTeam::new(vec![
            BattlePokemon::new(PokemonId::new(1), 100)
                .with_nickname("Bulby")
                .with_ability(AbilityId::new(1))
                .with_item(ItemId::new(1))
                .with_moves([MoveId::new(1)]),
            BattlePokemon::new(PokemonId::new(3), 90).with_moves([MoveId::new(4)]),
        ]),
        TeamSlot::new(0),
    )
}

fn preview_left_side() -> BattleSideSetup {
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
                .with_moves([MoveId::new(4)])
                .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                .with_evs(StatLine::new(0, 0, 252, 0, 4, 252))
                .with_base_stats(StatLine::new(79, 83, 100, 85, 105, 78)),
            BattlePokemon::new(PokemonId::new(1), 100)
                .with_nickname("Reserve-A")
                .with_ability(AbilityId::new(1))
                .with_moves([MoveId::new(1)]),
            BattlePokemon::new(PokemonId::new(3), 90)
                .with_nickname("Not Brought")
                .with_moves([MoveId::new(4)]),
            BattlePokemon::new(PokemonId::new(1), 100)
                .with_nickname("Reserve-B")
                .with_moves([MoveId::new(1)]),
            BattlePokemon::new(PokemonId::new(3), 90)
                .with_nickname("Bench")
                .with_moves([MoveId::new(4)]),
        ]),
        TeamSlot::new(0),
    )
    .with_brought([
        TeamSlot::new(0),
        TeamSlot::new(1),
        TeamSlot::new(2),
        TeamSlot::new(4),
    ])
}

fn preview_right_side() -> BattleSideSetup {
    BattleSideSetup::singles(
        BattleTeam::new(vec![
            BattlePokemon::new(PokemonId::new(2), 95)
                .with_ability(AbilityId::new(2))
                .with_moves([MoveId::new(2)])
                .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                .with_evs(StatLine::new(0, 0, 0, 252, 4, 252))
                .with_base_stats(StatLine::new(78, 84, 78, 109, 85, 100))
                .with_status_condition(StatusCondition::Toxic { counter: 2 })
                .with_volatile_conditions([VolatileCondition::Confusion { turns_remaining: 2 }]),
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
    ])
}

fn sample_right_side(current_hp: u16) -> BattleSideSetup {
    BattleSideSetup::singles(
        BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(2), 95)
            .with_current_hp(current_hp)
            .with_ability(AbilityId::new(2))
            .with_moves([MoveId::new(2)])]),
        TeamSlot::new(0),
    )
}
