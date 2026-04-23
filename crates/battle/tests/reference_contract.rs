mod support;

use rp_battle::{
    Accuracy, BattleMechanics, BattlePokemon, BattleSideSetup, BattleState, BattleStyle,
    BattleTeam, DamageRange, FieldSlot, MoveOutcome, ReferenceCase, ReferenceEngine, Side,
    TeamSlot,
};
use rp_core::{AbilityId, Generation, MechanicsFlavor, MoveId, PokemonId, VersionGroup};

struct KnownGoodReference;

impl ReferenceEngine for KnownGoodReference {
    fn validate_move_case(&self, case: &ReferenceCase) -> MoveOutcome {
        case.expected
    }
}

#[test]
fn reference_cases_are_version_group_scoped() {
    let case = ReferenceCase {
        generation: Generation::Gen1,
        flavor: MechanicsFlavor::CartridgeAccurate,
        version_group: VersionGroup::new(Generation::Gen1, "red-blue"),
        description: String::from("placeholder parity case"),
        attacker_side: Side::Left,
        attacker_field_slot: FieldSlot::new(0),
        attacker_team_slot: TeamSlot::new(0),
        attacker_pokemon_id: PokemonId::new(1),
        defender_side: Side::Right,
        defender_team_slot: TeamSlot::new(0),
        defender_pokemon_id: PokemonId::new(2),
        move_id: MoveId::new(1),
        is_critical_hit: false,
        terrain: None,
        weather: None,
        expected: MoveOutcome {
            damage: DamageRange { min: 12, max: 15 },
            accuracy: Accuracy::chance(95),
        },
    };

    let result = KnownGoodReference.validate_move_case(&case);

    assert_eq!(
        result,
        MoveOutcome {
            damage: DamageRange { min: 12, max: 15 },
            accuracy: Accuracy::chance(95),
        }
    );
    assert_eq!(case.version_group.key, "red-blue");
    assert_eq!(case.attacker_side, Side::Left);
}

#[test]
fn validates_live_battle_against_reference_engine() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 18, max: 22 },
        Accuracy::chance(90),
    );
    let battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(1), 100)
                .with_ability(AbilityId::new(1))
                .with_moves([MoveId::new(1)])]),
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

    let validation = battle
        .validate_move_against_reference(
            &KnownGoodReference,
            Side::Left,
            FieldSlot::new(0),
            MoveId::new(1),
        )
        .unwrap();

    assert!(validation.matches());
    assert_eq!(
        validation.local,
        MoveOutcome {
            damage: DamageRange { min: 18, max: 22 },
            accuracy: Accuracy::chance(90),
        }
    );
    assert_eq!(validation.reference, validation.local);
    assert_eq!(validation.case.attacker_side, Side::Left);
    assert_eq!(validation.case.defender_side, Side::Right);
    assert_eq!(validation.case.attacker_team_slot, TeamSlot::new(0));
    assert_eq!(validation.case.defender_team_slot, TeamSlot::new(0));
    assert!(!validation.case.is_critical_hit);
    assert_eq!(validation.case.expected.accuracy, Accuracy::chance(90));
}

#[test]
fn validates_critical_hit_cases_against_reference_engine() {
    let version_group = VersionGroup::new(Generation::Gen1, "red-blue");
    let mechanics = FixedDamageMechanics::new(
        Generation::Gen1,
        MechanicsFlavor::CartridgeAccurate,
        version_group,
        DamageRange { min: 18, max: 22 },
        Accuracy::chance(90),
    );
    let battle = BattleState::from_teams(
        support::load_battle_fixture(),
        mechanics,
        BattleStyle::Singles,
        BattleSideSetup::singles(
            BattleTeam::new(vec![BattlePokemon::new(PokemonId::new(1), 100)
                .with_ability(AbilityId::new(1))
                .with_moves([MoveId::new(1)])]),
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

    let validation = battle
        .validate_move_against_reference_with_critical_hit(
            &KnownGoodReference,
            Side::Left,
            FieldSlot::new(0),
            MoveId::new(1),
            true,
        )
        .unwrap();

    assert!(validation.matches());
    assert!(validation.case.is_critical_hit);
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
