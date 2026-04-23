#![allow(dead_code)]

use std::path::PathBuf;
use std::process::{Command, Stdio};

use rp_battle::{DamageRange, StatLine, StatStages};
use rp_pokemon::{load_snapshot_file, DexSnapshot};
use serde::Serialize;
use serde_json::Value;

pub fn load_battle_fixture() -> DexSnapshot {
    load_snapshot_file(fixture_path("battle_snapshot.json"))
        .expect("battle fixture should load")
        .snapshot
}

pub fn load_battle_gen4_fixture() -> DexSnapshot {
    load_snapshot_file(fixture_path("battle_gen4_snapshot.json"))
        .expect("battle gen4 fixture should load")
        .snapshot
}

pub fn smogon_damage_range(request: &SmogonCalcRequest) -> DamageRange {
    run_smogon_request(serde_json::to_vec(request).expect("smogon request should serialize"))
}

pub fn smogon_critical_hit_damage_range(request: &SmogonCalcRequest) -> DamageRange {
    let mut value = serde_json::to_value(request).expect("smogon request should serialize");
    value
        .get_mut("move_data")
        .and_then(Value::as_object_mut)
        .expect("smogon request move_data should be an object")
        .insert(String::from("is_crit"), Value::Bool(true));
    run_smogon_request(serde_json::to_vec(&value).expect("smogon request should serialize"))
}

fn run_smogon_request(input: Vec<u8>) -> DamageRange {
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("smogon")
        .join("calc_damage.js");
    let output = Command::new("node")
        .arg(script)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write;

            child
                .stdin
                .as_mut()
                .expect("child stdin should exist")
                .write_all(&input)?;
            child.wait_with_output()
        })
        .expect("smogon harness should run");

    if !output.status.success() {
        panic!(
            "smogon harness failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    serde_json::from_slice::<SmogonCalcResponse>(&output.stdout)
        .expect("smogon response should parse")
        .range()
}

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

#[derive(Debug, Clone, Serialize)]
pub struct SmogonCalcRequest {
    pub generation: u8,
    pub attacker: SmogonPokemon,
    pub defender: SmogonPokemon,
    pub move_data: SmogonMove,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<SmogonField>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SmogonPokemon {
    pub name: String,
    pub level: u8,
    pub ivs: StatLine,
    pub evs: StatLine,
    pub boosts: StatStages,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_hp: Option<u16>,
    pub item: Option<String>,
    pub ability: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SmogonMove {
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SmogonField {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terrain: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weather: Option<String>,
}

#[derive(Debug, Clone, serde::Deserialize)]
struct SmogonCalcResponse {
    min: u16,
    max: u16,
}

impl SmogonCalcResponse {
    fn range(self) -> DamageRange {
        DamageRange {
            min: self.min,
            max: self.max,
        }
    }
}
