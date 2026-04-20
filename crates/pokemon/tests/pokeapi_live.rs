use std::time::{SystemTime, UNIX_EPOCH};

use rp_core::{Generation, MechanicsFlavor};
use rp_pokemon::{import_pokeapi_snapshot_to_dir, load_snapshot_dir, PokeApiImportConfig};

#[test]
#[ignore = "requires live network access to PokeAPI"]
fn imports_live_pokeapi_snapshot_and_round_trips_directory_snapshot() {
    let mut config = PokeApiImportConfig::new(
        Generation::Gen3,
        "ruby-sapphire",
        MechanicsFlavor::CartridgeAccurate,
    );
    config.pokemon = vec![String::from("treecko")];
    config.moves = vec![String::from("tackle")];
    config.abilities = vec![String::from("overgrow")];
    config.items = vec![String::from("oran-berry")];
    config.fetched_at = String::from("2026-04-17T00:00:00Z");

    let path = std::env::temp_dir().join(format!(
        "rustpoke-live-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));

    let document = import_pokeapi_snapshot_to_dir(&config, &path).unwrap();
    let loaded = load_snapshot_dir(&path).unwrap();

    assert_eq!(document.meta.dataset_key, "gen3-ruby-sapphire");
    assert_eq!(loaded.meta.dataset_key, "gen3-ruby-sapphire");
    assert_eq!(loaded.snapshot.pokemon.len(), 1);
    assert_eq!(loaded.snapshot.moves.len(), 1);
    assert_eq!(loaded.snapshot.abilities.len(), 1);
    assert_eq!(loaded.snapshot.items.len(), 1);
    assert!(!loaded.snapshot.learnsets.is_empty());
    assert!(!loaded.snapshot.forms.is_empty());
    assert!(!loaded.snapshot.type_chart.is_empty());
    assert_eq!(loaded.snapshot.pokemon[0].name, "treecko");
    assert_eq!(loaded.snapshot.moves[0].name, "tackle");
    assert_eq!(loaded.snapshot.abilities[0].name, "overgrow");
    assert_eq!(loaded.snapshot.items[0].name, "oran-berry");
}
