use rp_battle::{BattleState, BattleStyle};
use rp_battle::mechanics::StubMechanics;
use rp_core::{Generation, MechanicsFlavor, VersionGroup};

#[test]
fn battle_state_captures_generation_and_version_group() {
    let version_group = VersionGroup::new(Generation::Gen4, "platinum");
    let mechanics = StubMechanics::new(
        Generation::Gen4,
        MechanicsFlavor::ShowdownCompetitive,
        version_group,
    );

    let state = BattleState::new(mechanics, BattleStyle::Singles);

    assert_eq!(state.generation, Generation::Gen4);
    assert_eq!(state.flavor, MechanicsFlavor::ShowdownCompetitive);
    assert_eq!(state.version_group.key, "platinum");
}

