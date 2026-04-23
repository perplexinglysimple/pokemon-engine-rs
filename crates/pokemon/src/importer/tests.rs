use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use reqwest::blocking::Client;
use rp_core::{Generation, MechanicsFlavor};

use crate::dex::FormBattleMechanic;
use crate::loader::load_snapshot_file;

use super::api::PokeApiSpecies;
use super::{
    import_pokeapi_generation_snapshot, import_pokeapi_generation_snapshot_to_dir,
    import_pokeapi_generation_snapshot_to_file, import_pokeapi_snapshot,
    import_pokeapi_snapshot_to_dir, import_pokeapi_snapshot_to_file,
    import_pokemon_species_varieties, PokeApiImportConfig,
};

#[test]
fn imports_selected_resources_into_snapshot_schema() {
    let server = spawn_http_server(routes_for_selected_import());
    let mut config = sample_config(server.base_url());
    config.pokemon = vec![String::from("bulbasaur")];
    config.moves = vec![String::from("tackle")];
    config.abilities = vec![String::from("overgrow")];
    config.items = vec![String::from("potion")];

    let document = import_pokeapi_snapshot(&config).unwrap();

    assert_eq!(document.meta.dataset_key, "gen1-red-blue");
    assert_eq!(document.snapshot.pokemon.len(), 1);
    assert_eq!(document.snapshot.moves.len(), 1);
    assert_eq!(document.snapshot.abilities.len(), 1);
    assert_eq!(document.snapshot.items.len(), 1);
    assert_eq!(document.snapshot.learnsets.len(), 1);
    assert_eq!(document.snapshot.forms.len(), 1);
    assert_eq!(document.snapshot.type_chart.len(), 9);
    assert_eq!(document.snapshot.pokemon[0].name, "bulbasaur");
    assert_eq!(
        document.snapshot.moves[0].move_type,
        crate::dex::Type::Normal
    );
    assert_eq!(document.snapshot.moves[0].priority, 1);
    assert_eq!(document.snapshot.moves[0].target_key, "selected-pokemon");
    assert_eq!(
        document.snapshot.moves[0].short_effect.as_deref(),
        Some("Hits the target.")
    );
    assert_eq!(document.snapshot.moves[0].pp, 35);
    assert_eq!(document.snapshot.moves[0].crit_rate, 0);
    assert!(document.snapshot.moves[0]
        .flags
        .contains(&String::from("contact")));
    assert_eq!(
        document.snapshot.abilities[0].short_effect.as_deref(),
        Some("Boosts grass moves.")
    );
    assert_eq!(document.snapshot.items[0].category, "medicine");
    assert_eq!(document.snapshot.pokemon[0].base_stats.hp, 45);
    assert_eq!(document.snapshot.pokemon[0].base_stats.attack, 49);
    assert_eq!(document.snapshot.pokemon[0].base_stats.special_attack, 65);
    assert_eq!(document.snapshot.pokemon[0].base_stats.speed, 45);
}

#[test]
fn imports_full_generation_snapshot() {
    let server = spawn_http_server(routes_for_generation_import());
    let config = sample_config(server.base_url());

    let document = import_pokeapi_generation_snapshot(&config).unwrap();

    assert_eq!(document.meta.dataset_key, "gen1-red-blue");
    assert_eq!(document.snapshot.pokemon.len(), 1);
    assert_eq!(document.snapshot.moves.len(), 1);
    assert_eq!(document.snapshot.moves[0].priority, 1);
    assert_eq!(document.snapshot.moves[0].target_key, "selected-pokemon");
    assert_eq!(
        document.snapshot.moves[0].short_effect.as_deref(),
        Some("Hits the target.")
    );
    assert_eq!(document.snapshot.moves[0].pp, 35);
    assert_eq!(document.snapshot.moves[0].crit_rate, 0);
    assert!(document.snapshot.moves[0]
        .flags
        .contains(&String::from("contact")));
    assert_eq!(document.snapshot.abilities.len(), 1);
    assert_eq!(document.snapshot.items.len(), 1);
    assert_eq!(document.snapshot.learnsets.len(), 1);
    assert_eq!(document.snapshot.forms.len(), 1);
    assert_eq!(document.snapshot.type_chart.len(), 4);
    assert_eq!(document.snapshot.pokemon[0].base_stats.hp, 45);
    assert_eq!(document.snapshot.pokemon[0].base_stats.speed, 45);
}

#[test]
fn imports_mega_forms_and_links_required_mega_stones() {
    let server = spawn_http_server(routes_for_mega_selected_import());
    let mut config = sample_config_for(
        server.base_url(),
        Generation::Gen6,
        "x-y",
        MechanicsFlavor::CartridgeAccurate,
    );
    config.pokemon = vec![String::from("charizard")];
    config.moves = vec![String::from("flamethrower")];
    config.abilities = vec![String::from("blaze")];

    let document = import_pokeapi_snapshot(&config).unwrap();

    assert_eq!(document.snapshot.pokemon.len(), 1);
    assert!(document
        .snapshot
        .items
        .iter()
        .any(|item| item.name == "charizardite-x"));
    assert_eq!(document.snapshot.forms.len(), 2);

    let mega_form = document
        .snapshot
        .forms
        .iter()
        .find(|form| form.name == "charizard-mega-x")
        .unwrap();
    assert_eq!(mega_form.base_pokemon_id.unwrap().get(), 6);
    assert_eq!(
        mega_form.battle_mechanic,
        Some(FormBattleMechanic::MegaEvolution)
    );
    assert_eq!(
        mega_form.introduced_in_version_group_key.as_deref(),
        Some("x-y")
    );
    assert!(mega_form.required_item_id.is_some());
}

#[test]
fn imports_gigantamax_forms_with_mechanic_metadata() {
    let server = spawn_http_server(routes_for_gmax_selected_import());
    let mut config = sample_config_for(
        server.base_url(),
        Generation::Gen8,
        "sword-shield",
        MechanicsFlavor::CartridgeAccurate,
    );
    config.pokemon = vec![String::from("meowth")];
    config.moves = vec![String::from("slash")];
    config.abilities = vec![String::from("pickup")];

    let document = import_pokeapi_snapshot(&config).unwrap();

    assert_eq!(document.snapshot.pokemon.len(), 1);
    assert_eq!(document.snapshot.forms.len(), 2);

    let gmax_form = document
        .snapshot
        .forms
        .iter()
        .find(|form| form.name == "meowth-gmax")
        .unwrap();
    assert_eq!(gmax_form.base_pokemon_id.unwrap().get(), 52);
    assert_eq!(
        gmax_form.battle_mechanic,
        Some(FormBattleMechanic::Gigantamax)
    );
    assert_eq!(
        gmax_form.introduced_in_version_group_key.as_deref(),
        Some("sword-shield")
    );
    assert_eq!(gmax_form.required_item_id, None);
}

#[test]
fn skips_forms_not_yet_available_in_target_version_group() {
    let server = spawn_http_server(routes_for_oras_only_form_import());
    let mut config = sample_config_for(
        server.base_url(),
        Generation::Gen6,
        "x-y",
        MechanicsFlavor::CartridgeAccurate,
    );
    config.pokemon = vec![String::from("charizard")];
    config.moves = vec![String::from("flamethrower")];
    config.abilities = vec![String::from("blaze")];

    let document = import_pokeapi_snapshot(&config).unwrap();

    assert_eq!(document.snapshot.forms.len(), 1);
    assert_eq!(document.snapshot.forms[0].name, "charizard");
}

#[test]
fn imports_species_varieties_when_varieties_list_is_empty() {
    let server = spawn_http_server(routes_for_selected_import());
    let config = sample_config(server.base_url());
    let species: PokeApiSpecies =
        serde_json::from_str(&species_body(1, "generation-i", None)).unwrap();

    let bundles = import_pokemon_species_varieties(&Client::new(), &config, &species).unwrap();

    assert_eq!(bundles.len(), 1);
    assert_eq!(bundles[0].pokemon.id.get(), 1);
    assert_eq!(bundles[0].forms.len(), 1);
}

#[test]
fn reuses_cached_upstream_responses_when_source_cache_is_enabled() {
    let server = spawn_http_server(routes_for_selected_import());
    let cache_dir = create_temp_dir("import-source-cache");
    let mut config = sample_config(server.base_url());
    config.pokemon = vec![String::from("bulbasaur")];
    config.moves = vec![String::from("tackle")];
    config.abilities = vec![String::from("overgrow")];
    config.items = vec![String::from("potion")];
    config.source_cache_dir = Some(cache_dir.clone());

    let first = import_pokeapi_snapshot(&config).unwrap();
    thread::sleep(Duration::from_millis(300));
    let second = import_pokeapi_snapshot(&config).unwrap();

    assert_eq!(first.meta.dataset_key, second.meta.dataset_key);
    assert_eq!(first.snapshot.pokemon.len(), second.snapshot.pokemon.len());
    assert!(!std::fs::read_dir(&cache_dir)
        .unwrap()
        .collect::<Vec<_>>()
        .is_empty());
}

#[test]
fn writes_imported_snapshot_directory() {
    let server = spawn_http_server(routes_for_selected_import());
    let mut config = sample_config(server.base_url());
    config.pokemon = vec![String::from("bulbasaur")];
    config.moves = vec![String::from("tackle")];
    config.abilities = vec![String::from("overgrow")];
    config.items = vec![String::from("potion")];
    let dir = create_temp_dir("import-selected-dir");

    let document = import_pokeapi_snapshot_to_dir(&config, &dir).unwrap();

    assert_eq!(document.snapshot.pokemon.len(), 1);
    assert!(dir.join("meta.json").exists());
    assert!(dir.join("pokemon.json").exists());
    assert!(dir.join("moves.json").exists());
    assert!(dir.join("abilities.json").exists());
    assert!(dir.join("items.json").exists());
    assert!(dir.join("learnsets.json").exists());
    assert!(dir.join("forms.json").exists());
    assert!(dir.join("type_chart.json").exists());
}

#[test]
fn writes_imported_snapshot_file() {
    let server = spawn_http_server(routes_for_selected_import());
    let mut config = sample_config(server.base_url());
    config.pokemon = vec![String::from("bulbasaur")];
    config.moves = vec![String::from("tackle")];
    config.abilities = vec![String::from("overgrow")];
    config.items = vec![String::from("potion")];
    let file = create_temp_dir("import-selected-file").join("snapshot.json");

    let document = import_pokeapi_snapshot_to_file(&config, &file).unwrap();
    let loaded = load_snapshot_file(&file).unwrap();

    assert_eq!(document.meta.dataset_key, loaded.meta.dataset_key);
    assert_eq!(loaded.snapshot.pokemon.len(), 1);
}

#[test]
fn writes_imported_generation_snapshot_directory() {
    let server = spawn_http_server(routes_for_generation_import());
    let config = sample_config(server.base_url());
    let dir = create_temp_dir("import-generation-dir");

    let document = import_pokeapi_generation_snapshot_to_dir(&config, &dir).unwrap();

    assert_eq!(document.snapshot.pokemon.len(), 1);
    assert!(dir.join("meta.json").exists());
    assert!(dir.join("type_chart.json").exists());
}

#[test]
fn writes_imported_generation_snapshot_file() {
    let server = spawn_http_server(routes_for_generation_import());
    let config = sample_config(server.base_url());
    let file = create_temp_dir("import-generation-file").join("snapshot.json");

    let document = import_pokeapi_generation_snapshot_to_file(&config, &file).unwrap();
    let loaded = load_snapshot_file(&file).unwrap();

    assert_eq!(document.meta.dataset_key, loaded.meta.dataset_key);
    assert_eq!(loaded.snapshot.items.len(), 1);
}

#[test]
fn imports_high_crit_rate_and_no_contact_flag() {
    let mut routes = routes_for_selected_import();
    routes.insert(
        String::from("/move/slash"),
        move_body_with_meta(163, "slash", "normal", 1, vec!["protect"]),
    );
    let server = spawn_http_server(routes);
    let mut config = sample_config(server.base_url());
    config.moves = vec![String::from("slash")];

    let document = import_pokeapi_snapshot(&config).unwrap();

    assert_eq!(document.snapshot.moves[0].crit_rate, 1);
    assert!(!document.snapshot.moves[0]
        .flags
        .contains(&String::from("contact")));
    assert!(document.snapshot.moves[0]
        .flags
        .contains(&String::from("protect")));
}

fn sample_config(base_url: String) -> PokeApiImportConfig {
    sample_config_for(
        base_url,
        Generation::Gen1,
        "red-blue",
        MechanicsFlavor::CartridgeAccurate,
    )
}

fn sample_config_for(
    base_url: String,
    generation: Generation,
    version_group: &str,
    mechanics_flavor: MechanicsFlavor,
) -> PokeApiImportConfig {
    let mut config = PokeApiImportConfig::new(generation, version_group, mechanics_flavor);
    config.base_url = base_url;
    config.fetched_at = String::from("2026-04-17T00:00:00Z");
    config
}

fn routes_for_selected_import() -> BTreeMap<String, String> {
    BTreeMap::from([
        (
            String::from("/pokemon/bulbasaur"),
            pokemon_body(1, "bulbasaur", 1, "grass", Some("poison")),
        ),
        (
            String::from("/pokemon-species/1"),
            species_body(1, "generation-i", Some(vec![("bulbasaur", true)])),
        ),
        (
            String::from("/move/tackle"),
            move_body(33, "tackle", "normal", Some(("red-blue", None, Some(35)))),
        ),
        (
            String::from("/ability/overgrow"),
            ability_body(65, "overgrow"),
        ),
        (String::from("/item/potion"), item_body(17, "potion", true)),
        (
            String::from("/pokemon-form/bulbasaur"),
            pokemon_form_body("bulbasaur", "default", true, false, false, "red-blue"),
        ),
        (String::from("/type/normal"), type_body(&[])),
        (String::from("/type/grass"), type_body(&[("poison", 50)])),
        (String::from("/type/poison"), type_body(&[("grass", 200)])),
        (
            String::from("/pokemon/1"),
            pokemon_body(1, "bulbasaur", 1, "grass", Some("poison")),
        ),
    ])
}

fn routes_for_generation_import() -> BTreeMap<String, String> {
    BTreeMap::from([
        (
            String::from("/generation/i"),
            generation_body(
                vec!["overgrow"],
                vec!["tackle"],
                vec!["bulbasaur"],
                vec!["normal", "grass"],
                vec!["red-blue"],
            ),
        ),
        (
            String::from("/pokemon-species/bulbasaur"),
            species_body(1, "generation-i", Some(vec![("bulbasaur", true)])),
        ),
        (
            String::from("/pokemon/bulbasaur"),
            pokemon_body(1, "bulbasaur", 1, "grass", None),
        ),
        (
            String::from("/move/tackle"),
            move_body(33, "tackle", "normal", Some(("red-blue", None, Some(35)))),
        ),
        (
            String::from("/ability/overgrow"),
            ability_body(65, "overgrow"),
        ),
        (
            String::from("/item?limit=100&offset=0"),
            item_page_body(None, vec!["potion"]),
        ),
        (String::from("/item/potion"), item_body(17, "potion", true)),
        (
            String::from("/pokemon-form/bulbasaur"),
            pokemon_form_body("bulbasaur", "default", true, false, false, "red-blue"),
        ),
        (String::from("/type/normal"), type_body(&[])),
        (String::from("/type/grass"), type_body(&[])),
    ])
}

fn routes_for_mega_selected_import() -> BTreeMap<String, String> {
    BTreeMap::from([
        (
            String::from("/pokemon/charizard"),
            pokemon_body_with_forms(
                6,
                "charizard",
                66,
                "fire",
                Some("flying"),
                vec!["charizard"],
                vec!["charizardite-x"],
                vec![("flamethrower", 53)],
                "x-y",
            ),
        ),
        (
            String::from("/pokemon-species/6"),
            species_body(
                6,
                "generation-i",
                Some(vec![("charizard", true), ("charizard-mega-x", false)]),
            ),
        ),
        (
            String::from("/pokemon/charizard-mega-x"),
            pokemon_body_with_forms(
                10034,
                "charizard-mega-x",
                170,
                "fire",
                Some("dragon"),
                vec!["charizard-mega-x"],
                vec![],
                vec![],
                "x-y",
            ),
        ),
        (
            String::from("/move/flamethrower"),
            move_body(53, "flamethrower", "fire", Some(("x-y", None, Some(90)))),
        ),
        (String::from("/ability/blaze"), ability_body(66, "blaze")),
        (
            String::from("/item/charizardite-x"),
            item_body_with_generation(660, "charizardite-x", "generation-vi", "x"),
        ),
        (
            String::from("/pokemon-form/charizard"),
            pokemon_form_body("charizard", "default", true, false, false, "red-blue"),
        ),
        (
            String::from("/pokemon-form/charizard-mega-x"),
            pokemon_form_body("charizard-mega-x", "mega-x", false, true, true, "x-y"),
        ),
        (
            String::from("/type/fire"),
            type_body(&[("grass", 200), ("water", 50)]),
        ),
        (String::from("/type/flying"), type_body(&[("grass", 200)])),
        (String::from("/type/dragon"), type_body(&[("dragon", 200)])),
    ])
}

fn routes_for_gmax_selected_import() -> BTreeMap<String, String> {
    BTreeMap::from([
        (
            String::from("/pokemon/meowth"),
            pokemon_body_with_forms(
                52,
                "meowth",
                53,
                "normal",
                None,
                vec!["meowth"],
                vec![],
                vec![("slash", 163)],
                "sword-shield",
            ),
        ),
        (
            String::from("/pokemon-species/52"),
            species_body(
                52,
                "generation-i",
                Some(vec![("meowth", true), ("meowth-gmax", false)]),
            ),
        ),
        (
            String::from("/pokemon/meowth-gmax"),
            pokemon_body_with_forms(
                10161,
                "meowth-gmax",
                127,
                "normal",
                None,
                vec!["meowth-gmax"],
                vec![],
                vec![],
                "sword-shield",
            ),
        ),
        (
            String::from("/move/slash"),
            move_body(
                163,
                "slash",
                "normal",
                Some(("sword-shield", None, Some(70))),
            ),
        ),
        (String::from("/ability/pickup"), ability_body(53, "pickup")),
        (
            String::from("/pokemon-form/meowth"),
            pokemon_form_body("meowth", "default", true, false, false, "red-blue"),
        ),
        (
            String::from("/pokemon-form/meowth-gmax"),
            pokemon_form_body("meowth-gmax", "gmax", false, true, false, "sword-shield"),
        ),
        (String::from("/type/normal"), type_body(&[])),
    ])
}

fn routes_for_oras_only_form_import() -> BTreeMap<String, String> {
    BTreeMap::from([
        (
            String::from("/pokemon/charizard"),
            pokemon_body_with_forms(
                6,
                "charizard",
                66,
                "fire",
                Some("flying"),
                vec!["charizard"],
                vec!["charizardite-x"],
                vec![("flamethrower", 53)],
                "x-y",
            ),
        ),
        (
            String::from("/pokemon-species/6"),
            species_body(
                6,
                "generation-i",
                Some(vec![("charizard", true), ("charizard-mega-x", false)]),
            ),
        ),
        (
            String::from("/pokemon/charizard-mega-x"),
            pokemon_body_with_forms(
                10034,
                "charizard-mega-x",
                170,
                "fire",
                Some("dragon"),
                vec!["charizard-mega-x"],
                vec![],
                vec![],
                "omega-ruby-alpha-sapphire",
            ),
        ),
        (
            String::from("/move/flamethrower"),
            move_body(53, "flamethrower", "fire", Some(("x-y", None, Some(90)))),
        ),
        (String::from("/ability/blaze"), ability_body(66, "blaze")),
        (
            String::from("/item/charizardite-x"),
            item_body_with_generation(
                660,
                "charizardite-x",
                "generation-vi",
                "omega-ruby-alpha-sapphire",
            ),
        ),
        (
            String::from("/pokemon-form/charizard"),
            pokemon_form_body("charizard", "default", true, false, false, "x-y"),
        ),
        (
            String::from("/pokemon-form/charizard-mega-x"),
            pokemon_form_body(
                "charizard-mega-x",
                "mega-x",
                false,
                true,
                true,
                "omega-ruby-alpha-sapphire",
            ),
        ),
        (
            String::from("/type/fire"),
            type_body(&[("grass", 200), ("water", 50)]),
        ),
        (String::from("/type/flying"), type_body(&[("grass", 200)])),
    ])
}

fn generation_body(
    abilities: Vec<&str>,
    moves: Vec<&str>,
    pokemon_species: Vec<&str>,
    types: Vec<&str>,
    version_groups: Vec<&str>,
) -> String {
    serde_json::json!({
        "abilities": named_resources(abilities),
        "moves": named_resources(moves),
        "pokemon_species": named_resources(pokemon_species),
        "types": named_resources(types),
        "version_groups": named_resources(version_groups),
    })
    .to_string()
}

fn named_resources(names: Vec<&str>) -> Vec<serde_json::Value> {
    names
        .into_iter()
        .map(|name| serde_json::json!({ "name": name }))
        .collect()
}

fn pokemon_body(
    id: u32,
    name: &str,
    ability_id: u32,
    primary_type: &str,
    secondary_type: Option<&str>,
) -> String {
    pokemon_body_with_forms(
        id,
        name,
        ability_id,
        primary_type,
        secondary_type,
        vec![name],
        vec!["potion"],
        vec![("tackle", 33)],
        "red-blue",
    )
}

fn pokemon_body_with_forms(
    id: u32,
    name: &str,
    ability_id: u32,
    primary_type: &str,
    secondary_type: Option<&str>,
    forms: Vec<&str>,
    held_items: Vec<&str>,
    moves: Vec<(&str, u32)>,
    version_group: &str,
) -> String {
    let mut types = vec![serde_json::json!({
        "slot": 1,
        "type": { "name": primary_type }
    })];
    if let Some(secondary_type) = secondary_type {
        types.push(serde_json::json!({
            "slot": 2,
            "type": { "name": secondary_type }
        }));
    }

    serde_json::json!({
        "id": id,
        "name": name,
        "abilities": [
            { "ability": { "url": format!("https://pokeapi.co/api/v2/ability/{ability_id}/") } }
        ],
        "held_items": held_items.into_iter().map(|item_name| serde_json::json!({
            "item": { "url": format!("https://pokeapi.co/api/v2/item/{}/", item_id(item_name)) },
            "version_details": [
                { "version": { "name": version_group } }
            ]
        })).collect::<Vec<_>>(),
        "moves": moves.into_iter().map(|(_move_name, move_id)| serde_json::json!({
            "move": { "url": format!("https://pokeapi.co/api/v2/move/{move_id}/") },
            "version_group_details": [
                {
                    "level_learned_at": 7,
                    "move_learn_method": { "name": "level-up" },
                    "version_group": { "name": version_group }
                }
            ]
        })).collect::<Vec<_>>(),
        "forms": forms.into_iter().map(|form_name| serde_json::json!({ "name": form_name })).collect::<Vec<_>>(),
        "types": types,
        "stats": [
            { "base_stat": 45, "stat": { "name": "hp" } },
            { "base_stat": 49, "stat": { "name": "attack" } },
            { "base_stat": 49, "stat": { "name": "defense" } },
            { "base_stat": 65, "stat": { "name": "special-attack" } },
            { "base_stat": 65, "stat": { "name": "special-defense" } },
            { "base_stat": 45, "stat": { "name": "speed" } }
        ]
    })
    .to_string()
}

fn species_body(id: u32, generation_name: &str, varieties: Option<Vec<(&str, bool)>>) -> String {
    let varieties = varieties.unwrap_or_default();
    serde_json::json!({
        "id": id,
        "generation": { "name": generation_name },
        "varieties": varieties.into_iter().map(|(name, is_default)| serde_json::json!({
            "is_default": is_default,
            "pokemon": { "name": name }
        })).collect::<Vec<_>>()
    })
    .to_string()
}

fn move_body(
    id: u32,
    name: &str,
    move_type: &str,
    past: Option<(&str, Option<&str>, Option<u16>)>,
) -> String {
    let past_values = past
        .map(|(version_group, past_type, power)| {
            vec![serde_json::json!({
                "accuracy": 95,
                "power": power,
                "type": past_type.map(|type_name| serde_json::json!({ "name": type_name })),
                "version_group": { "name": version_group }
            })]
        })
        .unwrap_or_default();

    serde_json::json!({
        "id": id,
        "name": name,
        "accuracy": 100,
        "power": 40,
        "pp": 35,
        "priority": 1,
        "target": { "name": "selected-pokemon" },
        "effect_entries": [
            {
                "short_effect": "Hits the target.",
                "language": { "name": "en" }
            }
        ],
        "type": { "name": move_type },
        "damage_class": { "name": "physical" },
        "past_values": past_values,
        "flags": [
            { "name": "contact" },
            { "name": "protect" }
        ],
        "meta": { "crit_rate": 0 }
    })
    .to_string()
}

fn move_body_with_meta(
    id: u32,
    name: &str,
    move_type: &str,
    crit_rate: u8,
    flags: Vec<&str>,
) -> String {
    serde_json::json!({
        "id": id,
        "name": name,
        "accuracy": 100,
        "power": 70,
        "pp": 20,
        "priority": 0,
        "target": { "name": "selected-pokemon" },
        "effect_entries": [],
        "type": { "name": move_type },
        "damage_class": { "name": "physical" },
        "past_values": [],
        "flags": flags.into_iter().map(|f| serde_json::json!({ "name": f })).collect::<Vec<_>>(),
        "meta": { "crit_rate": crit_rate }
    })
    .to_string()
}

fn ability_body(id: u32, name: &str) -> String {
    serde_json::json!({
        "id": id,
        "name": name,
        "is_main_series": true,
        "effect_entries": [
            {
                "short_effect": "Boosts grass moves.",
                "language": { "name": "en" }
            }
        ],
        "pokemon": [
            { "pokemon": { "url": "https://pokeapi.co/api/v2/pokemon/1/" } }
        ]
    })
    .to_string()
}

fn item_page_body(next: Option<&str>, names: Vec<&str>) -> String {
    serde_json::json!({
        "next": next,
        "results": named_resources(names)
    })
    .to_string()
}

fn item_body(id: u32, name: &str, in_generation: bool) -> String {
    let generation = if in_generation {
        "generation-i"
    } else {
        "generation-ii"
    };
    item_body_with_generation(id, name, generation, "red-blue")
}

fn item_body_with_generation(
    id: u32,
    name: &str,
    generation_name: &str,
    version_name: &str,
) -> String {
    let generations = vec![serde_json::json!({ "generation": { "name": generation_name } })];

    serde_json::json!({
        "id": id,
        "name": name,
        "cost": 300,
        "fling_power": serde_json::Value::Null,
        "category": { "name": "medicine" },
        "game_indices": generations,
        "held_by_pokemon": [
            {
                "pokemon": { "url": "https://pokeapi.co/api/v2/pokemon/1/" },
                "version_details": [
                    { "version": { "name": version_name } }
                ]
            }
        ]
    })
    .to_string()
}

fn pokemon_form_body(
    name: &str,
    form_name: &str,
    is_default: bool,
    is_battle_only: bool,
    is_mega: bool,
    version_group: &str,
) -> String {
    serde_json::json!({
        "name": name,
        "form_name": form_name,
        "is_default": is_default,
        "is_battle_only": is_battle_only,
        "is_mega": is_mega,
        "version_group": { "name": version_group }
    })
    .to_string()
}

fn item_id(name: &str) -> u32 {
    match name {
        "potion" => 17,
        "charizardite-x" => 660,
        _ => 999_999,
    }
}

fn type_body(modifiers: &[(&str, u16)]) -> String {
    let mut no_damage_to = Vec::new();
    let mut half_damage_to = Vec::new();
    let mut double_damage_to = Vec::new();
    for (name, modifier) in modifiers {
        match modifier {
            0 => no_damage_to.push(serde_json::json!({ "name": name })),
            50 => half_damage_to.push(serde_json::json!({ "name": name })),
            200 => double_damage_to.push(serde_json::json!({ "name": name })),
            _ => {}
        }
    }
    serde_json::json!({
        "damage_relations": {
            "no_damage_to": no_damage_to,
            "half_damage_to": half_damage_to,
            "double_damage_to": double_damage_to
        }
    })
    .to_string()
}

fn create_temp_dir(prefix: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "rustpoke-{prefix}-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&path).unwrap();
    path
}

struct TestHttpServer {
    base_url: String,
    _join: thread::JoinHandle<()>,
}

impl TestHttpServer {
    fn base_url(&self) -> String {
        self.base_url.clone()
    }
}

fn spawn_http_server(routes: BTreeMap<String, String>) -> TestHttpServer {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();

    let join = thread::spawn(move || {
        let mut idle_polls = 0;
        while idle_polls < 10 {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    idle_polls = 0;
                    let mut buffer = [0_u8; 4096];
                    let bytes_read = stream.read(&mut buffer).unwrap_or(0);
                    let request = String::from_utf8_lossy(&buffer[..bytes_read]);
                    let path = request
                        .lines()
                        .next()
                        .and_then(|line| line.split_whitespace().nth(1))
                        .unwrap_or("/");

                    if let Some(body) = routes.get(path) {
                        let response = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                            body.len(),
                            body
                        );
                        let _ = stream.write_all(response.as_bytes());
                    } else {
                        let body = format!("missing route for {path}");
                        let response = format!(
                            "HTTP/1.1 404 Not Found\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                            body.len(),
                            body
                        );
                        let _ = stream.write_all(response.as_bytes());
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    idle_polls += 1;
                    thread::sleep(Duration::from_millis(20));
                }
                Err(_) => break,
            }
        }
    });

    TestHttpServer {
        base_url: format!("http://{}", addr),
        _join: join,
    }
}
