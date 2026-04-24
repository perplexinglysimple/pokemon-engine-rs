use rp_pokemon::calculate_non_hp_stat;
use rp_core::Generation;

use super::methods::{move_target_field_side, move_targets_entire_field};
use super::{
    validation::find_move, BattleAction, BattlePokemon, BattleState, BattleStateError,
    BattleTurnEvent, FieldSlot, ResolvedTurn, Side, StatStages, StatusCondition, Terrain,
    VolatileCondition, Weather,
};
use crate::mechanics::{BattleMechanics, MoveContext};

impl<M: BattleMechanics> BattleState<M> {
    pub fn resolve_turn(&mut self) -> Result<ResolvedTurn, BattleStateError> {
        self.resolve_turn_with_rolls_per_slot(
            [[1, 1], [1, 1]],
            [[100, 100], [100, 100]],
            [[false, false], [false, false]],
            default_damage_rolls(self.generation),
        )
    }

    pub fn resolve_turn_with_accuracy_rolls(
        &mut self,
        accuracy_rolls: [u8; 2],
    ) -> Result<ResolvedTurn, BattleStateError> {
        self.resolve_turn_with_rolls_per_slot(
            [
                [accuracy_rolls[Side::Left.index()]; 2],
                [accuracy_rolls[Side::Right.index()]; 2],
            ],
            [[100, 100], [100, 100]],
            [[false, false], [false, false]],
            default_damage_rolls(self.generation),
        )
    }

    pub fn resolve_turn_with_status_rolls_per_slot(
        &mut self,
        status_rolls: [[u8; 2]; 2],
    ) -> Result<ResolvedTurn, BattleStateError> {
        self.resolve_turn_with_rolls_per_slot(
            [[1, 1], [1, 1]],
            status_rolls,
            [[false, false], [false, false]],
            default_damage_rolls(self.generation),
        )
    }

    pub fn resolve_turn_with_accuracy_rolls_per_slot(
        &mut self,
        accuracy_rolls: [[u8; 2]; 2],
    ) -> Result<ResolvedTurn, BattleStateError> {
        self.resolve_turn_with_rolls_per_slot(
            accuracy_rolls,
            [[100, 100], [100, 100]],
            [[false, false], [false, false]],
            default_damage_rolls(self.generation),
        )
    }

    pub fn resolve_turn_with_critical_hits_per_slot(
        &mut self,
        critical_hits: [[bool; 2]; 2],
    ) -> Result<ResolvedTurn, BattleStateError> {
        self.resolve_turn_with_rolls_per_slot(
            [[1, 1], [1, 1]],
            [[100, 100], [100, 100]],
            critical_hits,
            default_damage_rolls(self.generation),
        )
    }

    pub fn resolve_turn_with_damage_rolls_per_slot(
        &mut self,
        damage_rolls: [[u16; 2]; 2],
    ) -> Result<ResolvedTurn, BattleStateError> {
        self.resolve_turn_with_rolls_per_slot(
            [[1, 1], [1, 1]],
            [[100, 100], [100, 100]],
            [[false, false], [false, false]],
            damage_rolls,
        )
    }

    fn resolve_turn_with_rolls_per_slot(
        &mut self,
        accuracy_rolls: [[u8; 2]; 2],
        status_rolls: [[u8; 2]; 2],
        critical_hits: [[bool; 2]; 2],
        damage_rolls: [[u16; 2]; 2],
    ) -> Result<ResolvedTurn, BattleStateError> {
        validate_accuracy_rolls_per_slot(accuracy_rolls)?;
        validate_status_rolls_per_slot(status_rolls)?;
        validate_damage_rolls_per_slot(self.generation, damage_rolls)?;
        self.resolve_turn_with_validated_rolls(
            accuracy_rolls,
            status_rolls,
            critical_hits,
            damage_rolls,
        )
    }

    fn resolve_turn_with_validated_rolls(
        &mut self,
        accuracy_rolls: [[u8; 2]; 2],
        status_rolls: [[u8; 2]; 2],
        critical_hits: [[bool; 2]; 2],
        damage_rolls: [[u16; 2]; 2],
    ) -> Result<ResolvedTurn, BattleStateError> {
        let forced_switch_phase = self.forced_switch_phase_active()?;
        if forced_switch_phase {
            if !self.forced_switch_actions_ready()? {
                return Err(BattleStateError::ActionsNotReady);
            }
        } else if !self.actions_ready() {
            return Err(BattleStateError::ActionsNotReady);
        }

        let mut events = Vec::new();
        let mut terrain_set_this_turn = false;
        let mut weather_set_this_turn = false;

        for side in Side::ALL {
            for active_index in 0..self.style.active_slots() {
                if let Some(BattleAction::Switch {
                    active_slot,
                    target,
                }) = self.pending_actions[side.index()][active_index].clone()
                {
                    let from_brought_slot = self.sides[side.index()].on_field[active_slot.index()];
                    let from_team_slot =
                        self.sides[side.index()].brought[from_brought_slot.index()];
                    let to_team_slot = self.sides[side.index()].brought[target.index()];
                    self.sides[side.index()].on_field[active_slot.index()] = target;
                    self.pending_forced_switches[side.index()][active_slot.index()] = false;
                    events.push(BattleTurnEvent::Switched {
                        side,
                        active_slot,
                        from_brought_slot,
                        to_brought_slot: target,
                        from_team_slot,
                        to_team_slot,
                    });
                }
            }
        }

        if forced_switch_phase {
            self.clear_pending_actions();
            return Ok(ResolvedTurn {
                turn: self.turn,
                events,
            });
        }

        let move_order = self.move_order();

        for move_action in move_order {
            let side = move_action.side;
            let active_slot = move_action.active_slot;
            let move_id = move_action.move_id;
            let target_slot = move_action.target_slot;
            let is_critical_hit = critical_hits[side.index()][active_slot.index()];
            let attacker = self.active_pokemon(side, active_slot)?;
            if attacker.current_hp == 0
                || !self.status_allows_action(
                    side,
                    active_slot,
                    status_rolls[side.index()][active_slot.index()],
                )?
            {
                continue;
            }

            self.consume_move_pp(side, active_slot, move_id)?;

            let move_data = find_move(&self.snapshot, move_id)
                .ok_or(BattleStateError::MissingMove { move_id })?;
            self.validate_move_target(side, active_slot, target_slot, move_data)?;
            if move_targets_entire_field(move_data) {
                let context = self.move_context(
                    side,
                    active_slot,
                    move_id,
                    side.opponent(),
                    FieldSlot::new(0),
                )?;
                let outcome = self.mechanics.move_outcome(context);
                if move_misses(
                    outcome.accuracy,
                    accuracy_rolls[side.index()][active_slot.index()],
                ) {
                    events.push(BattleTurnEvent::MoveMissed {
                        side,
                        active_slot,
                        move_id,
                        target_side: side.opponent(),
                        target_slot,
                        accuracy: outcome.accuracy,
                    });
                } else {
                    if let Some(terrain) = terrain_from_move_effect(move_data) {
                        self.terrain = Some(terrain);
                        terrain_set_this_turn = true;
                    }
                    if let Some(weather) = weather_from_move_effect(move_data) {
                        self.weather = Some(weather);
                        weather_set_this_turn = true;
                    }
                    events.push(BattleTurnEvent::EntireFieldMoveUsed {
                        side,
                        active_slot,
                        move_id,
                        outcome,
                    });
                }
                continue;
            }
            if let Some(target_side) = move_target_field_side(side, move_data) {
                let context =
                    self.move_context(side, active_slot, move_id, target_side, FieldSlot::new(0))?;
                let outcome = self.mechanics.move_outcome(context);
                if move_misses(
                    outcome.accuracy,
                    accuracy_rolls[side.index()][active_slot.index()],
                ) {
                    events.push(BattleTurnEvent::MoveMissed {
                        side,
                        active_slot,
                        move_id,
                        target_side,
                        target_slot,
                        accuracy: outcome.accuracy,
                    });
                } else {
                    if let Some(terrain) = terrain_from_move_effect(move_data) {
                        self.terrain = Some(terrain);
                        terrain_set_this_turn = true;
                    }
                    if let Some(weather) = weather_from_move_effect(move_data) {
                        self.weather = Some(weather);
                        weather_set_this_turn = true;
                    }
                    events.push(BattleTurnEvent::FieldMoveUsed {
                        side,
                        active_slot,
                        move_id,
                        target_side,
                        outcome,
                    });
                }
                continue;
            }
            let targets = self.resolved_move_targets(side, active_slot, target_slot, move_data)?;
            for target in targets {
                if self.active_pokemon(target.side, target.slot)?.current_hp == 0 {
                    continue;
                }
                if self.has_protect(target.side, target.slot)? {
                    events.push(BattleTurnEvent::MoveBlockedByProtect {
                        side,
                        active_slot,
                        move_id,
                        target_side: target.side,
                        target_slot: target.slot,
                    });
                    continue;
                }
                let context =
                    self.move_context_with_critical_hit(
                        side,
                        active_slot,
                        move_id,
                        target.side,
                        target.slot,
                        is_critical_hit,
                    )?;
                if move_has_no_effect(&context) {
                    let outcome = self.mechanics.move_outcome(context);
                    events.push(BattleTurnEvent::MoveHadNoEffect {
                        side,
                        active_slot,
                        move_id,
                        target_side: target.side,
                        target_slot: target.slot,
                        outcome,
                    });
                    continue;
                }

                let outcome = self.mechanics.move_outcome(context);
                if move_misses(
                    outcome.accuracy,
                    accuracy_rolls[side.index()][active_slot.index()],
                ) {
                    events.push(BattleTurnEvent::MoveMissed {
                        side,
                        active_slot,
                        move_id,
                        target_side: target.side,
                        target_slot: target.slot,
                        accuracy: outcome.accuracy,
                    });
                    continue;
                }

                if move_grants_protect(move_data) {
                    let target_brought_slot =
                        self.sides[target.side.index()].on_field[target.slot.index()];
                    let target_team_slot =
                        self.sides[target.side.index()].brought[target_brought_slot.index()];
                    let target_pokemon =
                        &mut self.sides[target.side.index()].team.pokemon[target_team_slot.index()];
                    if !target_pokemon
                        .volatile_conditions
                        .contains(&VolatileCondition::Protect)
                    {
                        target_pokemon
                            .volatile_conditions
                            .push(VolatileCondition::Protect);
                    }

                    events.push(BattleTurnEvent::ProtectStarted {
                        side,
                        active_slot,
                        move_id,
                    });
                    continue;
                }

                if let Some(stage_change) = user_stat_stage_change(move_data)
                    .or_else(|| target_stat_stage_change(move_data))
                {
                    let target_brought_slot =
                        self.sides[target.side.index()].on_field[target.slot.index()];
                    let target_team_slot =
                        self.sides[target.side.index()].brought[target_brought_slot.index()];
                    let target_pokemon =
                        &mut self.sides[target.side.index()].team.pokemon[target_team_slot.index()];
                    let before = target_pokemon.stat_stages;
                    apply_stage_change(&mut target_pokemon.stat_stages, stage_change);
                    let after = target_pokemon.stat_stages;

                    events.push(BattleTurnEvent::StatStagesChanged {
                        side,
                        active_slot,
                        move_id,
                        target_side: target.side,
                        target_slot: target.slot,
                        before,
                        after,
                    });
                    continue;
                }

                if let Some(status_condition) = target_status_condition(move_data) {
                    let target_brought_slot =
                        self.sides[target.side.index()].on_field[target.slot.index()];
                    let target_team_slot =
                        self.sides[target.side.index()].brought[target_brought_slot.index()];
                    let target_pokemon =
                        &mut self.sides[target.side.index()].team.pokemon[target_team_slot.index()];
                    if target_pokemon.status_condition.is_none() {
                        target_pokemon.status_condition = Some(status_condition.clone());
                        events.push(BattleTurnEvent::StatusConditionApplied {
                            side,
                            active_slot,
                            move_id,
                            target_side: target.side,
                            target_slot: target.slot,
                            status_condition,
                        });
                    }
                    continue;
                }

                if move_grants_rest(move_data) {
                    let target_brought_slot =
                        self.sides[target.side.index()].on_field[target.slot.index()];
                    let target_team_slot =
                        self.sides[target.side.index()].brought[target_brought_slot.index()];
                    let target_pokemon =
                        &mut self.sides[target.side.index()].team.pokemon[target_team_slot.index()];
                    let hp_before = target_pokemon.current_hp;
                    let needs_healing = target_pokemon.current_hp < target_pokemon.max_hp;
                    let had_status = target_pokemon.status_condition.is_some();

                    if needs_healing || had_status {
                        target_pokemon.current_hp = target_pokemon.max_hp;
                        if needs_healing {
                            events.push(BattleTurnEvent::PokemonHealed {
                                side,
                                active_slot,
                                move_id,
                                target_side: target.side,
                                target_slot: target.slot,
                                hp_before,
                                hp_after: target_pokemon.current_hp,
                            });
                        }

                        let status_condition = StatusCondition::Sleep { turns_remaining: 2 };
                        target_pokemon.status_condition = Some(status_condition.clone());
                        events.push(BattleTurnEvent::StatusConditionApplied {
                            side,
                            active_slot,
                            move_id,
                            target_side: target.side,
                            target_slot: target.slot,
                            status_condition,
                        });
                    }
                    continue;
                }

                if let Some((heal_numerator, heal_denominator)) =
                    recovery_fraction(move_data, self.weather.as_ref())
                {
                    let target_brought_slot =
                        self.sides[target.side.index()].on_field[target.slot.index()];
                    let target_team_slot =
                        self.sides[target.side.index()].brought[target_brought_slot.index()];
                    let target_pokemon =
                        &mut self.sides[target.side.index()].team.pokemon[target_team_slot.index()];
                    let hp_before = target_pokemon.current_hp;
                    let heal_amount = ((u32::from(target_pokemon.max_hp) * heal_numerator)
                        / heal_denominator) as u16;
                    target_pokemon.current_hp = target_pokemon
                        .current_hp
                        .saturating_add(heal_amount)
                        .min(target_pokemon.max_hp);
                    let hp_after = target_pokemon.current_hp;

                    events.push(BattleTurnEvent::PokemonHealed {
                        side,
                        active_slot,
                        move_id,
                        target_side: target.side,
                        target_slot: target.slot,
                        hp_before,
                        hp_after,
                    });
                    continue;
                }

                let target_brought_slot =
                    self.sides[target.side.index()].on_field[target.slot.index()];
                let target_team_slot =
                    self.sides[target.side.index()].brought[target_brought_slot.index()];
                let applied_damage = self.mechanics.damage_for_roll(
                    self.move_context_with_critical_hit(
                        side,
                        active_slot,
                        move_id,
                        target.side,
                        target.slot,
                        is_critical_hit,
                    )?,
                    damage_rolls[side.index()][active_slot.index()],
                );
                let target_pokemon =
                    &mut self.sides[target.side.index()].team.pokemon[target_team_slot.index()];
                let target_hp_before = target_pokemon.current_hp;
                target_pokemon.current_hp = target_pokemon.current_hp.saturating_sub(applied_damage);
                let target_hp_after = target_pokemon.current_hp;

                events.push(BattleTurnEvent::MoveUsed {
                    side,
                    active_slot,
                    move_id,
                    target_side: target.side,
                    target_slot: target.slot,
                    outcome,
                    target_hp_before,
                    target_hp_after,
                });

                if target_hp_after == 0 {
                    self.pending_forced_switches[target.side.index()][target.slot.index()] = true;
                    events.push(BattleTurnEvent::Fainted {
                        side: target.side,
                        team_slot: target_team_slot,
                    });
                }
            }
        }

        if let Some(weather) = self.weather.clone() {
            self.apply_weather_residual(&weather, &mut events)?;
        }
        self.apply_status_residuals(&mut events)?;
        if !terrain_set_this_turn {
            self.terrain = decrement_terrain(self.terrain.clone());
        }
        if !weather_set_this_turn {
            self.weather = decrement_weather(self.weather.clone());
        }
        self.clear_turn_volatiles();

        self.turn = self.turn.saturating_add(1);
        self.clear_pending_actions();

        Ok(ResolvedTurn {
            turn: self.turn,
            events,
        })
    }

    fn move_order(&self) -> Vec<QueuedMoveAction> {
        let mut ordered = Vec::new();

        for side in Side::ALL {
            for active_index in 0..self.style.active_slots() {
                let active_slot = FieldSlot::new(active_index);
                if let Some(BattleAction::UseMove {
                    move_id,
                    target_slot,
                    ..
                }) = self.pending_actions[side.index()][active_index].clone()
                {
                    ordered.push(QueuedMoveAction {
                        side,
                        active_slot,
                        move_id,
                        target_slot,
                        priority: self.action_priority(side, active_slot).unwrap_or(0),
                        speed: self.active_speed(side, active_slot).unwrap_or(0),
                    });
                }
            }
        }

        ordered.sort_by(|left, right| {
            right
                .priority
                .cmp(&left.priority)
                .then_with(|| right.speed.cmp(&left.speed))
                .then_with(|| left.side.index().cmp(&right.side.index()))
                .then_with(|| left.active_slot.index().cmp(&right.active_slot.index()))
        });

        ordered
    }

    fn action_priority(&self, side: Side, active_slot: FieldSlot) -> Result<i8, BattleStateError> {
        match self.pending_actions[side.index()][active_slot.index()]
            .as_ref()
            .ok_or(BattleStateError::ActionsNotReady)?
        {
            BattleAction::UseMove { move_id, .. } => Ok(find_move(&self.snapshot, *move_id)
                .map(|move_data| move_data.priority)
                .unwrap_or(0)),
            BattleAction::Switch { .. } => Ok(0),
        }
    }

    fn active_speed(&self, side: Side, active_slot: FieldSlot) -> Result<u16, BattleStateError> {
        let pokemon = self.active_pokemon(side, active_slot)?;
        Ok(effective_speed(pokemon))
    }

    fn apply_weather_residual(
        &mut self,
        weather: &Weather,
        events: &mut Vec<BattleTurnEvent>,
    ) -> Result<(), BattleStateError> {
        for side in Side::ALL {
            for active_index in 0..self.style.active_slots() {
                let active_slot = FieldSlot::new(active_index);
                let team_slot = self.active_team_slot(side, active_slot)?;
                let pokemon = self.active_pokemon(side, active_slot)?;
                if pokemon.current_hp == 0 {
                    continue;
                }
                if weather_damage_percent(self.snapshot_pokemon(pokemon.pokemon_id)?, weather) == 0
                {
                    continue;
                }

                let residual = (pokemon.max_hp / 16).max(1);
                let target = &mut self.sides[side.index()].team.pokemon[team_slot.index()];
                let hp_before = target.current_hp;
                target.current_hp = target.current_hp.saturating_sub(residual);
                let hp_after = target.current_hp;
                events.push(BattleTurnEvent::WeatherDamage {
                    side,
                    active_slot,
                    team_slot,
                    weather: weather.clone(),
                    hp_before,
                    hp_after,
                });
                if hp_after == 0 {
                    self.pending_forced_switches[side.index()][active_slot.index()] = true;
                    events.push(BattleTurnEvent::Fainted { side, team_slot });
                }
            }
        }

        Ok(())
    }

    fn apply_status_residuals(
        &mut self,
        events: &mut Vec<BattleTurnEvent>,
    ) -> Result<(), BattleStateError> {
        for side in Side::ALL {
            for active_index in 0..self.style.active_slots() {
                let active_slot = FieldSlot::new(active_index);
                let team_slot = self.active_team_slot(side, active_slot)?;
                let pokemon = self.active_pokemon(side, active_slot)?;
                if pokemon.current_hp == 0 {
                    continue;
                }

                let Some(status_condition) = pokemon.status_condition.clone() else {
                    continue;
                };
                let Some(damage_numerator) = status_damage_numerator(&status_condition) else {
                    continue;
                };

                let residual = ((u32::from(pokemon.max_hp) * damage_numerator) / 16) as u16;
                let residual = residual.max(1);
                let target = &mut self.sides[side.index()].team.pokemon[team_slot.index()];
                let hp_before = target.current_hp;
                target.current_hp = target.current_hp.saturating_sub(residual);
                let hp_after = target.current_hp;
                target.status_condition = advance_status_after_residual(&status_condition);

                events.push(BattleTurnEvent::StatusConditionDamage {
                    side,
                    active_slot,
                    team_slot,
                    status_condition,
                    hp_before,
                    hp_after,
                });
                if hp_after == 0 {
                    self.pending_forced_switches[side.index()][active_slot.index()] = true;
                    events.push(BattleTurnEvent::Fainted { side, team_slot });
                }
            }
        }

        Ok(())
    }

    fn has_protect(&self, side: Side, slot: FieldSlot) -> Result<bool, BattleStateError> {
        let team_slot = self.active_team_slot(side, slot)?;
        Ok(self.sides[side.index()].team.pokemon[team_slot.index()]
            .volatile_conditions
            .contains(&VolatileCondition::Protect))
    }

    fn clear_turn_volatiles(&mut self) {
        for side in Side::ALL {
            for pokemon in &mut self.sides[side.index()].team.pokemon {
                pokemon
                    .volatile_conditions
                    .retain(|condition| !matches!(condition, VolatileCondition::Protect));
            }
        }
    }

    fn status_allows_action(
        &mut self,
        side: Side,
        active_slot: FieldSlot,
        status_roll: u8,
    ) -> Result<bool, BattleStateError> {
        let team_slot = self.active_team_slot(side, active_slot)?;
        let pokemon = &mut self.sides[side.index()].team.pokemon[team_slot.index()];

        match pokemon.status_condition.clone() {
            Some(StatusCondition::Sleep { turns_remaining }) if turns_remaining > 1 => {
                pokemon.status_condition = Some(StatusCondition::Sleep {
                    turns_remaining: turns_remaining - 1,
                });
                Ok(false)
            }
            Some(StatusCondition::Sleep { .. }) => {
                pokemon.status_condition = None;
                Ok(true)
            }
            Some(StatusCondition::Freeze) if status_roll <= 20 => {
                pokemon.status_condition = None;
                Ok(true)
            }
            Some(StatusCondition::Freeze) => Ok(false),
            Some(StatusCondition::Paralysis) => Ok(status_roll > 25),
            _ => Ok(true),
        }
    }
}

fn effective_speed(pokemon: &BattlePokemon) -> u16 {
    let speed = calculate_non_hp_stat(
        nonzero_or(pokemon.base_stats.speed, 100),
        pokemon.ivs.speed,
        pokemon.evs.speed,
        pokemon.level,
    );
    let modified = apply_stage(u32::from(speed), pokemon.stat_stages.speed);
    let modified = if matches!(pokemon.status_condition, Some(StatusCondition::Paralysis)) {
        (modified / 4).max(1)
    } else {
        modified
    };
    saturate_u16(modified)
}

fn move_has_no_effect(context: &MoveContext<'_>) -> bool {
    rp_pokemon::combined_type_modifier_percent(
        context.snapshot,
        context.move_data.move_type,
        context.defender.dex,
    ) == 0
}

fn move_misses(accuracy: crate::Accuracy, roll: u8) -> bool {
    match accuracy.percent {
        Some(0) => true,
        Some(percent) => roll > percent,
        None => false,
    }
}

fn terrain_from_move_effect(move_data: &rp_pokemon::MoveData) -> Option<Terrain> {
    let effect = move_data.short_effect.as_deref()?.to_ascii_lowercase();
    if !effect_sets_terrain(&effect) {
        return None;
    }

    if effect.contains("electric terrain") {
        Some(Terrain::Electric { turns_remaining: 5 })
    } else if effect.contains("grassy terrain") {
        Some(Terrain::Grassy { turns_remaining: 5 })
    } else if effect.contains("misty terrain") {
        Some(Terrain::Misty { turns_remaining: 5 })
    } else if effect.contains("psychic terrain") {
        Some(Terrain::Psychic { turns_remaining: 5 })
    } else {
        None
    }
}

fn effect_sets_terrain(effect: &str) -> bool {
    effect.contains("for 5 turns")
        || effect.contains("summons")
        || effect.contains("becomes")
        || effect.contains("changes the terrain")
}

fn weather_from_move_effect(move_data: &rp_pokemon::MoveData) -> Option<Weather> {
    let effect = move_data.short_effect.as_deref()?.to_ascii_lowercase();
    if !effect_sets_weather(&effect) {
        return None;
    }

    if effect.contains("rain") {
        Some(Weather::Rain { turns_remaining: 5 })
    } else if effect.contains("harsh sunlight") || effect.contains("sunlight") {
        Some(Weather::HarshSunlight { turns_remaining: 5 })
    } else if effect.contains("sandstorm") {
        Some(Weather::Sandstorm { turns_remaining: 5 })
    } else if effect.contains("hail") {
        Some(Weather::Hail { turns_remaining: 5 })
    } else if effect.contains("snow") {
        Some(Weather::Snow { turns_remaining: 5 })
    } else {
        None
    }
}

fn effect_sets_weather(effect: &str) -> bool {
    effect.contains("for 5 turns")
        || effect.contains("summons")
        || effect.contains("becomes")
        || effect.contains("changes the weather")
}

fn weather_damage_percent(pokemon: &rp_pokemon::PokemonData, weather: &Weather) -> u16 {
    match weather {
        Weather::Sandstorm { .. } if sandstorm_resistant(pokemon) => 0,
        Weather::Sandstorm { .. } => 100,
        Weather::Hail { .. } if hail_resistant(pokemon) => 0,
        Weather::Hail { .. } => 100,
        _ => 0,
    }
}

fn status_damage_numerator(status_condition: &StatusCondition) -> Option<u32> {
    match status_condition {
        StatusCondition::Burn | StatusCondition::Poison => Some(1),
        StatusCondition::Toxic { counter } => Some(u32::from(*counter).max(1)),
        StatusCondition::Freeze | StatusCondition::Paralysis | StatusCondition::Sleep { .. } => {
            None
        }
    }
}

fn validate_status_rolls_per_slot(status_rolls: [[u8; 2]; 2]) -> Result<(), BattleStateError> {
    for side in Side::ALL {
        for active_index in 0..2 {
            let roll = status_rolls[side.index()][active_index];
            if !(1..=100).contains(&roll) {
                return Err(BattleStateError::InvalidAccuracyRoll {
                    side,
                    roll,
                });
            }
        }
    }

    Ok(())
}

fn validate_damage_rolls_per_slot(
    generation: Generation,
    damage_rolls: [[u16; 2]; 2],
) -> Result<(), BattleStateError> {
    let range = match generation {
        Generation::Gen1 | Generation::Gen2 => 217..=255,
        Generation::Gen3
        | Generation::Gen4
        | Generation::Gen5
        | Generation::Gen6
        | Generation::Gen7
        | Generation::Gen8
        | Generation::Gen9 => 85..=100,
    };

    for side in Side::ALL {
        for active_index in 0..2 {
            let roll = damage_rolls[side.index()][active_index];
            if !range.contains(&roll) {
                return Err(BattleStateError::InvalidAccuracyRoll {
                    side,
                    roll: roll as u8,
                });
            }
        }
    }

    Ok(())
}

fn default_damage_rolls(generation: Generation) -> [[u16; 2]; 2] {
    let roll = match generation {
        Generation::Gen1 | Generation::Gen2 => 255,
        Generation::Gen3
        | Generation::Gen4
        | Generation::Gen5
        | Generation::Gen6
        | Generation::Gen7
        | Generation::Gen8
        | Generation::Gen9 => 100,
    };
    [[roll, roll], [roll, roll]]
}

fn advance_status_after_residual(status_condition: &StatusCondition) -> Option<StatusCondition> {
    match status_condition {
        StatusCondition::Toxic { counter } => Some(StatusCondition::Toxic {
            counter: counter.saturating_add(1),
        }),
        _ => Some(status_condition.clone()),
    }
}

fn move_grants_protect(move_data: &rp_pokemon::MoveData) -> bool {
    if move_data.target_key != "user" {
        return false;
    }

    let move_name = move_data.name.to_ascii_lowercase();
    if move_name == "protect" {
        return true;
    }

    move_data
        .short_effect
        .as_deref()
        .map(|effect| effect.to_ascii_lowercase())
        .is_some_and(|effect| effect.contains("evade all attacks this turn"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StageChangeKind {
    Attack,
    Defense,
    SpecialAttack,
    SpecialDefense,
    Speed,
    Accuracy,
    Evasion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StageChange {
    kind: StageChangeKind,
    amount: i8,
}

fn user_stat_stage_change(move_data: &rp_pokemon::MoveData) -> Option<StageChange> {
    if move_data.target_key != "user" || move_data.power.unwrap_or(0) != 0 {
        return None;
    }

    parse_stage_change_from_effect(move_data.short_effect.as_deref()?, "raises the user's ", 1)
}

fn target_stat_stage_change(move_data: &rp_pokemon::MoveData) -> Option<StageChange> {
    if move_data.target_key == "user" || move_data.power.unwrap_or(0) != 0 {
        return None;
    }

    parse_stage_change_from_effect(
        move_data.short_effect.as_deref()?,
        "lowers the target's ",
        -1,
    )
}

fn parse_stage_change_from_effect(effect: &str, prefix: &str, sign: i8) -> Option<StageChange> {
    let effect = effect.to_ascii_lowercase();
    if !effect.starts_with(prefix) {
        return None;
    }

    let amount = if effect.contains(" by 3 stages") {
        3 * sign
    } else if effect.contains(" by 2 stages") {
        2 * sign
    } else if effect.contains(" by 1 stage") {
        sign
    } else {
        return None;
    };

    let kind = if effect.contains("special attack") {
        StageChangeKind::SpecialAttack
    } else if effect.contains("special defense") {
        StageChangeKind::SpecialDefense
    } else if effect.contains("attack") {
        StageChangeKind::Attack
    } else if effect.contains("defense") {
        StageChangeKind::Defense
    } else if effect.contains("speed") {
        StageChangeKind::Speed
    } else if effect.contains("accuracy") {
        StageChangeKind::Accuracy
    } else if effect.contains("evasion") {
        StageChangeKind::Evasion
    } else {
        return None;
    };

    Some(StageChange { kind, amount })
}

fn target_status_condition(move_data: &rp_pokemon::MoveData) -> Option<StatusCondition> {
    if move_data.target_key == "user" || move_data.power.unwrap_or(0) != 0 {
        return None;
    }

    let effect = move_data.short_effect.as_deref()?.to_ascii_lowercase();
    if effect.starts_with("badly poisons the target") {
        Some(StatusCondition::Toxic { counter: 1 })
    } else if effect.starts_with("poisons the target") {
        Some(StatusCondition::Poison)
    } else if effect.starts_with("burns the target") {
        Some(StatusCondition::Burn)
    } else if effect.starts_with("paralyzes the target") {
        Some(StatusCondition::Paralysis)
    } else {
        None
    }
}

fn move_grants_rest(move_data: &rp_pokemon::MoveData) -> bool {
    if move_data.target_key != "user" || move_data.power.unwrap_or(0) != 0 {
        return false;
    }

    let move_name = move_data.name.to_ascii_lowercase();
    if move_name == "rest" {
        return true;
    }

    move_data
        .short_effect
        .as_deref()
        .map(|effect| effect.to_ascii_lowercase())
        .is_some_and(|effect| {
            effect.contains("sleeps for 2 turns") && effect.contains("fully healed")
        })
}

fn apply_stage_change(stat_stages: &mut StatStages, change: StageChange) {
    match change.kind {
        StageChangeKind::Attack => {
            stat_stages.attack = stat_stages
                .attack
                .saturating_add(change.amount)
                .clamp(-6, 6)
        }
        StageChangeKind::Defense => {
            stat_stages.defense = stat_stages
                .defense
                .saturating_add(change.amount)
                .clamp(-6, 6)
        }
        StageChangeKind::SpecialAttack => {
            stat_stages.special_attack = stat_stages
                .special_attack
                .saturating_add(change.amount)
                .clamp(-6, 6)
        }
        StageChangeKind::SpecialDefense => {
            stat_stages.special_defense = stat_stages
                .special_defense
                .saturating_add(change.amount)
                .clamp(-6, 6)
        }
        StageChangeKind::Speed => {
            stat_stages.speed = stat_stages.speed.saturating_add(change.amount).clamp(-6, 6)
        }
        StageChangeKind::Accuracy => {
            stat_stages.accuracy = stat_stages
                .accuracy
                .saturating_add(change.amount)
                .clamp(-6, 6)
        }
        StageChangeKind::Evasion => {
            stat_stages.evasion = stat_stages
                .evasion
                .saturating_add(change.amount)
                .clamp(-6, 6)
        }
    }
}

fn recovery_fraction(
    move_data: &rp_pokemon::MoveData,
    weather: Option<&Weather>,
) -> Option<(u32, u32)> {
    let effect = move_data.short_effect.as_deref()?.to_ascii_lowercase();
    if !effect.contains("heals") && !effect.contains("restores") {
        return None;
    }

    let move_name = move_data.name.to_ascii_lowercase();
    if move_name == "moonlight" || move_name == "morning sun" || move_name == "synthesis" {
        return Some(match weather {
            Some(Weather::HarshSunlight { .. }) => (2, 3),
            Some(Weather::Rain { .. })
            | Some(Weather::Sandstorm { .. })
            | Some(Weather::Hail { .. })
            | Some(Weather::Snow { .. }) => (1, 4),
            None => (1, 2),
        });
    }

    if effect.contains("50% of its max hp") || effect.contains("half of its max hp") {
        Some((1, 2))
    } else {
        None
    }
}

fn sandstorm_resistant(pokemon: &rp_pokemon::PokemonData) -> bool {
    pokemon.primary_type == rp_pokemon::Type::Rock
        || pokemon.primary_type == rp_pokemon::Type::Ground
        || pokemon.primary_type == rp_pokemon::Type::Steel
        || matches!(
            pokemon.secondary_type,
            Some(rp_pokemon::Type::Rock | rp_pokemon::Type::Ground | rp_pokemon::Type::Steel)
        )
}

fn hail_resistant(pokemon: &rp_pokemon::PokemonData) -> bool {
    pokemon.primary_type == rp_pokemon::Type::Ice
        || pokemon.secondary_type == Some(rp_pokemon::Type::Ice)
}

fn decrement_terrain(terrain: Option<Terrain>) -> Option<Terrain> {
    match terrain {
        Some(Terrain::Electric { turns_remaining }) if turns_remaining > 1 => {
            Some(Terrain::Electric {
                turns_remaining: turns_remaining - 1,
            })
        }
        Some(Terrain::Grassy { turns_remaining }) if turns_remaining > 1 => Some(Terrain::Grassy {
            turns_remaining: turns_remaining - 1,
        }),
        Some(Terrain::Misty { turns_remaining }) if turns_remaining > 1 => Some(Terrain::Misty {
            turns_remaining: turns_remaining - 1,
        }),
        Some(Terrain::Psychic { turns_remaining }) if turns_remaining > 1 => {
            Some(Terrain::Psychic {
                turns_remaining: turns_remaining - 1,
            })
        }
        Some(_) | None => None,
    }
}

fn decrement_weather(weather: Option<Weather>) -> Option<Weather> {
    match weather {
        Some(Weather::Rain { turns_remaining }) if turns_remaining > 1 => Some(Weather::Rain {
            turns_remaining: turns_remaining - 1,
        }),
        Some(Weather::HarshSunlight { turns_remaining }) if turns_remaining > 1 => {
            Some(Weather::HarshSunlight {
                turns_remaining: turns_remaining - 1,
            })
        }
        Some(Weather::Sandstorm { turns_remaining }) if turns_remaining > 1 => {
            Some(Weather::Sandstorm {
                turns_remaining: turns_remaining - 1,
            })
        }
        Some(Weather::Hail { turns_remaining }) if turns_remaining > 1 => Some(Weather::Hail {
            turns_remaining: turns_remaining - 1,
        }),
        Some(Weather::Snow { turns_remaining }) if turns_remaining > 1 => Some(Weather::Snow {
            turns_remaining: turns_remaining - 1,
        }),
        Some(_) | None => None,
    }
}

fn validate_accuracy_rolls_per_slot(accuracy_rolls: [[u8; 2]; 2]) -> Result<(), BattleStateError> {
    for side in Side::ALL {
        for roll in accuracy_rolls[side.index()] {
            if !(1..=100).contains(&roll) {
                return Err(BattleStateError::InvalidAccuracyRoll { side, roll });
            }
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct QueuedMoveAction {
    side: Side,
    active_slot: FieldSlot,
    move_id: rp_core::MoveId,
    target_slot: FieldSlot,
    priority: i8,
    speed: u16,
}

fn apply_stage(base: u32, stage: i8) -> u32 {
    apply_stage_ratio(base, stage).max(1)
}

fn apply_stage_ratio(base: u32, stage: i8) -> u32 {
    let clamped = stage.clamp(-6, 6);
    let (num, den) = if clamped >= 0 {
        (u32::from((2 + clamped) as u8), 2)
    } else {
        (2, u32::from((2 + (-clamped)) as u8))
    };
    (base * num) / den
}

fn nonzero_or(value: u16, fallback: u16) -> u16 {
    if value == 0 {
        fallback
    } else {
        value
    }
}

fn saturate_u16(value: u32) -> u16 {
    u16::try_from(value).unwrap_or(u16::MAX)
}
