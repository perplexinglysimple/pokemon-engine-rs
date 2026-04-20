use std::path::PathBuf;

use rp_pokemon::{
    load_snapshot_dir, load_snapshot_file, SnapshotLoadError, SnapshotValidationError,
    CURRENT_SNAPSHOT_SCHEMA_VERSION,
};

#[test]
fn loads_snapshot_file_fixture() {
    let path = fixture_path("sample_snapshot.json");

    let document = load_snapshot_file(path).unwrap();

    assert_eq!(
        document.meta.schema_version,
        CURRENT_SNAPSHOT_SCHEMA_VERSION
    );
    assert_eq!(document.meta.dataset_key, "gen1-red-blue");
    assert_eq!(document.snapshot.pokemon.len(), 1);
    assert_eq!(document.snapshot.moves.len(), 1);
    assert_eq!(document.snapshot.abilities.len(), 1);
    assert_eq!(document.snapshot.items.len(), 1);
    assert_eq!(document.snapshot.learnsets.len(), 1);
    assert_eq!(document.snapshot.forms.len(), 1);
    assert_eq!(document.snapshot.type_chart.len(), 2);
    assert_eq!(document.snapshot.pokemon[0].name, "Bulbasaur");
    assert_eq!(document.snapshot.moves[0].name, "Pound");
}

#[test]
fn loads_snapshot_directory_fixture() {
    let path = fixture_path("sample_snapshot_dir");

    let document = load_snapshot_dir(path).unwrap();

    assert_eq!(
        document.meta.schema_version,
        CURRENT_SNAPSHOT_SCHEMA_VERSION
    );
    assert_eq!(document.meta.dataset_key, "gen1-red-blue");
    assert_eq!(document.snapshot.pokemon[0].id.get(), 1);
    assert_eq!(document.snapshot.pokemon[1].id.get(), 2);
    assert_eq!(document.snapshot.moves[0].id.get(), 1);
    assert_eq!(document.snapshot.moves[1].id.get(), 2);
    assert_eq!(document.snapshot.abilities[0].id.get(), 1);
    assert_eq!(document.snapshot.items[0].id.get(), 1);
    assert_eq!(document.snapshot.learnsets[0].pokemon_id.get(), 1);
    assert_eq!(document.snapshot.forms[0].pokemon_id.get(), 1);
    assert_eq!(document.snapshot.type_chart[0].modifier_percent, 50);
}

#[test]
fn rejects_unsupported_schema_fixture() {
    let path = fixture_path("unsupported_schema_snapshot.json");

    let error = load_snapshot_file(path).unwrap_err();

    assert!(matches!(
        error,
        SnapshotLoadError::Validation(SnapshotValidationError::UnsupportedSchemaVersion { .. })
    ));
}

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}
