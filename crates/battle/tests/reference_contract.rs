use rp_battle::{DamageRange, ReferenceCase, ReferenceEngine};
use rp_core::{Generation, MechanicsFlavor, VersionGroup};

struct KnownGoodReference;

impl ReferenceEngine for KnownGoodReference {
    fn validate_damage_case(&self, case: &ReferenceCase) -> DamageRange {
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
        expected: DamageRange { min: 12, max: 15 },
    };

    let result = KnownGoodReference.validate_damage_case(&case);

    assert_eq!(result, DamageRange { min: 12, max: 15 });
    assert_eq!(case.version_group.key, "red-blue");
}
