use rp_core::{Generation, MechanicsFlavor, VersionGroup};

use crate::mechanics::BattleMechanics;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BattleStyle {
    Singles,
    Doubles,
}

pub struct BattleState<M> {
    pub mechanics: M,
    pub generation: Generation,
    pub flavor: MechanicsFlavor,
    pub version_group: VersionGroup,
    pub style: BattleStyle,
}

impl<M: BattleMechanics> BattleState<M> {
    pub fn new(mechanics: M, style: BattleStyle) -> Self {
        let generation = mechanics.generation();
        let flavor = mechanics.flavor();
        let version_group = mechanics.version_group();

        Self {
            generation,
            flavor,
            version_group,
            mechanics,
            style,
        }
    }
}
