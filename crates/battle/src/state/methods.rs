use rp_pokemon::DexSnapshot;

use super::{
    validation::{find_move, find_pokemon, normalize_side_setup, validate_sides},
    BattleAction, BattlePokemon, BattleSide, BattleSideSetup, BattleState, BattleStateError,
    BattleStyle, BattleTeam, BroughtSlot, FieldSlot, Side, TeamSlot, Terrain, Weather,
};
use crate::mechanics::{BattleMechanics, MoveContext, MoveContextPokemon, MoveOutcomeBranches};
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
            pending_forced_switches: Vec::new(),
            turn: 0,
            terrain: None,
            weather: None,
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
            normalize_side_setup(&snapshot, setups[0].clone()),
            normalize_side_setup(&snapshot, setups[1].clone()),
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
            pending_forced_switches: vec![
                vec![false; style.active_slots()],
                vec![false; style.active_slots()],
            ],
            sides,
            turn: 0,
            terrain: None,
            weather: None,
        })
    }

    pub fn with_terrain(mut self, terrain: Terrain) -> Self {
        self.terrain = Some(terrain);
        self
    }

    pub fn with_weather(mut self, weather: Weather) -> Self {
        self.weather = Some(weather);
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

    pub fn is_over(&self) -> bool {
        !self.side_has_usable_brought_pokemon(Side::Left)
            || !self.side_has_usable_brought_pokemon(Side::Right)
    }

    pub fn winner(&self) -> Option<Side> {
        match (
            self.side_has_usable_brought_pokemon(Side::Left),
            self.side_has_usable_brought_pokemon(Side::Right),
        ) {
            (true, false) => Some(Side::Left),
            (false, true) => Some(Side::Right),
            _ => None,
        }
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
                target_slot,
            } => {
                let pokemon = self.active_pokemon(side, active_slot)?;
                if pokemon.current_hp == 0 {
                    return Err(BattleStateError::ActivePokemonFainted { side });
                }
                let move_index = pokemon
                    .move_ids
                    .iter()
                    .position(|known_move_id| *known_move_id == move_id);
                if move_index.is_none() && !is_struggle_move(&self.snapshot, move_id) {
                    return Err(BattleStateError::MoveNotKnown {
                        pokemon_id: pokemon.pokemon_id,
                        move_id,
                    });
                }
                if let Some(move_index) = move_index {
                    if pokemon.move_pp.get(move_index).copied().unwrap_or(0) == 0 {
                        return Err(BattleStateError::MoveOutOfPp {
                            pokemon_id: pokemon.pokemon_id,
                            move_id,
                        });
                    }
                } else if self.has_usable_move_pp(side, active_slot)? {
                    return Err(BattleStateError::MoveNotKnown {
                        pokemon_id: pokemon.pokemon_id,
                        move_id,
                    });
                }
                let move_data = find_move(&self.snapshot, move_id)
                    .ok_or(BattleStateError::MissingMove { move_id })?;
                self.validate_move_target(side, active_slot, target_slot, move_data)?;
                if move_target_field_side(side, move_data).is_none()
                    && !move_targets_entire_field(move_data)
                {
                    let targets =
                        self.resolved_move_targets(side, active_slot, target_slot, move_data)?;
                    if targets.is_empty() {
                        return Err(BattleStateError::TargetPokemonFainted {
                            side: move_target_primary_side(side, move_data),
                            target_slot,
                        });
                    }
                }
            }
            BattleAction::Switch {
                active_slot,
                target,
            } => {
                self.validate_switch_target(side, target)?;
                if self.pending_actions[side.index()].iter().enumerate().any(
                    |(slot_index, pending)| {
                        slot_index != active_slot.index()
                            && matches!(
                                pending,
                                Some(BattleAction::Switch {
                                    target: pending_target,
                                    ..
                                }) if *pending_target == target
                            )
                    },
                ) {
                    return Err(BattleStateError::SwitchTargetAlreadyQueued { side, target });
                }
            }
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

    pub(super) fn forced_switch_slots(
        &self,
        side: Side,
    ) -> Result<Vec<FieldSlot>, BattleStateError> {
        self.validate_side_index(side)?;
        let mut slots = Vec::new();
        for active_index in 0..self.style.active_slots() {
            let slot = FieldSlot::new(active_index);
            if self.pending_forced_switches[side.index()][active_index] {
                slots.push(slot);
            }
        }
        Ok(slots)
    }

    fn side_has_usable_brought_pokemon(&self, side: Side) -> bool {
        self.sides
            .get(side.index())
            .is_some_and(|setup| {
                setup.brought.iter().any(|team_slot| {
                    setup.team.pokemon[team_slot.index()].current_hp > 0
                })
            })
    }

    pub(super) fn forced_switch_phase_active(&self) -> Result<bool, BattleStateError> {
        Ok(!self.forced_switch_slots(Side::Left)?.is_empty()
            || !self.forced_switch_slots(Side::Right)?.is_empty())
    }

    pub(super) fn waiting_for_opponent_forced_switch(
        &self,
        side: Side,
    ) -> Result<bool, BattleStateError> {
        let own = self.forced_switch_slots(side)?;
        let opponent = self.forced_switch_slots(side.opponent())?;
        Ok(own.is_empty() && !opponent.is_empty())
    }

    pub(super) fn forced_switch_actions_ready(&self) -> Result<bool, BattleStateError> {
        for side in Side::ALL {
            let required_slots = self.forced_switch_slots(side)?;
            for active_index in 0..self.style.active_slots() {
                let slot = FieldSlot::new(active_index);
                let pending = &self.pending_actions[side.index()][active_index];
                if required_slots.contains(&slot) {
                    if !matches!(pending, Some(BattleAction::Switch { .. })) {
                        return Ok(false);
                    }
                } else if pending.is_some() {
                    return Ok(false);
                }
            }
        }

        Ok(true)
    }

    pub fn move_outcome_branches(
        &self,
        side: Side,
        active_slot: FieldSlot,
        move_id: rp_core::MoveId,
        defender_side: Side,
        target_slot: FieldSlot,
    ) -> Result<MoveOutcomeBranches, BattleStateError> {
        self.validate_side_index(side)?;
        self.validate_active_slot(side, active_slot)?;
        self.validate_side_index(defender_side)?;
        self.validate_target_slot(defender_side, target_slot)?;

        let attacker = self.active_pokemon(side, active_slot)?;
        if !attacker.move_ids.contains(&move_id) && !is_struggle_move(&self.snapshot, move_id) {
            return Err(BattleStateError::MoveNotKnown {
                pokemon_id: attacker.pokemon_id,
                move_id,
            });
        }

        let context = self.move_context_with_critical_hit(
            side,
            active_slot,
            move_id,
            defender_side,
            target_slot,
            false,
        )?;

        Ok(self.mechanics.move_outcome_branches(context))
    }

    pub fn validate_move_against_reference<E: ReferenceEngine>(
        &self,
        reference: &E,
        side: Side,
        active_slot: FieldSlot,
        move_id: rp_core::MoveId,
    ) -> Result<ReferenceMoveValidation, BattleStateError> {
        self.validate_move_against_reference_with_critical_hit(
            reference,
            side,
            active_slot,
            move_id,
            false,
        )
    }

    pub fn validate_move_against_reference_with_critical_hit<E: ReferenceEngine>(
        &self,
        reference: &E,
        side: Side,
        active_slot: FieldSlot,
        move_id: rp_core::MoveId,
        is_critical_hit: bool,
    ) -> Result<ReferenceMoveValidation, BattleStateError> {
        self.validate_side_index(side)?;
        self.validate_active_slot(side, active_slot)?;

        let attacker = self.active_pokemon(side, active_slot)?;
        if !attacker.move_ids.contains(&move_id) && !is_struggle_move(&self.snapshot, move_id) {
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
            .move_context_with_critical_hit(
                side,
                active_slot,
                move_id,
                side.opponent(),
                FieldSlot::new(0),
                is_critical_hit,
            )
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
            is_critical_hit,
            terrain: self.terrain.clone(),
            weather: self.weather.clone(),
            expected: local,
        };
        let reference = reference.validate_move_case(&case);

        Ok(ReferenceMoveValidation {
            case,
            local,
            reference,
        })
    }

    pub(super) fn validate_side_index(&self, side: Side) -> Result<(), BattleStateError> {
        if side.index() < self.sides.len() {
            Ok(())
        } else {
            Err(BattleStateError::InvalidSideIndex { side: side.index() })
        }
    }

    pub(super) fn validate_active_slot(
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

    pub(super) fn active_pokemon(
        &self,
        side: Side,
        active_slot: FieldSlot,
    ) -> Result<&BattlePokemon, BattleStateError> {
        let team_slot = self.active_team_slot(side, active_slot)?;
        Ok(&self.sides[side.index()].team.pokemon[team_slot.index()])
    }

    pub(super) fn has_usable_move_pp(
        &self,
        side: Side,
        active_slot: FieldSlot,
    ) -> Result<bool, BattleStateError> {
        let pokemon = self.active_pokemon(side, active_slot)?;
        Ok(pokemon.move_pp.iter().copied().any(|pp| pp > 0))
    }

    pub(super) fn consume_move_pp(
        &mut self,
        side: Side,
        active_slot: FieldSlot,
        move_id: rp_core::MoveId,
    ) -> Result<(), BattleStateError> {
        let team_slot = self.active_team_slot(side, active_slot)?;
        let pokemon = &mut self.sides[side.index()].team.pokemon[team_slot.index()];
        if let Some(move_index) = pokemon
            .move_ids
            .iter()
            .position(|known_move_id| *known_move_id == move_id)
        {
            let move_count = pokemon.move_ids.len();
            let pp_count = pokemon.move_pp.len();
            let pp = pokemon.move_pp.get_mut(move_index).ok_or(BattleStateError::MovePpCountMismatch {
                pokemon_id: pokemon.pokemon_id,
                move_count,
                pp_count,
            })?;
            if *pp == 0 {
                return Err(BattleStateError::MoveOutOfPp {
                    pokemon_id: pokemon.pokemon_id,
                    move_id,
                });
            }
            *pp -= 1;
        }
        Ok(())
    }

    pub(super) fn validate_switch_target(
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

    pub(super) fn move_context(
        &self,
        side: Side,
        active_slot: FieldSlot,
        move_id: rp_core::MoveId,
        defender_side: Side,
        target_slot: FieldSlot,
    ) -> Result<MoveContext<'_>, BattleStateError> {
        self.move_context_with_critical_hit(
            side,
            active_slot,
            move_id,
            defender_side,
            target_slot,
            false,
        )
    }

    pub(super) fn move_context_with_critical_hit(
        &self,
        side: Side,
        active_slot: FieldSlot,
        move_id: rp_core::MoveId,
        defender_side: Side,
        target_slot: FieldSlot,
        is_critical_hit: bool,
    ) -> Result<MoveContext<'_>, BattleStateError> {
        let attacker_battle = self.active_pokemon(side, active_slot)?;
        let defender_battle = self.active_pokemon(defender_side, target_slot)?;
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
            is_critical_hit,
            terrain: self.terrain.as_ref(),
            weather: self.weather.as_ref(),
        })
    }

    pub(super) fn snapshot_pokemon(
        &self,
        pokemon_id: rp_core::PokemonId,
    ) -> Result<&rp_pokemon::PokemonData, BattleStateError> {
        find_pokemon(&self.snapshot, pokemon_id)
            .ok_or(BattleStateError::MissingPokemon { pokemon_id })
    }

    pub(super) fn validate_target_slot(
        &self,
        side: Side,
        target_slot: FieldSlot,
    ) -> Result<(), BattleStateError> {
        if target_slot.index() < self.style.active_slots() {
            Ok(())
        } else {
            Err(BattleStateError::InvalidTargetSlot { side, target_slot })
        }
    }

    pub(super) fn validate_move_target(
        &self,
        side: Side,
        active_slot: FieldSlot,
        target_slot: FieldSlot,
        move_data: &rp_pokemon::MoveData,
    ) -> Result<(), BattleStateError> {
        match move_data.target_key.as_str() {
            "user" => {
                if target_slot != active_slot {
                    return Err(BattleStateError::InvalidMoveTarget {
                        move_id: move_data.id,
                        target_key: move_data.target_key.clone(),
                        active_slot,
                        target_slot,
                    });
                }
                self.validate_target_slot(side, target_slot)?;
                Ok(())
            }
            "user-or-ally" => {
                self.validate_target_slot(side, target_slot)?;
                Ok(())
            }
            "ally" => {
                if target_slot == active_slot {
                    return Err(BattleStateError::InvalidMoveTarget {
                        move_id: move_data.id,
                        target_key: move_data.target_key.clone(),
                        active_slot,
                        target_slot,
                    });
                }
                self.validate_target_slot(side, target_slot)?;
                Ok(())
            }
            "user-and-allies" => {
                self.validate_target_slot(side, target_slot)?;
                Ok(())
            }
            "all-allies" => {
                if target_slot == active_slot {
                    return Err(BattleStateError::InvalidMoveTarget {
                        move_id: move_data.id,
                        target_key: move_data.target_key.clone(),
                        active_slot,
                        target_slot,
                    });
                }
                self.validate_target_slot(side, target_slot)?;
                Ok(())
            }
            "all-pokemon" | "all-other-pokemon" => {
                if target_slot.index() < self.style.active_slots() {
                    Ok(())
                } else {
                    Err(BattleStateError::InvalidTargetSlot { side, target_slot })
                }
            }
            "entire-field" => {
                if target_slot.index() < self.style.active_slots() {
                    Ok(())
                } else {
                    Err(BattleStateError::InvalidTargetSlot { side, target_slot })
                }
            }
            "users-field" => {
                self.validate_target_slot(side, target_slot)?;
                Ok(())
            }
            "opponents-field" => {
                let target_side = side.opponent();
                self.validate_target_slot(target_side, target_slot)?;
                Ok(())
            }
            _ => {
                let target_side = side.opponent();
                self.validate_target_slot(target_side, target_slot)?;
                Ok(())
            }
        }
    }

    pub(super) fn resolved_move_targets(
        &self,
        side: Side,
        active_slot: FieldSlot,
        target_slot: FieldSlot,
        move_data: &rp_pokemon::MoveData,
    ) -> Result<Vec<ResolvedMoveTarget>, BattleStateError> {
        let mut targets = Vec::new();

        match move_data.target_key.as_str() {
            "user-and-allies" => {
                for slot in (0..self.style.active_slots()).map(FieldSlot::new) {
                    if self.active_pokemon(side, slot)?.current_hp > 0 {
                        targets.push(ResolvedMoveTarget { side, slot });
                    }
                }
            }
            "all-allies" => {
                for slot in (0..self.style.active_slots()).map(FieldSlot::new) {
                    if slot != active_slot && self.active_pokemon(side, slot)?.current_hp > 0 {
                        targets.push(ResolvedMoveTarget { side, slot });
                    }
                }
            }
            "all-opponents" => {
                for slot in (0..self.style.active_slots()).map(FieldSlot::new) {
                    if self.active_pokemon(side.opponent(), slot)?.current_hp > 0 {
                        targets.push(ResolvedMoveTarget {
                            side: side.opponent(),
                            slot,
                        });
                    }
                }
            }
            "all-pokemon" => {
                for target_side in Side::ALL {
                    for slot in (0..self.style.active_slots()).map(FieldSlot::new) {
                        if self.active_pokemon(target_side, slot)?.current_hp > 0 {
                            targets.push(ResolvedMoveTarget {
                                side: target_side,
                                slot,
                            });
                        }
                    }
                }
            }
            "all-other-pokemon" => {
                for target_side in Side::ALL {
                    for slot in (0..self.style.active_slots()).map(FieldSlot::new) {
                        if target_side == side && slot == active_slot {
                            continue;
                        }
                        if self.active_pokemon(target_side, slot)?.current_hp > 0 {
                            targets.push(ResolvedMoveTarget {
                                side: target_side,
                                slot,
                            });
                        }
                    }
                }
            }
            "user" | "user-or-ally" | "ally" | "users-field" => {
                targets.push(ResolvedMoveTarget {
                    side,
                    slot: target_slot,
                });
            }
            _ => {
                let target_side = side.opponent();
                let slot = redirect_doubles_target_slot(self, target_side, target_slot)?;
                targets.push(ResolvedMoveTarget {
                    side: target_side,
                    slot,
                });
            }
        }

        Ok(targets)
    }
}

pub(super) fn is_struggle_move(snapshot: &DexSnapshot, move_id: rp_core::MoveId) -> bool {
    find_move(snapshot, move_id)
        .is_some_and(|move_data| move_data.name.eq_ignore_ascii_case("struggle"))
}

pub(super) fn struggle_move_id(snapshot: &DexSnapshot) -> Option<rp_core::MoveId> {
    snapshot
        .moves
        .iter()
        .find(|move_data| move_data.name.eq_ignore_ascii_case("struggle"))
        .map(|move_data| move_data.id)
}

pub(super) fn move_target_field_side(side: Side, move_data: &rp_pokemon::MoveData) -> Option<Side> {
    match move_data.target_key.as_str() {
        "users-field" => Some(side),
        "opponents-field" => Some(side.opponent()),
        _ => None,
    }
}

pub(super) fn move_targets_entire_field(move_data: &rp_pokemon::MoveData) -> bool {
    move_data.target_key == "entire-field"
}

pub(super) fn move_target_primary_side(side: Side, move_data: &rp_pokemon::MoveData) -> Side {
    match move_data.target_key.as_str() {
        "user" | "user-or-ally" | "ally" | "user-and-allies" | "all-allies" | "users-field"
        | "entire-field" => side,
        _ => side.opponent(),
    }
}

pub(super) struct ResolvedMoveTarget {
    pub(super) side: Side,
    pub(super) slot: FieldSlot,
}

fn redirect_doubles_target_slot<M: BattleMechanics>(
    battle: &BattleState<M>,
    target_side: Side,
    target_slot: FieldSlot,
) -> Result<FieldSlot, BattleStateError> {
    if battle.style != super::BattleStyle::Doubles
        || battle.active_pokemon(target_side, target_slot)?.current_hp > 0
    {
        return Ok(target_slot);
    }

    for slot in (0..battle.style.active_slots()).map(FieldSlot::new) {
        if slot != target_slot && battle.active_pokemon(target_side, slot)?.current_hp > 0 {
            return Ok(slot);
        }
    }

    Ok(target_slot)
}
