#![allow(dead_code)]

use std::path::PathBuf;
use std::process::{Command, Stdio};

use rp_battle::{DamageRange, StatLine, StatStages};
use rp_pokemon::{load_snapshot_file, DexSnapshot};
use serde::Serialize;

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
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("smogon")
        .join("calc_damage.js");
    let input = serde_json::to_vec(request).expect("smogon request should serialize");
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
    pub terrain: String,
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
