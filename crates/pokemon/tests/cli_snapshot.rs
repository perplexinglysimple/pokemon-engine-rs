use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rp_pokemon::{load_snapshot_dir, load_snapshot_file};

#[test]
fn cli_writes_selected_snapshot_file() {
    let server = spawn_http_server(routes_for_selected_import());
    let output = create_temp_path("cli-selected").join("snapshot.json");

    let status = Command::new(env!("CARGO_BIN_EXE_rp-pokemon-snapshot"))
        .args([
            "--base-url",
            &server.base_url,
            "--generation",
            "gen1",
            "--version-group",
            "red-blue",
            "--mechanics-flavor",
            "cartridge-accurate",
            "--fetched-at",
            "2026-04-17T00:00:00Z",
            "--pokemon",
            "bulbasaur",
            "--move",
            "tackle",
            "--ability",
            "overgrow",
            "--item",
            "potion",
            "--output-file",
            output.to_str().unwrap(),
        ])
        .status()
        .unwrap();

    assert!(status.success());
    let document = load_snapshot_file(&output).unwrap();
    assert_eq!(document.meta.dataset_key, "gen1-red-blue");
    assert_eq!(document.snapshot.pokemon.len(), 1);
    assert_eq!(document.snapshot.moves[0].priority, 1);
    assert_eq!(document.snapshot.moves[0].target_key, "selected-pokemon");
    assert_eq!(
        document.snapshot.moves[0].short_effect.as_deref(),
        Some("Hits the target.")
    );
}

#[test]
fn cli_writes_generation_snapshot_directory() {
    let server = spawn_http_server(routes_for_generation_import());
    let output = create_temp_path("cli-generation");

    let status = Command::new(env!("CARGO_BIN_EXE_rp-pokemon-snapshot"))
        .args([
            "--base-url",
            &server.base_url,
            "--generation",
            "gen1",
            "--version-group",
            "red-blue",
            "--mechanics-flavor",
            "cartridge-accurate",
            "--fetched-at",
            "2026-04-17T00:00:00Z",
            "--full-generation",
            "--output-dir",
            output.to_str().unwrap(),
        ])
        .status()
        .unwrap();

    assert!(status.success());
    let document = load_snapshot_dir(&output).unwrap();
    assert_eq!(document.meta.dataset_key, "gen1-red-blue");
    assert_eq!(document.snapshot.moves.len(), 1);
    assert_eq!(document.snapshot.moves[0].priority, 1);
    assert_eq!(document.snapshot.moves[0].target_key, "selected-pokemon");
    assert_eq!(
        document.snapshot.moves[0].short_effect.as_deref(),
        Some("Hits the target.")
    );
}

fn routes_for_selected_import() -> BTreeMap<String, String> {
    BTreeMap::from([
        (
            String::from("/pokemon/bulbasaur"),
            pokemon_body(1, "bulbasaur", "grass", Some("poison")),
        ),
        (
            String::from("/pokemon-species/1"),
            species_body(1, "generation-i", vec![("bulbasaur", true)]),
        ),
        (
            String::from("/move/tackle"),
            move_body(33, "tackle", "normal", "red-blue", 35),
        ),
        (
            String::from("/ability/overgrow"),
            ability_body(65, "overgrow"),
        ),
        (
            String::from("/item/potion"),
            item_body(17, "potion", "generation-i"),
        ),
        (
            String::from("/pokemon-form/bulbasaur"),
            pokemon_form_body("bulbasaur", "default", true, false, false, "red-blue"),
        ),
        (String::from("/type/normal"), type_body(&[])),
        (String::from("/type/grass"), type_body(&[("poison", 50)])),
        (String::from("/type/poison"), type_body(&[("grass", 200)])),
    ])
}

fn routes_for_generation_import() -> BTreeMap<String, String> {
    BTreeMap::from([
        (
            String::from("/generation/i"),
            serde_json::json!({
                "abilities": [{ "name": "overgrow" }],
                "moves": [{ "name": "tackle" }],
                "pokemon_species": [{ "name": "bulbasaur" }],
                "types": [{ "name": "normal" }, { "name": "grass" }],
                "version_groups": [{ "name": "red-blue" }]
            })
            .to_string(),
        ),
        (
            String::from("/pokemon-species/bulbasaur"),
            species_body(1, "generation-i", vec![("bulbasaur", true)]),
        ),
        (
            String::from("/pokemon/bulbasaur"),
            pokemon_body(1, "bulbasaur", "grass", None),
        ),
        (
            String::from("/move/tackle"),
            move_body(33, "tackle", "normal", "red-blue", 35),
        ),
        (
            String::from("/ability/overgrow"),
            ability_body(65, "overgrow"),
        ),
        (
            String::from("/item?limit=100&offset=0"),
            serde_json::json!({
                "next": null,
                "results": [{ "name": "potion" }]
            })
            .to_string(),
        ),
        (
            String::from("/item/potion"),
            item_body(17, "potion", "generation-i"),
        ),
        (
            String::from("/pokemon-form/bulbasaur"),
            pokemon_form_body("bulbasaur", "default", true, false, false, "red-blue"),
        ),
        (String::from("/type/normal"), type_body(&[])),
        (String::from("/type/grass"), type_body(&[])),
    ])
}

fn pokemon_body(id: u32, name: &str, primary_type: &str, secondary_type: Option<&str>) -> String {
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
        "abilities": [{ "ability": { "url": "https://pokeapi.co/api/v2/ability/65/" } }],
        "held_items": [{
            "item": { "url": "https://pokeapi.co/api/v2/item/17/" },
            "version_details": [{ "version": { "name": "red-blue" } }]
        }],
        "moves": [{
            "move": { "url": "https://pokeapi.co/api/v2/move/33/" },
            "version_group_details": [{
                "level_learned_at": 7,
                "move_learn_method": { "name": "level-up" },
                "version_group": { "name": "red-blue" }
            }]
        }],
        "forms": [{ "name": name }],
        "types": types
    })
    .to_string()
}

fn species_body(id: u32, generation_name: &str, varieties: Vec<(&str, bool)>) -> String {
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

fn move_body(id: u32, name: &str, move_type: &str, version_group: &str, power: u16) -> String {
    serde_json::json!({
        "id": id,
        "name": name,
        "accuracy": 100,
        "power": 40,
        "priority": 1,
        "target": { "name": "selected-pokemon" },
        "effect_entries": [{
            "short_effect": "Hits the target.",
            "language": { "name": "en" }
        }],
        "type": { "name": move_type },
        "damage_class": { "name": "physical" },
        "past_values": [{
            "accuracy": 95,
            "power": power,
            "type": null,
            "version_group": { "name": version_group }
        }]
    })
    .to_string()
}

fn ability_body(id: u32, name: &str) -> String {
    serde_json::json!({
        "id": id,
        "name": name,
        "is_main_series": true,
        "effect_entries": [{
            "short_effect": "Boosts grass moves.",
            "language": { "name": "en" }
        }],
        "pokemon": [{ "pokemon": { "url": "https://pokeapi.co/api/v2/pokemon/1/" } }]
    })
    .to_string()
}

fn item_body(id: u32, name: &str, generation_name: &str) -> String {
    serde_json::json!({
        "id": id,
        "name": name,
        "cost": 300,
        "fling_power": null,
        "category": { "name": "medicine" },
        "game_indices": [{ "generation": { "name": generation_name } }],
        "held_by_pokemon": [{
            "pokemon": { "url": "https://pokeapi.co/api/v2/pokemon/1/" },
            "version_details": [{ "version": { "name": "red-blue" } }]
        }]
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

fn create_temp_path(prefix: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "rustpoke-{prefix}-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}

fn spawn_http_server(routes: BTreeMap<String, String>) -> TestHttpServer {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let address = listener.local_addr().unwrap();

    let handle = thread::spawn(move || {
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
        base_url: format!("http://{}", address),
        _handle: handle,
    }
}

struct TestHttpServer {
    base_url: String,
    _handle: thread::JoinHandle<()>,
}
