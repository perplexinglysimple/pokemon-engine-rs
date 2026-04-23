# rustpoke

Multi-crate Rust workspace for a multi-generation Pokemon battle simulator.

The codebase is split so reference data, shared identifiers, and battle logic can evolve independently:

- `rp-core` owns IDs, generations, mechanics flavor, and supported version-group validation.
- `rp-pokemon` owns normalized reference data, snapshot loading/saving, and PokeAPI import/snapshot generation.
- `rp-battle` owns battle-state and mechanics scaffolding, plus the reduced proof-friendly model for later Verus work.

## Current state

`rp-pokemon` supports:

- normalized JSON snapshots as a single file or directory layout
- loading snapshots from disk
- refreshing snapshots from remote JSON over HTTP
- importing selected resources from PokeAPI into the normalized schema
- crawling a full generation from PokeAPI into the normalized schema
- form metadata for Mega Evolution and Gigantamax
- version-group validation and version-group-aware form availability
- optional retry/backoff and raw-response source caching during imports
- a CLI for snapshot generation

`rp-battle` has a working singles battle engine. It supports:

- full `BattleState` with per-side teams, brought lists, field slots, and turn counter
- `BattlePokemon` carrying HP, stats, IVs, EVs, moves, ability, item, status, and volatile conditions
- speed-based move ordering with priority tiers; switches resolve before moves; deterministic tie-breaking
- turn resolution producing a typed `BattleTurnEvent` stream: moves used, misses, no-effect, switches, faints, heals, stat changes, status applied, protect, weather damage, status residual damage
- generation-aware damage formula (Gen1/2, Gen3, Gen4, Gen5+) with physical/special split (type-based Gen1–3, move-based Gen4+)
- STAB, type-chart matchups, burn penalty, stat stages applied to offense and defense
- weather modifiers (Rain, Harsh Sunlight, Sandstorm) and terrain modifiers (Electric, Grassy, Misty, Psychic) on damage
- Weather Ball type change; Solar Beam/Solar Blade power reduction; Thunder/Hurricane accuracy overrides; Blizzard always-hit in hail
- sandstorm SpDef boost for Rock types (Gen4+)
- ability modifiers: Adaptability, Blaze, Defeatist, Filter, Flash Fire, Fur Coat, Guts, Huge Power, Ice Scales, Levitate, Marvel Scale, Multiscale, Overgrow, Pure Power, Swarm, Technician, Thick Fat, Tinted Lens, Torrent, Toxic Boost, Volt Absorb, Water Absorb
- item modifiers: Assault Vest, Choice Band, Choice Specs, Expert Belt, Life Orb
- status condition application (Burn, Freeze, Paralysis, Poison, Toxic, Sleep) and residual damage (burn, poison, toxic escalating counter)
- Rest (full heal + 2-turn sleep), recovery fraction moves (Recover, Moonlight/Morning Sun/Synthesis with weather variants), Protect, stat-stage moves
- weather-setting and terrain-setting moves via short-effect text
- legal action enumeration (`legal_actions`, `legal_action_sets`) filtering fainted and already-on-field targets
- `validate_move_against_reference` for differential testing against an external `ReferenceEngine`
- smogon-calc integration test fixture for damage parity checks

Current focus in `rp-battle`:

- the public `BattleState` API is now split across focused `state/actions.rs` and `state/turn.rs` modules
- singles parity coverage is expanding around remaining turn-resolution gaps and differential checks against `smogon-calc`
- the next slices are the battle-parity and search-interface gaps listed below

Still missing at a high level: selecting a single random damage roll from the range (currently the engine applies max roll), forced switch after KO, PP tracking/Struggle, search-oriented APIs on `BattleState`, wider reference validation for full turn parity, and doubles mechanics beyond structural slot support.

## Battle parity roadmap

`rp-battle` should grow by landing small, reference-checked parity slices instead of trying to jump straight to a full engine.

Current sequencing:

1. ~~Singles turn order parity~~ ✓
   - ~~speed-based move ordering for currently supported damaging moves~~
   - ~~deterministic tie handling until explicit RNG/tie policy is modeled~~
   - ~~keep switches resolving before move execution~~
2. ~~Singles hit-flow parity~~ ✓
   - ~~type immunity short-circuiting~~
   - ~~accuracy/evasion handling in turn resolution~~
   - ~~explicit miss events and no-damage outcomes~~
3. Singles damage-flow parity (mostly done)
   - critical hits — **not yet**
   - random damage roll selection (currently always uses max roll) — **not yet**
   - ~~generation-specific modifiers where current stub logic is incomplete~~
4. Singles post-move parity (mostly done)
   - ~~faint sequencing~~
   - ~~end-of-turn and residual effect hooks (weather damage, burn/poison/toxic residual)~~
   - forced switch after KO — **not yet**
5. ~~Action-generation parity~~ ✓
   - ~~enumerate legal moves and switches from a live `BattleState`~~
   - ~~prevent illegal selections from being offered, not just rejected~~
6. Status condition turn effects
   - ~~sleep and freeze blocking move execution~~
   - ~~sleep countdown/wake-up and freeze thaw handling~~
   - ~~paralysis 25% chance to skip turn~~
   - PP tracking on `BattlePokemon`; Struggle when all moves are out of PP — **not yet**
7. Search interface
   - `Clone` on `BattleState<M>` (needed to fork state at each search node) — **not yet**
   - `is_over() -> bool` and `winner() -> Option<Side>` (needed to detect terminal states) — **not yet**
   - non-mutating `simulate_turn` that returns a new state rather than mutating in place — **not yet**
   - state evaluation heuristic (HP fraction, type matchup, speed tier) as a hook for non-terminal scoring — **not yet**
8. Generation expansion
   - make mechanics differences explicit per generation/version-group (in progress — physical/special split, damage rolls, terrain generation gating done)
   - widen validated singles support before attempting doubles

Execution rules for this roadmap:

- each parity slice should start with fixture-backed or differential tests
- engine changes should be the minimum needed to satisfy those tests
- `rp-pokemon` remains immutable legality/reference data; live battle rules stay in `rp-battle`

## Repository layout

### Top level

- `crates/`: all Rust crates in the workspace
- `.github/workflows/`: CI jobs for tests and coverage
- `Agents.md`: local agent guidance used while editing this repo
- `lcov.info`: generated LCOV coverage output when coverage is run locally

### `crates/core`

- [crates/core/src/ids.rs](/home/george/repos/rustpoke/crates/core/src/ids.rs): typed newtype IDs for Pokemon, species, moves, abilities, and items
- [crates/core/src/mechanics.rs](/home/george/repos/rustpoke/crates/core/src/mechanics.rs): `Generation`, `MechanicsFlavor`, `VersionGroup`, and the supported version-group catalog/validation rules
- [crates/core/src/lib.rs](/home/george/repos/rustpoke/crates/core/src/lib.rs): re-exports for the crate’s public API

### `crates/pokemon`

- [crates/pokemon/src/dex.rs](/home/george/repos/rustpoke/crates/pokemon/src/dex.rs): normalized immutable reference-data structs such as `PokemonData`, `MoveData`, `ItemData`, `LearnsetEntry`, `PokemonFormData`, and the static type chart
- [crates/pokemon/src/snapshot.rs](/home/george/repos/rustpoke/crates/pokemon/src/snapshot.rs): top-level snapshot metadata and aggregate snapshot container types
- [crates/pokemon/src/loader.rs](/home/george/repos/rustpoke/crates/pokemon/src/loader.rs): snapshot file/directory loading, remote refresh, saving, sorting, and validation
- [crates/pokemon/src/importer.rs](/home/george/repos/rustpoke/crates/pokemon/src/importer.rs): public importer API and importer configuration
- [crates/pokemon/src/importer/api.rs](/home/george/repos/rustpoke/crates/pokemon/src/importer/api.rs): PokeAPI wire structs plus transport helpers, retries, and optional source-cache reads/writes
- [crates/pokemon/src/importer/normalize.rs](/home/george/repos/rustpoke/crates/pokemon/src/importer/normalize.rs): normalization logic from PokeAPI responses into the local snapshot schema
- [crates/pokemon/src/importer/tests.rs](/home/george/repos/rustpoke/crates/pokemon/src/importer/tests.rs): importer unit tests with mocked HTTP responses
- [crates/pokemon/src/bin/rp-pokemon-snapshot.rs](/home/george/repos/rustpoke/crates/pokemon/src/bin/rp-pokemon-snapshot.rs): CLI binary for generating snapshots
- [crates/pokemon/tests/json_loader.rs](/home/george/repos/rustpoke/crates/pokemon/tests/json_loader.rs): fixture-backed integration tests for snapshot loading
- [crates/pokemon/tests/cli_snapshot.rs](/home/george/repos/rustpoke/crates/pokemon/tests/cli_snapshot.rs): integration tests for the snapshot-generation CLI
- [crates/pokemon/tests/pokeapi_live.rs](/home/george/repos/rustpoke/crates/pokemon/tests/pokeapi_live.rs): ignored live-network test against real PokeAPI
- `crates/pokemon/tests/fixtures/`: checked-in example snapshots used by loader tests

### `crates/battle`

- [crates/battle/src/mechanics.rs](/home/george/repos/rustpoke/crates/battle/src/mechanics.rs): `BattleMechanics` trait, `StubMechanics`, and the full generation-aware damage/accuracy calculation (`basic_move_outcome`)
- [crates/battle/src/state/types.rs](/home/george/repos/rustpoke/crates/battle/src/state/types.rs): all battle-state types — `BattleState`, `BattlePokemon`, `BattleTeam`, `BattleSide`, slot types, `StatLine`, `StatStages`, `StatusCondition`, `VolatileCondition`, `Weather`, `Terrain`, `BattleAction`, `BattleTurnEvent`, `ResolvedTurn`
- [crates/battle/src/state/methods.rs](/home/george/repos/rustpoke/crates/battle/src/state/methods.rs): core `BattleState` construction/access helpers plus `validate_move_against_reference`
- [crates/battle/src/state/actions.rs](/home/george/repos/rustpoke/crates/battle/src/state/actions.rs): legal action enumeration for singles/doubles slot layouts
- [crates/battle/src/state/turn.rs](/home/george/repos/rustpoke/crates/battle/src/state/turn.rs): turn resolution, move ordering, residual effects, weather/terrain countdowns, and move-side-effect handling
- [crates/battle/src/state/errors.rs](/home/george/repos/rustpoke/crates/battle/src/state/errors.rs): `BattleStateError` variants
- [crates/battle/src/state/validation.rs](/home/george/repos/rustpoke/crates/battle/src/state/validation.rs): side-setup normalization and pre-construction validation helpers
- [crates/battle/src/reference.rs](/home/george/repos/rustpoke/crates/battle/src/reference.rs): `ReferenceCase`, `ReferenceEngine`, and `ReferenceMoveValidation` interfaces for differential testing
- [crates/battle/tests/reference_contract.rs](/home/george/repos/rustpoke/crates/battle/tests/reference_contract.rs): tests around reference-case version-group wiring
- [crates/battle/tests/state_validation.rs](/home/george/repos/rustpoke/crates/battle/tests/state_validation.rs): unit tests for battle-state construction, action queuing, turn resolution, and legal action generation
- [crates/battle/tests/smogon_calc_integration.rs](/home/george/repos/rustpoke/crates/battle/tests/smogon_calc_integration.rs): fixture-backed integration tests comparing local damage results against smogon/damage-calc expectations
- [crates/battle/tests/workspace_layout.rs](/home/george/repos/rustpoke/crates/battle/tests/workspace_layout.rs): tests around battle-state generation/version-group capture

## `rp-pokemon` snapshot schema

Schema version `1` is the current supported normalized JSON format.

Snapshot metadata:

- `meta.schema_version`
- `meta.dataset_key`
- `meta.generation`
- `meta.mechanics_flavor`
- `meta.revisions`

Snapshot payload:

- `snapshot.pokemon`
- `snapshot.moves`
- `snapshot.abilities`
- `snapshot.items`
- `snapshot.learnsets`
- `snapshot.forms`
- `snapshot.type_chart`

Directory snapshots use:

- `meta.json`
- `pokemon.json`
- `moves.json`
- `abilities.json`
- `items.json`
- `learnsets.json`
- `forms.json`
- `type_chart.json`

Form records currently include:

- base/default form linkage
- `introduced_in_version_group_key`
- `battle_mechanic` for Mega Evolution and Gigantamax
- inferred `required_item_id` for Mega Stones when the item is present in the imported data

## CLI

Binary:

- `rp-pokemon-snapshot`

It supports:

- selected imports from PokeAPI
- full-generation imports
- output to one snapshot file or a directory snapshot
- automatic `fetched_at` population in UTC RFC3339 format
- optional request retry count and retry backoff
- optional raw upstream response cache directory

Example selected import:

```bash
rp-pokemon-snapshot \
  --generation gen3 \
  --version-group ruby-sapphire \
  --mechanics-flavor cartridge-accurate \
  --pokemon treecko \
  --move tackle \
  --ability overgrow \
  --item oran-berry \
  --output-file snapshot.json
```

Example full-generation import:

```bash
rp-pokemon-snapshot \
  --generation gen1 \
  --version-group red-blue \
  --mechanics-flavor cartridge-accurate \
  --full-generation \
  --source-cache-dir .pokeapi-cache \
  --output-dir snapshots/gen1-red-blue
```

## Testing

Main local commands:

- `cargo test --workspace`
- `cargo test -p rp-pokemon`
- `cargo test -p rp-battle`
- `cargo test -p rp-pokemon --test pokeapi_live -- --ignored`

Coverage is collected with `cargo-llvm-cov`, and the generated LCOV file is written to [lcov.info](/home/george/repos/rustpoke/lcov.info).

## Codex helper

To reprompt Codex to keep working on this repo every 15 minutes, run:

```bash
./scripts/reprompt-codex.sh
```

Optional overrides:

- `INTERVAL_SECONDS=300 ./scripts/reprompt-codex.sh`
- `./scripts/reprompt-codex.sh "Continue work on rp-battle turn-order parity."`

## What is not done yet

### Engine correctness

- **Critical hits** — still missing in the damage path; `cargo test --workspace` currently fails the `critical_hits_match_smogon_for_simple_gen4_damage_case` integration test because local damage does not include crit scaling
- **Random damage roll** — `resolve_turn` always uses the max roll; a roll-seeding or RNG policy needs to be chosen and wired in
- **Forced switch after KO** — when a Pokémon faints the owning side must pick a replacement before the next turn; this decision point is currently skipped
- **Turn-resolution reference parity** — move-outcome differential checks exist, but the current `ReferenceEngine` surface does not model turn-control cases like sleep/paralysis/freeze gating, forced switches, or PP exhaustion
- **PP tracking** — `BattlePokemon.move_ids` has no current-PP field; `legal_actions` will offer moves that are out of PP; Struggle is not implemented
- **More ability and item coverage** — only a subset of competitive abilities and items are modeled in `mechanics.rs`
- **Doubles mechanics** — slot types and battle-style exist, but doubles-specific targeting rules and interactions are not tested

### Search / optimal-play interface

- **`Clone` on `BattleState<M>`** — required to fork state at each node of a search tree; `BattlePokemon` and friends already derive `Clone` but `BattleState` does not
- **Terminal state detection** — `is_over() -> bool` and `winner() -> Option<Side>` are missing; a search loop cannot know when to stop expanding
- **Non-mutating simulation** — `resolve_turn` takes `&mut self`; a `simulate_turn` that returns a new state (or consumes and returns) would let callers avoid a clone-then-mutate pattern at every node
- **State evaluation heuristic** — no scoring hook for non-terminal states; a search agent needs at minimum a weighted HP-fraction estimate to evaluate leaf nodes at finite depth

### Broader

- Connecting `rp-battle` to `rp-pokemon` legality data for form availability and move legality validation at battle-construction time
- Formal proof work with Verus using the local checkout at `/home/george/repos/verus`

`rp-pokemon` is intentionally limited to normalized reference data. Temporary battle-state effects, live combat mutations, and rules execution belong in `rp-battle`, not in snapshot data.
