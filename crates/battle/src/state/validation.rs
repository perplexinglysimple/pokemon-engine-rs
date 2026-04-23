use rp_core::{MoveId, PokemonId, VersionGroup};
use rp_pokemon::{DexSnapshot, MoveData, PokemonData};

use super::{
    BattlePokemon, BattleSideSetup, BattleStateError, BattleStyle, BroughtSlot, Side, StatLine,
    StatStages,
};

const DEFAULT_UNSPECIFIED_MOVE_PP: u8 = 40;

pub(super) fn validate_sides(
    snapshot: &DexSnapshot,
    version_group: &VersionGroup,
    style: BattleStyle,
    sides: &[BattleSideSetup; 2],
) -> Result<(), BattleStateError> {
    for side in Side::ALL {
        validate_side(snapshot, version_group, style, side, &sides[side.index()])?;
    }
    Ok(())
}

fn validate_side(
    snapshot: &DexSnapshot,
    version_group: &VersionGroup,
    style: BattleStyle,
    side_id: Side,
    side: &BattleSideSetup,
) -> Result<(), BattleStateError> {
    if side.team.pokemon.is_empty() {
        return Err(BattleStateError::EmptyTeam { side: side_id });
    }
    if side.brought.is_empty() {
        return Err(BattleStateError::EmptyBrought { side: side_id });
    }

    if side.on_field.len() != style.active_slots() {
        return Err(BattleStateError::InvalidOnFieldCount {
            side: side_id,
            style,
            on_field_count: side.on_field.len(),
            required: style.active_slots(),
        });
    }

    for (slot, &team_slot) in side.brought.iter().enumerate() {
        if team_slot.index() >= side.team.pokemon.len() {
            return Err(BattleStateError::BroughtIndexOutOfBounds {
                side: side_id,
                team_slot,
                team_size: side.team.pokemon.len(),
            });
        }
        if side.brought[..slot].contains(&team_slot) {
            return Err(BattleStateError::DuplicateBroughtIndex {
                side: side_id,
                team_slot,
            });
        }
    }

    for (slot, &team_slot) in side.on_field.iter().enumerate() {
        if team_slot.index() >= side.team.pokemon.len() {
            return Err(BattleStateError::OnFieldIndexOutOfBounds {
                side: side_id,
                team_slot,
                team_size: side.team.pokemon.len(),
            });
        }
        if side.on_field[..slot].contains(&team_slot) {
            return Err(BattleStateError::DuplicateOnFieldIndex {
                side: side_id,
                team_slot,
            });
        }
        if !side.brought.contains(&team_slot) {
            return Err(BattleStateError::OnFieldPokemonNotBrought {
                side: side_id,
                team_slot,
            });
        }
    }

    for pokemon in &side.team.pokemon {
        validate_battle_pokemon(snapshot, version_group, pokemon)?;
    }

    Ok(())
}

fn validate_battle_pokemon(
    snapshot: &DexSnapshot,
    version_group: &VersionGroup,
    battle_pokemon: &BattlePokemon,
) -> Result<(), BattleStateError> {
    let pokemon = find_pokemon(snapshot, battle_pokemon.pokemon_id).ok_or(
        BattleStateError::MissingPokemon {
            pokemon_id: battle_pokemon.pokemon_id,
        },
    )?;

    if pokemon.version_group.key != version_group.key {
        return Err(BattleStateError::PokemonVersionGroupMismatch {
            pokemon_id: battle_pokemon.pokemon_id,
            expected: version_group.key.clone(),
            found: pokemon.version_group.key.clone(),
        });
    }

    if battle_pokemon.max_hp == 0 {
        return Err(BattleStateError::ZeroMaxHp {
            pokemon_id: battle_pokemon.pokemon_id,
        });
    }
    if battle_pokemon.current_hp > battle_pokemon.max_hp {
        return Err(BattleStateError::CurrentHpExceedsMax {
            pokemon_id: battle_pokemon.pokemon_id,
            current_hp: battle_pokemon.current_hp,
            max_hp: battle_pokemon.max_hp,
        });
    }
    validate_ivs(battle_pokemon)?;
    validate_evs(battle_pokemon)?;
    validate_stat_stages(battle_pokemon)?;
    if battle_pokemon.move_ids.len() > 4 {
        return Err(BattleStateError::TooManyMoves {
            pokemon_id: battle_pokemon.pokemon_id,
            move_count: battle_pokemon.move_ids.len(),
        });
    }
    if !battle_pokemon.move_pp.is_empty() && battle_pokemon.move_pp.len() != battle_pokemon.move_ids.len()
    {
        return Err(BattleStateError::MovePpCountMismatch {
            pokemon_id: battle_pokemon.pokemon_id,
            move_count: battle_pokemon.move_ids.len(),
            pp_count: battle_pokemon.move_pp.len(),
        });
    }

    if let Some(ability_id) = battle_pokemon.ability_id {
        if !snapshot
            .abilities
            .iter()
            .any(|ability| ability.id == ability_id)
        {
            return Err(BattleStateError::MissingAbility { ability_id });
        }
        if !pokemon.ability_ids.contains(&ability_id) {
            return Err(BattleStateError::IllegalAbility {
                pokemon_id: battle_pokemon.pokemon_id,
                ability_id,
            });
        }
    }

    if let Some(item_id) = battle_pokemon.item_id {
        let item = snapshot
            .items
            .iter()
            .find(|item| item.id == item_id)
            .ok_or(BattleStateError::MissingItem { item_id })?;
        if item.version_group.key != version_group.key {
            return Err(BattleStateError::ItemVersionGroupMismatch {
                item_id,
                expected: version_group.key.clone(),
                found: item.version_group.key.clone(),
            });
        }
    }

    for (index, move_id) in battle_pokemon.move_ids.iter().enumerate() {
        let move_data = find_move(snapshot, *move_id)
            .ok_or(BattleStateError::MissingMove { move_id: *move_id })?;
        validate_move(version_group, pokemon, move_data, *move_id, snapshot)?;
        if let Some(&current_pp) = battle_pokemon.move_pp.get(index) {
            let max_pp = move_pp_cap(move_data);
            if current_pp > max_pp {
                return Err(BattleStateError::InvalidCurrentPp {
                    pokemon_id: battle_pokemon.pokemon_id,
                    move_id: *move_id,
                    current_pp,
                    max_pp,
                });
            }
        }
    }

    Ok(())
}

fn validate_move(
    version_group: &VersionGroup,
    pokemon: &PokemonData,
    move_data: &MoveData,
    move_id: MoveId,
    snapshot: &DexSnapshot,
) -> Result<(), BattleStateError> {
    if move_data.version_group.key != version_group.key {
        return Err(BattleStateError::MoveVersionGroupMismatch {
            move_id,
            expected: version_group.key.clone(),
            found: move_data.version_group.key.clone(),
        });
    }

    let learns_move = snapshot.learnsets.iter().any(|entry| {
        entry.pokemon_id == pokemon.id
            && entry.move_id == move_id
            && entry.version_group.key == version_group.key
    });

    if learns_move {
        Ok(())
    } else {
        Err(BattleStateError::MoveNotLearned {
            pokemon_id: pokemon.id,
            move_id,
            version_group: version_group.key.clone(),
        })
    }
}

pub(super) fn find_pokemon(snapshot: &DexSnapshot, pokemon_id: PokemonId) -> Option<&PokemonData> {
    snapshot
        .pokemon
        .iter()
        .find(|pokemon| pokemon.id == pokemon_id)
}

pub(super) fn find_move(snapshot: &DexSnapshot, move_id: MoveId) -> Option<&MoveData> {
    snapshot
        .moves
        .iter()
        .find(|move_data| move_data.id == move_id)
}

pub(super) fn normalize_side_setup(snapshot: &DexSnapshot, mut setup: BattleSideSetup) -> super::BattleSide {
    for pokemon in &mut setup.team.pokemon {
        if pokemon.move_pp.is_empty() {
            pokemon.move_pp = pokemon
                .move_ids
                .iter()
                .map(|move_id| {
                    find_move(snapshot, *move_id)
                        .map(move_pp_cap)
                        .unwrap_or(0)
                })
                .collect();
        }
    }
    let on_field = setup
        .on_field
        .iter()
        .map(|team_slot| {
            let brought_index = setup
                .brought
                .iter()
                .position(|slot| slot == team_slot)
                .expect("validated setup must map on-field team slot into brought subset");
            BroughtSlot::new(brought_index)
        })
        .collect();

    super::BattleSide {
        team: setup.team,
        brought: setup.brought,
        on_field,
    }
}

fn validate_ivs(battle_pokemon: &BattlePokemon) -> Result<(), BattleStateError> {
    for value in stat_values(battle_pokemon.ivs) {
        if value > 31 {
            return Err(BattleStateError::InvalidIvValue {
                pokemon_id: battle_pokemon.pokemon_id,
                value,
            });
        }
    }
    Ok(())
}

fn validate_evs(battle_pokemon: &BattlePokemon) -> Result<(), BattleStateError> {
    let mut ev_total = 0u16;
    for value in stat_values(battle_pokemon.evs) {
        if value > 252 {
            return Err(BattleStateError::InvalidEvValue {
                pokemon_id: battle_pokemon.pokemon_id,
                value,
            });
        }
        ev_total = ev_total.saturating_add(value);
    }
    if ev_total > 510 {
        return Err(BattleStateError::InvalidEvTotal {
            pokemon_id: battle_pokemon.pokemon_id,
            ev_total,
        });
    }
    Ok(())
}

fn validate_stat_stages(battle_pokemon: &BattlePokemon) -> Result<(), BattleStateError> {
    for value in stage_values(battle_pokemon.stat_stages) {
        if !(-6..=6).contains(&value) {
            return Err(BattleStateError::InvalidStatStage {
                pokemon_id: battle_pokemon.pokemon_id,
                value,
            });
        }
    }
    Ok(())
}

fn stat_values(line: StatLine) -> [u16; 6] {
    [
        line.hp,
        line.attack,
        line.defense,
        line.special_attack,
        line.special_defense,
        line.speed,
    ]
}

fn stage_values(stages: StatStages) -> [i8; 7] {
    [
        stages.attack,
        stages.defense,
        stages.special_attack,
        stages.special_defense,
        stages.speed,
        stages.accuracy,
        stages.evasion,
    ]
}

fn move_pp_cap(move_data: &MoveData) -> u8 {
    if move_data.pp == 0 {
        DEFAULT_UNSPECIFIED_MOVE_PP
    } else {
        move_data.pp
    }
}
