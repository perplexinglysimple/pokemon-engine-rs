# rustpoke

Initial multi-crate Rust workspace for a multi-generation Pokemon battle simulator.

## Crates

- `rp-core`: shared IDs, generation/version-group types, and common traits.
- `rp-pokemon`: immutable Pokemon reference-data structures and snapshot traits.
- `rp-battle`: battle engine scaffolding, generation-aware mechanics traits, and differential-test harness placeholders.

## Scope

This initial setup separates:

- data concerns from mechanics concerns
- generation-wide behavior from version-group overrides
- engine code from test fixtures used for reference parity

## Testing strategy

The `rp-battle` crate includes baseline tests that enforce the expected generation/version wiring and define a trait for plugging in known-good references such as Pokemon Showdown derived fixtures.

The workspace compiles and the baseline test suite passes with `cargo test`.

We will use https://github.com/smogon/damage-calc as a source of truth for battle mechanics and expected outcomes, and we will implement a test fixture that can be used to verify our implementation against their reference data.

## Data sources

`rp-pokemon` should start with JSON-only loading:

- remote fetch mode for pulling authoritative upstream data into a local JSON snapshot
- local snapshot mode for loading a JSON file or JSON download directory from a configured path

Initial implementation target:

- use PokeAPI for broad structured species, move, item, ability, generation, and version-group data
- support checked-in or user-provided JSON snapshot files so the simulator can run offline and avoid repeated network fetches
- store snapshot provenance in `DataRevision`, including source URL or file path, fetch timestamp, and upstream revision when available
- defer SQLite until the JSON import path and snapshot schema are stable

## TODO

- Implement `rp-pokemon` JSON loading for:
  - a single snapshot JSON file
  - a directory of per-resource JSON files
  - remote fetch plus local JSON cache refresh
- Define a stable internal snapshot schema that normalizes:
  - species
  - forms
  - moves
  - abilities
  - items
  - learnsets
  - type chart data
  - version-group overrides
- Add JSON-loading requirements:
  - schema-version field for forward-compatible snapshot parsing
  - source metadata in `DexSnapshotMeta` and `DataRevision`
  - validation errors for missing required fields, unknown enum values, and version-group mismatches
  - deterministic parsing so the same JSON input produces the same in-memory snapshot
  - explicit path-based configuration for `--snapshot-file` and `--snapshot-dir` style consumers
- Add JSON-loading tests for:
  - happy-path decode of a complete snapshot
  - directory-based assembly into a single `DexSnapshot`
  - malformed JSON and schema mismatch failures
  - missing file, duplicate entry, and unsupported version-group failures
- Expand `VersionGroup` coverage with explicit support for at least:
  - `red-blue`, `yellow`
  - `gold-silver`, `crystal`
  - `ruby-sapphire`, `emerald`, `firered-leafgreen`
  - `diamond-pearl`, `platinum`, `heartgold-soulsilver`
  - `black-white`, `black-2-white-2`
  - `x-y`, `omega-ruby-alpha-sapphire`
  - `sun-moon`, `ultra-sun-ultra-moon`, `lets-go-pikachu-lets-go-eevee`
  - `sword-shield`, `brilliant-diamond-shining-pearl`, `legends-arceus`
  - `scarlet-violet`
- Replace `StubMechanics` with real generation-aware mechanics modules.
- Break battle mechanics delivery into milestones:
  - Gen 1 baseline: stat stage rules, crit behavior, type chart, fixed-damage moves, no abilities/items
  - Gen 2: held items, split special stats into SpA/SpD, weather, friendship and badge-adjacent data exclusions
  - Gen 3: abilities, natures, EV-era assumptions, double-battle field support
  - Gen 4: physical/special move split, updated move/item interactions
  - Gen 5: hidden abilities, weather-war edge cases, gems, multi-hit and recoil parity checks
  - Gen 6: Fairy type, Mega Evolution hooks, updated crit and burn rules
  - Gen 7: Z-Moves, terrain system completeness, Ultra-specific version-group deltas
  - Gen 8: Dynamax, BDSP/Legends Arceus divergence handling where battle rules differ
  - Gen 9: Terastallization, Stellar type support, latest move/item/ability deltas
- Add battle-state data beyond generation metadata, including:
  - sides and active battlers
  - stat boosts and volatile status
  - weather, terrain, rooms, hazards, screens, and side conditions
  - turn order and residual-effect processing
- Build a differential-test harness that imports or mirrors `smogon/damage-calc` reference cases and checks `rp-battle` outputs against them.
- Add focused unit tests for:
  - per-generation formula invariants
  - version-group-specific move, item, and learnset changes
  - regression cases from upstream calc parity mismatches
- Add a Verus verification track with a reduced proof model:
  - isolate proof-friendly pure functions for stat math, damage bounds, HP updates, and reduced turn transitions
  - keep verified modules free of I/O, serde, and runtime data-loading concerns
- Prove damage-range ordering with Verus:
  - `min <= max` for every returned `DamageRange`
  - every sampled or derived roll stays within `[min, max]`
  - damage modifiers preserve ordering after flooring or clamping steps
- Prove bounded stat calculations with Verus:
  - base stat derivations stay within generation-specific integer bounds
  - stage modifiers cannot produce out-of-range attack or defense values
  - intermediate arithmetic does not overflow the chosen integer representation
- Prove nonnegative HP transitions with Verus:
  - damage application cannot increase HP
  - healing cannot reduce HP
  - post-transition HP always satisfies `0 <= hp <= max_hp`
- Prove reduced battle-state transition invariants with Verus:
  - turn transitions preserve valid active battler indices
  - fainted battlers cannot become active without an explicit replacement transition
  - side-condition counters and weather counters remain within declared bounds
  - terminal states remain terminal unless an explicit reset or new-battle transition occurs
