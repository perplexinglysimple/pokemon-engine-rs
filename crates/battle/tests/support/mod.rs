#![allow(dead_code)]

use std::env;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};

use rp_battle::{DamageRange, StatLine, StatStages};
use rp_pokemon::{load_snapshot_file, DexSnapshot};
use serde::{Deserialize, Serialize};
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

pub fn showdown_available() -> bool {
    showdown_command().is_some()
}

pub fn run_showdown_battle(request: &ShowdownBattleRequest) -> Option<ShowdownBattleResult> {
    let command = showdown_command()?;
    let mut process = Command::new(&command.program);
    process
        .args(&command.args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(current_dir) = &command.current_dir {
        process.current_dir(current_dir);
    }

    let mut child = process.spawn().expect("showdown harness should start");
    let mut stdin = child.stdin.take().expect("showdown stdin should exist");
    let stdout = child.stdout.take().expect("showdown stdout should exist");
    let mut stdout = BufReader::new(stdout);

    write_showdown_command(
        &mut stdin,
        &format!(
            ">start {}",
            serde_json::to_string(&ShowdownStartOptions {
                formatid: request.formatid.clone(),
                seed: request.seed,
            })
            .expect("showdown start options should serialize")
        ),
    );
    write_showdown_command(
        &mut stdin,
        &format!(
            ">player p1 {}",
            serde_json::to_string(&request.p1).expect("showdown player 1 should serialize")
        ),
    );
    write_showdown_command(
        &mut stdin,
        &format!(
            ">player p2 {}",
            serde_json::to_string(&request.p2).expect("showdown player 2 should serialize")
        ),
    );

    let mut result = ShowdownBattleResult {
        public_lines: Vec::new(),
        secret_lines: [Vec::new(), Vec::new()],
        raw_messages: Vec::new(),
        end_logdata: None,
    };
    let mut awaiting_request = [false, false];
    let mut turn_index = 0usize;

    while let Some(message) =
        read_showdown_message(&mut stdout).expect("showdown harness should read stdout")
    {
        result.raw_messages.push(message.clone());

        if let Some(body) = message.strip_prefix("update\n") {
            collect_update_lines(body, &mut result);
            if should_stop_showdown_battle(&result.public_lines, request.stop_after_turn) {
                terminate_showdown_process(child);
                return Some(result);
            }
            continue;
        }

        if let Some(body) = message.strip_prefix("sideupdate\n") {
            let mut sections = body.splitn(3, '\n');
            let player = sections.next().unwrap_or_default();
            let payload = sections.next().unwrap_or_default();

            if let Some(player_index) = showdown_player_index(player) {
                for line in payload.lines() {
                    if line.is_empty() {
                        continue;
                    }
                    result.secret_lines[player_index].push(line.to_string());
                    if line.starts_with("|request|") {
                        awaiting_request[player_index] = true;
                    }
                }
            }

            if awaiting_request == [true, true] && turn_index < request.turns.len() {
                let turn = &request.turns[turn_index];
                write_showdown_command(&mut stdin, &format!(">p1 {}", turn.p1));
                write_showdown_command(&mut stdin, &format!(">p2 {}", turn.p2));
                awaiting_request = [false, false];
                turn_index += 1;
            }
            continue;
        }

        if let Some(body) = message.strip_prefix("end\n") {
            result.end_logdata = serde_json::from_str(body).ok();
            terminate_showdown_process(child);
            return Some(result);
        }
    }

    terminate_showdown_process(child);
    Some(result)
}

fn collect_update_lines(body: &str, result: &mut ShowdownBattleResult) {
    let lines: Vec<&str> = body.lines().filter(|line| !line.is_empty()).collect();
    let mut index = 0usize;
    while index < lines.len() {
        let line = lines[index];
        if let Some(player) = line.strip_prefix("|split|") {
            let player_index =
                showdown_player_index(player).expect("split player should be p1 or p2");
            let secret = lines
                .get(index + 1)
                .expect("split line should include a secret payload");
            let public = lines
                .get(index + 2)
                .expect("split line should include a public payload");
            result.secret_lines[player_index].push((*secret).to_string());
            result.public_lines.push((*public).to_string());
            index += 3;
            continue;
        }

        result.public_lines.push(line.to_string());
        index += 1;
    }
}

fn should_stop_showdown_battle(public_lines: &[String], stop_after_turn: Option<u16>) -> bool {
    let Some(stop_after_turn) = stop_after_turn else {
        return false;
    };

    let next_turn_marker = format!("|turn|{}", stop_after_turn + 1);
    public_lines
        .iter()
        .any(|line| line == &next_turn_marker || line.starts_with("|win|") || line == "|tie")
}

fn write_showdown_command(stdin: &mut ChildStdin, line: &str) {
    stdin
        .write_all(line.as_bytes())
        .and_then(|_| stdin.write_all(b"\n"))
        .and_then(|_| stdin.flush())
        .expect("showdown stdin write should succeed");
}

fn read_showdown_message(reader: &mut dyn BufRead) -> std::io::Result<Option<String>> {
    let mut message = String::new();

    loop {
        let mut line = String::new();
        let read = reader.read_line(&mut line)?;
        if read == 0 {
            if message.is_empty() {
                return Ok(None);
            }
            break;
        }

        if line == "\n" {
            if message.is_empty() {
                continue;
            }
            break;
        }

        message.push_str(&line);
    }

    while message.ends_with('\n') {
        message.pop();
    }

    Ok(Some(message))
}

fn terminate_showdown_process(mut child: Child) {
    let _ = child.kill();
    let _ = child.wait();
}

fn showdown_player_index(player: &str) -> Option<usize> {
    match player {
        "p1" => Some(0),
        "p2" => Some(1),
        _ => None,
    }
}

fn showdown_command() -> Option<ShowdownCommand> {
    if let Ok(program) = env::var("RP_SHOWDOWN_BIN") {
        return Some(ShowdownCommand {
            program,
            args: vec![String::from("simulate-battle")],
            current_dir: None,
        });
    }

    let repo = env::var("RP_SHOWDOWN_REPO").ok()?;
    let current_dir = PathBuf::from(&repo);
    let program = current_dir.join("pokemon-showdown");
    Some(ShowdownCommand {
        program: program.to_string_lossy().into_owned(),
        args: vec![String::from("simulate-battle")],
        current_dir: Some(current_dir),
    })
}

#[derive(Debug, Clone)]
struct ShowdownCommand {
    program: String,
    args: Vec<String>,
    current_dir: Option<PathBuf>,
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

#[derive(Debug, Clone, Serialize)]
pub struct ShowdownBattleRequest {
    pub formatid: String,
    pub seed: [u32; 4],
    pub p1: ShowdownPlayerOptions,
    pub p2: ShowdownPlayerOptions,
    pub turns: Vec<ShowdownTurnChoice>,
    pub stop_after_turn: Option<u16>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ShowdownPlayerOptions {
    pub name: String,
    pub team: Vec<ShowdownPokemonSet>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ShowdownPokemonSet {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub species: String,
    pub ability: String,
    pub moves: Vec<String>,
    pub level: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nature: Option<String>,
    pub evs: ShowdownStats,
    pub ivs: ShowdownStats,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct ShowdownStats {
    pub hp: u16,
    pub atk: u16,
    pub def: u16,
    pub spa: u16,
    pub spd: u16,
    pub spe: u16,
}

impl ShowdownStats {
    pub const fn new(hp: u16, atk: u16, def: u16, spa: u16, spd: u16, spe: u16) -> Self {
        Self {
            hp,
            atk,
            def,
            spa,
            spd,
            spe,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ShowdownTurnChoice {
    pub p1: String,
    pub p2: String,
}

#[derive(Debug, Clone)]
pub struct ShowdownBattleResult {
    pub public_lines: Vec<String>,
    pub secret_lines: [Vec<String>; 2],
    pub raw_messages: Vec<String>,
    pub end_logdata: Option<Value>,
}

#[derive(Debug, Clone, Serialize)]
struct ShowdownStartOptions {
    formatid: String,
    seed: [u32; 4],
}

#[derive(Debug, Clone, Deserialize)]
pub struct ShowdownHpEvent {
    pub pokemon: String,
    pub current_hp: u16,
    pub max_hp: u16,
}

pub fn showdown_hp_event(lines: &[String], pokemon: &str) -> Option<ShowdownHpEvent> {
    lines.iter().filter_map(|line| parse_hp_event(line)).find(|event| {
        event.pokemon == pokemon
    })
}

fn parse_hp_event(line: &str) -> Option<ShowdownHpEvent> {
    let mut parts = line.split('|');
    let _ = parts.next()?;
    let kind = parts.next()?;
    if kind != "switch" && kind != "-damage" && kind != "-heal" {
        return None;
    }

    let pokemon = parts.next()?.to_string();
    if kind == "switch" {
        let _details = parts.next()?;
    }
    let hp_status = parts.next()?;
    let hp = hp_status.split(' ').next()?;
    let (current_hp, max_hp) = hp.split_once('/')?;
    Some(ShowdownHpEvent {
        pokemon,
        current_hp: current_hp.parse().ok()?,
        max_hp: max_hp.parse().ok()?,
    })
}
