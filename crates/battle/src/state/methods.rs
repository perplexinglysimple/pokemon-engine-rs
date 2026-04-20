use rp_pokemon::{calculate_non_hp_stat, DexSnapshot};

use super::{
    validation::{find_move, find_pokemon, normalize_side_setup, validate_sides},
    BattleAction, BattlePokemon, BattleSide, BattleSideSetup, BattleState, BattleStateError,
    BattleStyle, BattleTeam, BattleTurnEvent, BroughtSlot, FieldSlot, ResolvedTurn, Side, TeamSlot,
    Terrain,
};
use crate::mechanics::{BattleMechanics, MoveContext, MoveContextPokemon};
use crate::reference::{ReferenceCase, ReferenceEngine, ReferenceMoveValidation};

impl<M: BattleMechanics> BattleState<M> {
    pub fn new(mechanics: M, style: BattleStyle) -> Self {
        let generation = mechanics.generation();
        let flavor = mechanics.flavor();
        let version_group = mechanics.version_group();

        Self {
            mechanics,
            generation,
            flavor,
            version_group,
            style,
            snapshot: DexSnapshot::default(),
            sides: [
                BattleSide {
                    team: BattleTeam::new(Vec::new()),
                    brought: Vec::new(),
                    on_field: Vec::new(),
                },
                BattleSide {
                    team: BattleTeam::new(Vec::new()),
                    brought: Vec::new(),
                    on_field: Vec::new(),
                },
            ],
            pending_actions: Vec::new(),
            turn: 0,
            terrain: None,
        }
    }

    pub fn from_teams(
        snapshot: DexSnapshot,
        mechanics: M,
        style: BattleStyle,
        left: BattleSideSetup,
        right: BattleSideSetup,
    ) -> Result<Self, BattleStateError> {
        let generation = mechanics.generation();
        let flavor = mechanics.flavor();
        let version_group = mechanics.version_group();
        let setups = [left, right];
        validate_sides(&snapshot, &version_group, style, &setups)?;
        let sides = [
            normalize_side_setup(setups[0].clone()),
            normalize_side_setup(setups[1].clone()),
        ];

        Ok(Self {
            mechanics,
            generation,
            flavor,
            version_group,
            style,
            snapshot,
            pending_actions: vec![
                vec![None; style.active_slots()],
                vec![None; style.active_slots()],
            ],
            sides,
            turn: 0,
            terrain: None,
        })
    }

    pub fn with_terrain(mut self, terrain: Terrain) -> Self {
        self.terrain = Some(terrain);
        self
    }

    pub fn team(&self, side: Side) -> Result<&BattleTeam, BattleStateError> {
        self.sides
            .get(side.index())
            .map(|setup| &setup.team)
            .ok_or(BattleStateError::InvalidSideIndex { side: side.index() })
    }

    pub fn brought_slots(&self, side: Side) -> Result<&[TeamSlot], BattleStateError> {
        self.sides
            .get(side.index())
            .map(|setup| setup.brought.as_slice())
            .ok_or(BattleStateError::InvalidSideIndex { side: side.index() })
    }

    pub fn active_brought_slots(&self, side: Side) -> Result<&[BroughtSlot], BattleStateError> {
        self.sides
            .get(side.index())
            .map(|setup| setup.on_field.as_slice())
            .ok_or(BattleStateError::InvalidSideIndex { side: side.index() })
    }

    pub fn brought_pokemon(
        &self,
        side: Side,
        brought_slot: BroughtSlot,
    ) -> Result<&BattlePokemon, BattleStateError> {
        self.validate_side_index(side)?;
        let setup = &self.sides[side.index()];
        let team_slot = setup
            .brought
            .get(brought_slot.index())
            .copied()
            .ok_or(BattleStateError::InvalidBroughtSlot { side, brought_slot })?;
        Ok(&setup.team.pokemon[team_slot.index()])
    }

    pub fn active_team_slot(
        &self,
        side: Side,
        field_slot: FieldSlot,
    ) -> Result<TeamSlot, BattleStateError> {
        self.validate_side_index(side)?;
        self.validate_active_slot(side, field_slot)?;
        let setup = &self.sides[side.index()];
        let brought_slot = setup.on_field[field_slot.index()];
        Ok(setup.brought[brought_slot.index()])
    }

    pub fn on_field(&self, side: Side) -> Result<Vec<&BattlePokemon>, BattleStateError> {
        let setup = self
            .sides
            .get(side.index())
            .ok_or(BattleStateError::InvalidSideIndex { side: side.index() })?;
        Ok(setup
            .on_field
            .iter()
            .map(|&brought_slot| {
                let team_slot = setup.brought[brought_slot.index()];
                &setup.team.pokemon[team_slot.index()]
            })
            .collect())
    }

    pub fn queue_action(
        &mut self,
        side: Side,
        action: BattleAction,
    ) -> Result<(), BattleStateError> {
        self.validate_side_index(side)?;

        let active_slot = match action {
            BattleAction::UseMove { active_slot, .. } => active_slot,
            BattleAction::Switch { active_slot, .. } => active_slot,
        };
        self.validate_active_slot(side, active_slot)?;

        match action.clone() {
            BattleAction::UseMove {
                active_slot,
                move_id,
            } => {
                let pokemon = self.active_pokemon(side, active_slot)?;
                if pokemon.current_hp == 0 {
                    return Err(BattleStateError::ActivePokemonFainted { side });
                }
                if !pokemon.move_ids.contains(&move_id) {
                    return Err(BattleStateError::MoveNotKnown {
                        pokemon_id: pokemon.pokemon_id,
                        move_id,
                    });
                }
            }
            BattleAction::Switch { target, .. } => self.validate_switch_target(side, target)?,
        }

        self.pending_actions[side.index()][active_slot.index()] = Some(action);
        Ok(())
    }

    pub fn clear_pending_actions(&mut self) {
        for side_actions in &mut self.pending_actions {
            for action in side_actions {
                *action = None;
            }
        }
    }

    pub fn actions_ready(&self) -> bool {
        self.pending_actions
            .iter()
            .all(|side_actions| side_actions.iter().all(Option::is_some))
    }

    pub fn resolve_turn(&mut self) -> Result<ResolvedTurn, BattleStateError> {
        if self.style != BattleStyle::Singles {
            return Err(BattleStateError::UnsupportedStyleForResolution);
        }
        if !self.actions_ready() {
            return Err(BattleStateError::ActionsNotReady);
        }

        let mut events = Vec::new();

        for side in Side::ALL {
            if let Some(BattleAction::Switch {
                active_slot,
                target,
            }) = self.pending_actions[side.index()][FieldSlot::new(0).index()].clone()
            {
                let from_brought_slot = self.sides[side.index()].on_field[active_slot.index()];
                let from_team_slot = self.sides[side.index()].brought[from_brought_slot.index()];
                let to_team_slot = self.sides[side.index()].brought[target.index()];
                self.sides[side.index()].on_field[active_slot.index()] = target;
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

        let move_order = self.move_order();

        for side in move_order {
            let Some(BattleAction::UseMove {
                active_slot,
                move_id,
            }) = self.pending_actions[side.index()][FieldSlot::new(0).index()].clone()
            else {
                continue;
            };

            if self.active_pokemon(side, active_slot)?.current_hp == 0 {
                continue;
            }

            let target_side = side.opponent();
            if self
                .active_pokemon(target_side, FieldSlot::new(0))?
                .current_hp
                == 0
            {
                continue;
            }

            let context = self.move_context(side, active_slot, move_id)?;
            let outcome = self.mechanics.move_outcome(context);

            let target_brought_slot =
                self.sides[target_side.index()].on_field[FieldSlot::new(0).index()];
            let target_team_slot =
                self.sides[target_side.index()].brought[target_brought_slot.index()];
            let target =
                &mut self.sides[target_side.index()].team.pokemon[target_team_slot.index()];
            let target_hp_before = target.current_hp;
            target.current_hp = target.current_hp.saturating_sub(outcome.damage.max);
            let target_hp_after = target.current_hp;

            events.push(BattleTurnEvent::MoveUsed {
                side,
                active_slot,
                move_id,
                target_side,
                outcome,
                target_hp_before,
                target_hp_after,
            });

            if target_hp_after == 0 {
                events.push(BattleTurnEvent::Fainted {
                    side: target_side,
                    team_slot: target_team_slot,
                });
            }
        }

        self.turn = self.turn.saturating_add(1);
        self.clear_pending_actions();

        Ok(ResolvedTurn {
            turn: self.turn,
            events,
        })
    }

    pub fn validate_move_against_reference<E: ReferenceEngine>(
        &self,
        reference: &E,
        side: Side,
        active_slot: FieldSlot,
        move_id: rp_core::MoveId,
    ) -> Result<ReferenceMoveValidation, BattleStateError> {
        self.validate_side_index(side)?;
        self.validate_active_slot(side, active_slot)?;

        let attacker = self.active_pokemon(side, active_slot)?;
        if !attacker.move_ids.contains(&move_id) {
            return Err(BattleStateError::MoveNotKnown {
                pokemon_id: attacker.pokemon_id,
                move_id,
            });
        }

        let defender_side = side.opponent();
        let attacker_team_slot = self.active_team_slot(side, active_slot)?;
        let defender_team_slot = self.active_team_slot(defender_side, FieldSlot::new(0))?;
        let attacker_id = attacker.pokemon_id;
        let defender_id = self
            .active_pokemon(defender_side, FieldSlot::new(0))?
            .pokemon_id;

        let local = self
            .move_context(side, active_slot, move_id)
            .map(|context| self.mechanics.move_outcome(context))?;
        let case = ReferenceCase {
            generation: self.generation,
            flavor: self.flavor,
            version_group: self.version_group.clone(),
            description: format!(
                "{:?}:{:?} uses {:?} into {:?}",
                side, attacker_id, move_id, defender_id
            ),
            attacker_side: side,
            attacker_field_slot: active_slot,
            attacker_team_slot,
            attacker_pokemon_id: attacker_id,
            defender_side,
            defender_team_slot,
            defender_pokemon_id: defender_id,
            move_id,
            terrain: self.terrain.clone(),
            expected: local,
        };
        let reference = reference.validate_move_case(&case);

        Ok(ReferenceMoveValidation {
            case,
            local,
            reference,
        })
    }

    fn validate_side_index(&self, side: Side) -> Result<(), BattleStateError> {
        if side.index() < self.sides.len() {
            Ok(())
        } else {
            Err(BattleStateError::InvalidSideIndex { side: side.index() })
        }
    }

    fn validate_active_slot(
        &self,
        side: Side,
        active_slot: FieldSlot,
    ) -> Result<(), BattleStateError> {
        if active_slot.index() < self.style.active_slots() {
            Ok(())
        } else {
            Err(BattleStateError::InvalidActiveSlot { side, active_slot })
        }
    }

    fn active_pokemon(
        &self,
        side: Side,
        active_slot: FieldSlot,
    ) -> Result<&BattlePokemon, BattleStateError> {
        let team_slot = self.active_team_slot(side, active_slot)?;
        Ok(&self.sides[side.index()].team.pokemon[team_slot.index()])
    }

    fn validate_switch_target(
        &self,
        side: Side,
        target: BroughtSlot,
    ) -> Result<(), BattleStateError> {
        let setup = &self.sides[side.index()];
        if target.index() >= setup.brought.len() {
            return Err(BattleStateError::InvalidSwitchTarget { side, target });
        }
        if setup.on_field.contains(&target) {
            return Err(BattleStateError::SwitchTargetAlreadyOnField { side, target });
        }
        let team_slot = setup.brought[target.index()];
        if setup.team.pokemon[team_slot.index()].current_hp == 0 {
            return Err(BattleStateError::SwitchTargetFainted { side, target });
        }
        Ok(())
    }

    fn move_context(
        &self,
        side: Side,
        active_slot: FieldSlot,
        move_id: rp_core::MoveId,
    ) -> Result<MoveContext<'_>, BattleStateError> {
        let attacker_battle = self.active_pokemon(side, active_slot)?;
        let defender_side = side.opponent();
        let defender_battle = self.active_pokemon(defender_side, FieldSlot::new(0))?;
        let attacker_dex = find_pokemon(&self.snapshot, attacker_battle.pokemon_id).ok_or(
            BattleStateError::MissingPokemon {
                pokemon_id: attacker_battle.pokemon_id,
            },
        )?;
        let defender_dex = find_pokemon(&self.snapshot, defender_battle.pokemon_id).ok_or(
            BattleStateError::MissingPokemon {
                pokemon_id: defender_battle.pokemon_id,
            },
        )?;
        let move_data =
            find_move(&self.snapshot, move_id).ok_or(BattleStateError::MissingMove { move_id })?;

        Ok(MoveContext {
            snapshot: &self.snapshot,
            attacker: MoveContextPokemon {
                side,
                dex: attacker_dex,
                battle: attacker_battle,
            },
            defender: MoveContextPokemon {
                side: defender_side,
                dex: defender_dex,
                battle: defender_battle,
            },
            move_data,
            terrain: self.terrain.as_ref(),
        })
    }

    fn move_order(&self) -> [Side; 2] {
        let left_speed = self
            .active_speed(Side::Left, FieldSlot::new(0))
            .unwrap_or(0);
        let right_speed = self
            .active_speed(Side::Right, FieldSlot::new(0))
            .unwrap_or(0);

        if right_speed > left_speed {
            [Side::Right, Side::Left]
        } else {
            [Side::Left, Side::Right]
        }
    }

    fn active_speed(&self, side: Side, active_slot: FieldSlot) -> Result<u16, BattleStateError> {
        let pokemon = self.active_pokemon(side, active_slot)?;
        Ok(effective_speed(pokemon))
    }
}

fn effective_speed(pokemon: &BattlePokemon) -> u16 {
    let speed = calculate_non_hp_stat(
        nonzero_or(pokemon.base_stats.speed, 100),
        pokemon.ivs.speed,
        pokemon.evs.speed,
        pokemon.level,
    );
    saturate_u16(apply_stage(u32::from(speed), pokemon.stat_stages.speed))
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
