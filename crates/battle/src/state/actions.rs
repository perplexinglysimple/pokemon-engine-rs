use super::{
    methods::struggle_move_id, validation::find_move, BattleAction, BattleState, BattleStateError,
    BroughtSlot, FieldSlot, Side,
};
use crate::mechanics::BattleMechanics;

impl<M: BattleMechanics> BattleState<M> {
    pub fn legal_actions(&self, side: Side) -> Result<Vec<BattleAction>, BattleStateError> {
        self.validate_side_index(side)?;
        if self.waiting_for_opponent_forced_switch(side)? {
            return Ok(Vec::new());
        }
        let switch_targets: Vec<_> = (0..self.sides[side.index()].brought.len())
            .map(BroughtSlot::new)
            .filter(|&target| self.validate_switch_target(side, target).is_ok())
            .collect();
        let forced_switch_slots = self.forced_switch_slots(side)?;
        if !forced_switch_slots.is_empty() {
            let mut actions = Vec::new();
            for active_slot in forced_switch_slots {
                actions.extend(switch_targets.iter().copied().map(|target| BattleAction::Switch {
                    active_slot,
                    target,
                }));
            }
            return Ok(actions);
        }
        let mut actions = Vec::new();

        for active_index in 0..self.style.active_slots() {
            let active_slot = FieldSlot::new(active_index);
            actions.extend(self.legal_actions_for_slot(side, active_slot, &switch_targets)?);
        }

        Ok(actions)
    }

    pub fn legal_action_sets(
        &self,
        side: Side,
    ) -> Result<Vec<Vec<BattleAction>>, BattleStateError> {
        self.validate_side_index(side)?;
        if self.waiting_for_opponent_forced_switch(side)? {
            return Ok(Vec::new());
        }
        let switch_targets: Vec<_> = (0..self.sides[side.index()].brought.len())
            .map(BroughtSlot::new)
            .filter(|&target| self.validate_switch_target(side, target).is_ok())
            .collect();
        let forced_switch_slots = self.forced_switch_slots(side)?;
        if !forced_switch_slots.is_empty() {
            let per_slot_actions: Vec<Vec<BattleAction>> = forced_switch_slots
                .into_iter()
                .map(|active_slot| {
                    switch_targets
                        .iter()
                        .copied()
                        .map(|target| BattleAction::Switch { active_slot, target })
                        .collect()
                })
                .collect();
            let mut action_sets = Vec::new();
            let mut current = Vec::new();
            collect_legal_action_sets(&per_slot_actions, &mut current, &mut action_sets);
            return Ok(action_sets);
        }
        let mut per_slot_actions = Vec::new();

        for active_index in 0..self.style.active_slots() {
            let active_slot = FieldSlot::new(active_index);
            per_slot_actions.push(self.legal_actions_for_slot(
                side,
                active_slot,
                &switch_targets,
            )?);
        }

        let mut action_sets = Vec::new();
        let mut current = Vec::new();
        collect_legal_action_sets(&per_slot_actions, &mut current, &mut action_sets);
        Ok(action_sets)
    }

    fn legal_actions_for_slot(
        &self,
        side: Side,
        active_slot: FieldSlot,
        switch_targets: &[BroughtSlot],
    ) -> Result<Vec<BattleAction>, BattleStateError> {
        let active = self.active_pokemon(side, active_slot)?;
        let mut actions = Vec::new();
        if active.current_hp > 0 {
            for (move_index, move_id) in active.move_ids.iter().copied().enumerate() {
                if active.move_pp.get(move_index).copied().unwrap_or(0) == 0 {
                    continue;
                }
                let move_data = find_move(&self.snapshot, move_id)
                    .ok_or(BattleStateError::MissingMove { move_id })?;
                append_move_actions(self, &mut actions, side, active_slot, move_id, move_data)?;
            }
            if actions.is_empty() {
                if let Some(move_id) = struggle_move_id(&self.snapshot) {
                    let move_data = find_move(&self.snapshot, move_id)
                        .ok_or(BattleStateError::MissingMove { move_id })?;
                    append_move_actions(self, &mut actions, side, active_slot, move_id, move_data)?;
                }
            }
        }

        actions.extend(
            switch_targets
                .iter()
                .copied()
                .map(|target| BattleAction::Switch {
                    active_slot,
                    target,
                }),
        );

        Ok(actions)
    }
}

fn append_move_actions<M: BattleMechanics>(
    battle: &BattleState<M>,
    actions: &mut Vec<BattleAction>,
    side: Side,
    active_slot: FieldSlot,
    move_id: rp_core::MoveId,
    move_data: &rp_pokemon::MoveData,
) -> Result<(), BattleStateError> {
    match move_data.target_key.as_str() {
        "user" => {
            actions.push(BattleAction::UseMove {
                active_slot,
                move_id,
                target_slot: active_slot,
            });
        }
        "user-or-ally" => {
            for target_index in 0..battle.style.active_slots() {
                let target_slot = FieldSlot::new(target_index);
                if battle.active_pokemon(side, target_slot)?.current_hp == 0 {
                    continue;
                }
                actions.push(BattleAction::UseMove {
                    active_slot,
                    move_id,
                    target_slot,
                });
            }
        }
        "ally" => {
            for target_index in 0..battle.style.active_slots() {
                let target_slot = FieldSlot::new(target_index);
                if target_slot == active_slot || battle.active_pokemon(side, target_slot)?.current_hp == 0
                {
                    continue;
                }
                actions.push(BattleAction::UseMove {
                    active_slot,
                    move_id,
                    target_slot,
                });
            }
        }
        "user-and-allies" => {
            actions.push(BattleAction::UseMove {
                active_slot,
                move_id,
                target_slot: active_slot,
            });
        }
        "all-allies" => {
            if let Some(target_slot) = (0..battle.style.active_slots()).map(FieldSlot::new).find(
                |slot| {
                    *slot != active_slot
                        && battle
                            .active_pokemon(side, *slot)
                            .map(|pokemon| pokemon.current_hp > 0)
                            .unwrap_or(false)
                },
            ) {
                actions.push(BattleAction::UseMove {
                    active_slot,
                    move_id,
                    target_slot,
                });
            }
        }
        "users-field" | "entire-field" | "opponents-field" | "all-pokemon" | "all-other-pokemon" => {
            actions.push(BattleAction::UseMove {
                active_slot,
                move_id,
                target_slot: FieldSlot::new(0),
            });
        }
        "all-opponents" => {
            let target_side = side.opponent();
            if let Some(target_slot) = (0..battle.style.active_slots()).map(FieldSlot::new).find(
                |slot| {
                    battle
                        .active_pokemon(target_side, *slot)
                        .map(|pokemon| pokemon.current_hp > 0)
                        .unwrap_or(false)
                },
            ) {
                actions.push(BattleAction::UseMove {
                    active_slot,
                    move_id,
                    target_slot,
                });
            }
        }
        _ => {
            let target_side = side.opponent();
            for target_index in 0..battle.style.active_slots() {
                let target_slot = FieldSlot::new(target_index);
                if battle.active_pokemon(target_side, target_slot)?.current_hp == 0 {
                    continue;
                }
                actions.push(BattleAction::UseMove {
                    active_slot,
                    move_id,
                    target_slot,
                });
            }
        }
    }

    Ok(())
}

fn collect_legal_action_sets(
    per_slot_actions: &[Vec<BattleAction>],
    current: &mut Vec<BattleAction>,
    action_sets: &mut Vec<Vec<BattleAction>>,
) {
    if current.len() == per_slot_actions.len() {
        action_sets.push(current.clone());
        return;
    }

    for action in &per_slot_actions[current.len()] {
        if action_conflicts_with_selected(action, current) {
            continue;
        }
        current.push(action.clone());
        collect_legal_action_sets(per_slot_actions, current, action_sets);
        current.pop();
    }
}

fn action_conflicts_with_selected(action: &BattleAction, selected: &[BattleAction]) -> bool {
    match action {
        BattleAction::Switch { target, .. } => selected.iter().any(|selected_action| {
            matches!(
                selected_action,
                BattleAction::Switch {
                    target: selected_target,
                    ..
                } if selected_target == target
            )
        }),
        BattleAction::UseMove { .. } => false,
    }
}
