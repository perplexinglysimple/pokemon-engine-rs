pub mod calc;
pub mod dex;
pub mod importer;
pub mod loader;
pub mod snapshot;

pub use calc::{
    apply_nature_modifier, calculate_hp_stat, calculate_non_hp_stat,
    combined_type_modifier_percent, same_type_attack_bonus_percent, type_modifier_percent,
};
pub use dex::{
    AbilityData, BaseStats, FormBattleMechanic, ItemData, LearnsetEntry, MoveData, Nature,
    PokemonData, PokemonFormData, StatKind, Type, TypeMatchup,
};
pub use importer::{
    import_pokeapi_generation_snapshot, import_pokeapi_generation_snapshot_to_dir,
    import_pokeapi_generation_snapshot_to_file, import_pokeapi_snapshot,
    import_pokeapi_snapshot_to_dir, import_pokeapi_snapshot_to_file, ImportError,
    PokeApiImportConfig, POKEAPI_BASE_URL,
};
pub use loader::{
    fetch_snapshot_file, load_snapshot_dir, load_snapshot_file, refresh_snapshot_cache_dir,
    save_snapshot_dir, save_snapshot_file, DexSnapshotDocument, SnapshotLoadError,
    SnapshotValidationError,
};
pub use snapshot::{DataRevision, DexSnapshot, DexSnapshotMeta, CURRENT_SNAPSHOT_SCHEMA_VERSION};
