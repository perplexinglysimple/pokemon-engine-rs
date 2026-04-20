mod support;

use rp_battle::{
    Accuracy, BattleAction, BattleMechanics, BattlePokemon, BattleSideSetup, BattleState,
    BattleStateError, BattleStyle, BattleTeam, BattleTurnEvent, BroughtSlot, DamageRange,
    FieldSlot, MoveOutcome, Side, StatLine, StatStages, StatusCondition, TeamSlot, Terrain,
    VolatileCondition,
};
use rp_core::{AbilityId, Generation, ItemId, MechanicsFlavor, MoveId, PokemonId, VersionGroup};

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
            },
        )
        .unwrap();
    battle
        .queue_action(
            Side::Right,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(2),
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
                outcome: MoveOutcome {
                    damage: DamageRange { min: 10, max: 10 },
                    accuracy: Accuracy::chance(100),
                },
                target_hp_before: 100,
                target_hp_after: 90,
            },
            BattleTurnEvent::MoveUsed {
                side: Side::Left,
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(1),
                target_side: Side::Right,
                outcome: MoveOutcome {
                    damage: DamageRange { min: 10, max: 10 },
                    accuracy: Accuracy::chance(100),
                },
                target_hp_before: 95,
                target_hp_after: 85,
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
            },
        )
        .unwrap();
    battle
        .queue_action(
            Side::Right,
            BattleAction::UseMove {
                active_slot: FieldSlot::new(0),
                move_id: MoveId::new(2),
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
            damage: DamageRange { min: 54, max: 66 },
            accuracy: Accuracy::chance(66),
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
