use rp_core::{AbilityId, MoveId, PokemonId};
use thiserror::Error;

use super::{BattleStyle, BroughtSlot, FieldSlot, Side, TeamSlot};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum BattleStateError {
    #[error("side {side} has an empty team")]
    EmptyTeam { side: Side },
    #[error("side {side} has {on_field_count} pokemon on the field but style {style:?} requires {required}")]
    InvalidOnFieldCount {
        side: Side,
        style: BattleStyle,
        on_field_count: usize,
        required: usize,
    },
    #[error("side {side} has no brought pokemon")]
    EmptyBrought { side: Side },
    #[error(
        "side {side} brought team slot {team_slot:?} is out of bounds for team size {team_size}"
    )]
    BroughtIndexOutOfBounds {
        side: Side,
        team_slot: TeamSlot,
        team_size: usize,
    },
    #[error("side {side} has duplicate brought team slot {team_slot:?}")]
    DuplicateBroughtIndex { side: Side, team_slot: TeamSlot },
    #[error(
        "side {side} field team slot {team_slot:?} is out of bounds for team size {team_size}"
    )]
    OnFieldIndexOutOfBounds {
        side: Side,
        team_slot: TeamSlot,
        team_size: usize,
    },
    #[error("side {side} has duplicate field team slot {team_slot:?}")]
    DuplicateOnFieldIndex { side: Side, team_slot: TeamSlot },
    #[error("side {side} field team slot {team_slot:?} is not in the brought subset")]
    OnFieldPokemonNotBrought { side: Side, team_slot: TeamSlot },
    #[error("pokemon {pokemon_id:?} is missing from the snapshot")]
    MissingPokemon { pokemon_id: PokemonId },
    #[error("pokemon {pokemon_id:?} uses version group {found} but battle expects {expected}")]
    PokemonVersionGroupMismatch {
        pokemon_id: PokemonId,
        expected: String,
        found: String,
    },
    #[error("battle pokemon {pokemon_id:?} must have positive max hp")]
    ZeroMaxHp { pokemon_id: PokemonId },
    #[error("battle pokemon {pokemon_id:?} has current hp {current_hp} above max hp {max_hp}")]
    CurrentHpExceedsMax {
        pokemon_id: PokemonId,
        current_hp: u16,
        max_hp: u16,
    },
    #[error("battle pokemon {pokemon_id:?} has invalid EV total {ev_total} above 510")]
    InvalidEvTotal {
        pokemon_id: PokemonId,
        ev_total: u16,
    },
    #[error("battle pokemon {pokemon_id:?} has out-of-range IV {value}; expected <= 31")]
    InvalidIvValue { pokemon_id: PokemonId, value: u16 },
    #[error("battle pokemon {pokemon_id:?} has out-of-range EV {value}; expected <= 252")]
    InvalidEvValue { pokemon_id: PokemonId, value: u16 },
    #[error(
        "battle pokemon {pokemon_id:?} has invalid stat stage {value}; expected between -6 and 6"
    )]
    InvalidStatStage { pokemon_id: PokemonId, value: i8 },
    #[error("pokemon {pokemon_id:?} has too many moves: {move_count} > 4")]
    TooManyMoves {
        pokemon_id: PokemonId,
        move_count: usize,
    },
    #[error("move {move_id:?} is missing from the snapshot")]
    MissingMove { move_id: MoveId },
    #[error("move {move_id:?} uses version group {found} but battle expects {expected}")]
    MoveVersionGroupMismatch {
        move_id: MoveId,
        expected: String,
        found: String,
    },
    #[error(
        "pokemon {pokemon_id:?} does not learn move {move_id:?} in version group {version_group}"
    )]
    MoveNotLearned {
        pokemon_id: PokemonId,
        move_id: MoveId,
        version_group: String,
    },
    #[error("ability {ability_id:?} is missing from the snapshot")]
    MissingAbility { ability_id: AbilityId },
    #[error("pokemon {pokemon_id:?} cannot use ability {ability_id:?}")]
    IllegalAbility {
        pokemon_id: PokemonId,
        ability_id: AbilityId,
    },
    #[error("item {item_id:?} is missing from the snapshot")]
    MissingItem { item_id: rp_core::ItemId },
    #[error("item {item_id:?} uses version group {found} but battle expects {expected}")]
    ItemVersionGroupMismatch {
        item_id: rp_core::ItemId,
        expected: String,
        found: String,
    },
    #[error("side index {side} is out of bounds")]
    InvalidSideIndex { side: usize },
    #[error("field slot {active_slot:?} is out of bounds for side {side}")]
    InvalidActiveSlot { side: Side, active_slot: FieldSlot },
    #[error("target field slot {target_slot:?} is out of bounds for side {side}")]
    InvalidTargetSlot { side: Side, target_slot: FieldSlot },
    #[error("brought slot {brought_slot:?} is out of bounds for side {side}")]
    InvalidBroughtSlot {
        side: Side,
        brought_slot: BroughtSlot,
    },
    #[error("pokemon {pokemon_id:?} cannot select move {move_id:?}")]
    MoveNotKnown {
        pokemon_id: PokemonId,
        move_id: MoveId,
    },
    #[error("pokemon {pokemon_id:?} has no PP left for move {move_id:?}")]
    MoveOutOfPp {
        pokemon_id: PokemonId,
        move_id: MoveId,
    },
    #[error("pokemon {pokemon_id:?} has {move_count} moves but {pp_count} PP entries")]
    MovePpCountMismatch {
        pokemon_id: PokemonId,
        move_count: usize,
        pp_count: usize,
    },
    #[error("pokemon {pokemon_id:?} has current PP {current_pp} above base PP {max_pp} for move {move_id:?}")]
    InvalidCurrentPp {
        pokemon_id: PokemonId,
        move_id: MoveId,
        current_pp: u8,
        max_pp: u8,
    },
    #[error("move {move_id:?} with target {target_key} cannot use target slot {target_slot:?} from active slot {active_slot:?}")]
    InvalidMoveTarget {
        move_id: MoveId,
        target_key: String,
        active_slot: FieldSlot,
        target_slot: FieldSlot,
    },
    #[error("brought slot {target:?} is out of bounds for side {side}")]
    InvalidSwitchTarget { side: Side, target: BroughtSlot },
    #[error("side {side} cannot switch to already-active brought slot {target:?}")]
    SwitchTargetAlreadyOnField { side: Side, target: BroughtSlot },
    #[error("side {side} already has another pending switch into brought slot {target:?}")]
    SwitchTargetAlreadyQueued { side: Side, target: BroughtSlot },
    #[error("side {side} cannot switch to fainted brought slot {target:?}")]
    SwitchTargetFainted { side: Side, target: BroughtSlot },
    #[error("turn resolution currently supports only singles battles")]
    UnsupportedStyleForResolution,
    #[error("action generation currently supports only singles battles")]
    UnsupportedStyleForActionGeneration,
    #[error("cannot resolve turn before all actions are queued")]
    ActionsNotReady,
    #[error("accuracy roll {roll} for side {side} must be between 1 and 100")]
    InvalidAccuracyRoll { side: Side, roll: u8 },
    #[error("target pokemon on side {side} field slot {target_slot:?} has fainted")]
    TargetPokemonFainted { side: Side, target_slot: FieldSlot },
    #[error("active pokemon on side {side} has fainted and cannot act")]
    ActivePokemonFainted { side: Side },
}
