# rustpoke

Multi-crate Rust workspace for a multi-generation Pokemon battle simulator.

The codebase is split so reference data, shared identifiers, and battle logic can evolve independently:

- `rp-core` owns IDs, generations, mechanics flavor, and supported version-group validation.
- `rp-pokemon` owns normalized reference data, snapshot loading/saving, and PokeAPI import/snapshot generation.
- `rp-battle` owns battle-state and mechanics scaffolding, plus the reduced proof-friendly model for later Verus work.

## Current state

`rp-pokemon` is the most complete crate in the workspace today.

It supports:

- normalized JSON snapshots as a single file or directory layout
- loading snapshots from disk
- refreshing snapshots from remote JSON over HTTP
- importing selected resources from PokeAPI into the normalized schema
- crawling a full generation from PokeAPI into the normalized schema
- form metadata for Mega Evolution and Gigantamax
- version-group validation and version-group-aware form availability
- optional retry/backoff and raw-response source caching during imports
- a CLI for snapshot generation

The battle crate is still scaffolding. It has generation/version-group wiring, a stub mechanics implementation, reference-case interfaces, and a reduced-state model for invariant/proof work, but it is not a full battle engine yet.

## Battle parity roadmap

`rp-battle` should grow by landing small, reference-checked parity slices instead of trying to jump straight to a full engine.

Current sequencing:

1. Singles turn order parity
   - speed-based move ordering for currently supported damaging moves
   - deterministic tie handling until explicit RNG/tie policy is modeled
   - keep switches resolving before move execution
2. Singles hit-flow parity
   - type immunity short-circuiting
   - accuracy/evasion handling in turn resolution
   - explicit miss events and no-damage outcomes
3. Singles damage-flow parity
   - critical hits
   - random damage roll selection
   - generation-specific modifiers where current stub logic is incomplete
4. Singles post-move parity
   - faint sequencing
   - end-of-turn and residual effect hooks
   - forced switch hooks after KO where applicable
5. Action-generation parity
   - enumerate legal moves and switches from a live `BattleState`
   - prevent illegal selections from being offered, not just rejected
6. Generation expansion
   - make mechanics differences explicit per generation/version-group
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

- [crates/battle/src/mechanics.rs](/home/george/repos/rustpoke/crates/battle/src/mechanics.rs): battle mechanics trait and current `StubMechanics`
- [crates/battle/src/state.rs](/home/george/repos/rustpoke/crates/battle/src/state.rs): minimal battle-state wrapper carrying generation, flavor, version group, and battle style
- [crates/battle/src/reference.rs](/home/george/repos/rustpoke/crates/battle/src/reference.rs): interfaces for differential/reference-case validation
- [crates/battle/src/reduced.rs](/home/george/repos/rustpoke/crates/battle/src/reduced.rs): reduced pure battle-state model used to express and test damage/HP/transition invariants ahead of Verus integration
- [crates/battle/tests/reference_contract.rs](/home/george/repos/rustpoke/crates/battle/tests/reference_contract.rs): tests around reference-case version-group wiring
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
- `cargo test -p rp-pokemon --test pokeapi_live -- --ignored`

Coverage is collected with `cargo-llvm-cov`, and the generated LCOV file is written to [lcov.info](/home/george/repos/rustpoke/lcov.info).

## What is not done yet

Outside `rp-pokemon`, the biggest remaining work is in `rp-battle`:

- replace `StubMechanics` with real generation-aware damage and rules logic
- expand `BattleState` from metadata wiring into full per-side, per-battler, move-selection, and effect-tracking state
- define battle actions and turn resolution flow for at least singles before widening to doubles
- connect `rp-battle` to `rp-pokemon` snapshot data for legal move, species, item, ability, and form lookups during simulation
- add reference-case fixtures and a differential harness that verifies rules against [Pokemon Showdown Calc](https://calc.pokemonshowdown.com/) and the underlying [`smogon/damage-calc`](https://github.com/smogon/damage-calc) implementation
- grow the reduced model into a proof-oriented boundary around invariants that should also hold in the full engine
- connect the reduced proof model to real formal verification work with Verus, using the local checkout at `../versus`
- rp-battle will also give all possible actions for a given battle state

`rp-pokemon` is intentionally limited to normalized reference data. Temporary battle-state effects, live combat mutations, and rules execution belong in `rp-battle`, not in snapshot data.
