use rp_core::{Generation, MechanicsFlavor, VersionGroup};

use crate::DamageRange;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReferenceCase {
    pub generation: Generation,
    pub flavor: MechanicsFlavor,
    pub version_group: VersionGroup,
    pub description: String,
    pub expected: DamageRange,
}

pub trait ReferenceEngine {
    fn validate_damage_case(&self, case: &ReferenceCase) -> DamageRange;
}

