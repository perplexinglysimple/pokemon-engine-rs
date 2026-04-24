mod support;

use rp_battle::{
    mechanics::StubMechanics, BattleAction, BattlePokemon, BattleSideSetup, BattleState,
    BattleStyle, BattleTeam, FieldSlot, Side, StatLine, TeamSlot,
};
use rp_core::{AbilityId, Generation, MechanicsFlavor, MoveId, PokemonId, VersionGroup};

use support::{
    showdown_available, showdown_hp_event, run_showdown_battle, load_battle_gen4_fixture,
    ShowdownBattleRequest, ShowdownPlayerOptions, ShowdownPokemonSet, ShowdownStats,
    ShowdownTurnChoice,
};

#[test]
#[ignore = "requires a local Pokemon Showdown binary or checkout via RP_SHOWDOWN_BIN or RP_SHOWDOWN_REPO"]
fn showdown_subprocess_matches_local_turn_with_fixed_seed_and_exact_choices() {
    if !showdown_available() {
        eprintln!("set RP_SHOWDOWN_BIN or RP_SHOWDOWN_REPO to run this harness");
        return;
    }

    let showdown = run_showdown_battle(&ShowdownBattleRequest {
        formatid: String::from("gen4customgame"),
        seed: [1, 2, 3, 4],
        p1: ShowdownPlayerOptions {
            name: String::from("Alice"),
            team: vec![ShowdownPokemonSet {
                name: String::new(),
                species: String::from("Bulbasaur"),
                ability: String::from("Overgrow"),
                moves: vec![String::from("Vine Whip")],
                level: 50,
                nature: Some(String::from("Serious")),
                evs: ShowdownStats::new(0, 252, 0, 0, 0, 0),
                ivs: ShowdownStats::new(31, 31, 31, 31, 31, 31),
            }],
        },
        p2: ShowdownPlayerOptions {
            name: String::from("Bob"),
            team: vec![ShowdownPokemonSet {
                name: String::new(),
                species: String::from("Squirtle"),
                ability: String::from("Torrent"),
                moves: vec![String::from("Water Gun")],
                level: 50,
                nature: Some(String::from("Serious")),
                evs: ShowdownStats::new(252, 0, 252, 0, 0, 0),
                ivs: ShowdownStats::new(31, 31, 31, 31, 31, 31),
            }],
        },
        turns: vec![ShowdownTurnChoice {
            p1: String::from("move 1"),
            p2: String::from("move 1"),
        }],
        stop_after_turn: Some(1),
    })
    .expect("showdown harness should be configured");

    assert!(showdown
        .public_lines
        .iter()
        .any(|line| line == "|move|p1a: Bulbasaur|Vine Whip|p2a: Squirtle"));
    assert!(showdown
        .public_lines
        .iter()
        .any(|line| line == "|move|p2a: Squirtle|Water Gun|p1a: Bulbasaur"));

    let bulbasaur_hp = showdown_hp_event(&showdown.secret_lines[0], "p1a: Bulbasaur")
        .expect("p1 secret feed should include Bulbasaur HP");
    let squirtle_hp = showdown_hp_event(&showdown.secret_lines[1], "p2a: Squirtle")
        .expect("p2 secret feed should include Squirtle HP");

    let mut matching_turn = None;
    for left_roll in 85..=100 {
        for right_roll in 85..=100 {
            let mut battle = local_battle();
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
                        move_id: MoveId::new(4),
                        target_slot: FieldSlot::new(0),
                    },
                )
                .unwrap();

            let resolved = battle
                .resolve_turn_with_damage_rolls_per_slot([[left_roll, 100], [right_roll, 100]])
                .unwrap();
            let left_after = battle.on_field(Side::Left).unwrap()[0].current_hp;
            let right_after = battle.on_field(Side::Right).unwrap()[0].current_hp;

            if left_after == bulbasaur_hp.current_hp && right_after == squirtle_hp.current_hp {
                matching_turn = Some(resolved);
                break;
            }
        }
        if matching_turn.is_some() {
            break;
        }
    }

    let resolved = matching_turn.expect(
        "one local damage-roll combination should match the fixed-seed Showdown turn",
    );

    assert_eq!(resolved.turn, 1);
    assert_eq!(bulbasaur_hp.max_hp, 120);
    assert_eq!(squirtle_hp.max_hp, 151);
}

fn local_battle() -> BattleState<StubMechanics> {
    let version_group = VersionGroup::new(Generation::Gen4, "diamond-pearl");
    let mechanics = StubMechanics::new(
        Generation::Gen4,
        MechanicsFlavor::ShowdownCompetitive,
        version_group,
    );

    BattleState::from_teams(
        load_battle_gen4_fixture(),
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(1), 120)
                .with_level(50)
                .with_ability(AbilityId::new(1))
                .with_moves([MoveId::new(1)])
                .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                .with_evs(StatLine::new(0, 252, 0, 0, 0, 0))
                .with_base_stats(StatLine::new(45, 49, 49, 65, 65, 45))]),
            TeamSlot::new(0),
        ),
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(3), 151)
                .with_level(50)
                .with_ability(AbilityId::new(3))
                .with_moves([MoveId::new(4)])
                .with_ivs(StatLine::new(31, 31, 31, 31, 31, 31))
                .with_evs(StatLine::new(252, 0, 252, 0, 0, 0))
                .with_base_stats(StatLine::new(44, 48, 65, 50, 64, 43))]),
            TeamSlot::new(0),
        ),
    )
    .unwrap()
}
