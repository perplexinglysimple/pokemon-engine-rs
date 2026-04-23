use super::{
    validation::find_move, BattleAction, BattleState, BattleStateError, BroughtSlot, FieldSlot,
    Side,
};
use crate::mechanics::BattleMechanics;

impl<M: BattleMechanics> BattleState<M> {
    pub fn legal_actions(&self, side: Side) -> Result<Vec<BattleAction>, BattleStateError> {
        self.validate_side_index(side)?;
        let switch_targets: Vec<_> = (0..self.sides[side.index()].brought.len())
            .map(BroughtSlot::new)
            .filter(|&target| self.validate_switch_target(side, target).is_ok())
            .collect();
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
        let switch_targets: Vec<_> = (0..self.sides[side.index()].brought.len())
            .map(BroughtSlot::new)
            .filter(|&target| self.validate_switch_target(side, target).is_ok())
            .collect();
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
            for move_id in active.move_ids.iter().copied() {
                let move_data = find_move(&self.snapshot, move_id)
                    .ok_or(BattleStateError::MissingMove { move_id })?;
                match move_data.target_key.as_str() {
                    "user" => {
                        actions.push(BattleAction::UseMove {
                            active_slot,
                            move_id,
                            target_slot: active_slot,
                        });
                    }
                    "user-or-ally" => {
                        for target_index in 0..self.style.active_slots() {
                            let target_slot = FieldSlot::new(target_index);
                            if self.active_pokemon(side, target_slot)?.current_hp == 0 {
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
                        for target_index in 0..self.style.active_slots() {
                            let target_slot = FieldSlot::new(target_index);
                            if target_slot == active_slot
                                || self.active_pokemon(side, target_slot)?.current_hp == 0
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
                        if let Some(target_slot) = (0..self.style.active_slots())
                            .map(FieldSlot::new)
                            .find(|slot| {
                                *slot != active_slot
                                    && self
                                        .active_pokemon(side, *slot)
                                        .map(|pokemon| pokemon.current_hp > 0)
                                        .unwrap_or(false)
                            })
                        {
                            actions.push(BattleAction::UseMove {
                                active_slot,
                                move_id,
                                target_slot,
                            });
                        }
                    }
                    "users-field" => {
                        actions.push(BattleAction::UseMove {
                            active_slot,
                            move_id,
                            target_slot: FieldSlot::new(0),
                        });
                    }
                    "entire-field" => {
                        actions.push(BattleAction::UseMove {
                            active_slot,
                            move_id,
                            target_slot: FieldSlot::new(0),
                        });
                    }
                    "opponents-field" => {
                        actions.push(BattleAction::UseMove {
                            active_slot,
                            move_id,
                            target_slot: FieldSlot::new(0),
                        });
                    }
                    "all-pokemon" | "all-other-pokemon" => {
                        actions.push(BattleAction::UseMove {
                            active_slot,
                            move_id,
                            target_slot: FieldSlot::new(0),
                        });
                    }
                    "all-opponents" => {
                        let target_side = side.opponent();
                        if let Some(target_slot) = (0..self.style.active_slots())
                            .map(FieldSlot::new)
                            .find(|slot| {
                                self.active_pokemon(target_side, *slot)
                                    .map(|pokemon| pokemon.current_hp > 0)
                                    .unwrap_or(false)
                            })
                        {
                            actions.push(BattleAction::UseMove {
                                active_slot,
                                move_id,
                                target_slot,
                            });
                        }
                    }
                    _ => {
                        let target_side = side.opponent();
                        for target_index in 0..self.style.active_slots() {
                            let target_slot = FieldSlot::new(target_index);
                            if self.active_pokemon(target_side, target_slot)?.current_hp == 0 {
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
