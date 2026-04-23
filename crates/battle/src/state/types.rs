use std::fmt;

use rp_core::{AbilityId, Generation, ItemId, MechanicsFlavor, MoveId, PokemonId, VersionGroup};
use rp_pokemon::DexSnapshot;
use serde::{Deserialize, Serialize};

use crate::mechanics::{Accuracy, MoveOutcome};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BattleStyle {
    Singles,
    Doubles,
}

impl BattleStyle {
    pub const fn active_slots(self) -> usize {
        match self {
            Self::Singles => 1,
            Self::Doubles => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub const ALL: [Side; 2] = [Side::Left, Side::Right];

    pub const fn index(self) -> usize {
        match self {
            Self::Left => 0,
            Self::Right => 1,
        }
    }

    pub const fn opponent(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

impl fmt::Display for Side {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Left => f.write_str("left"),
            Self::Right => f.write_str("right"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TeamSlot(pub(crate) usize);

impl TeamSlot {
    pub const fn new(index: usize) -> Self {
        Self(index)
    }

    pub const fn index(self) -> usize {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BroughtSlot(pub(crate) usize);

impl BroughtSlot {
    pub const fn new(index: usize) -> Self {
        Self(index)
    }

    pub const fn index(self) -> usize {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FieldSlot(pub(crate) usize);

impl FieldSlot {
    pub const fn new(index: usize) -> Self {
        Self(index)
    }

    pub const fn index(self) -> usize {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BattlePokemon {
    pub pokemon_id: PokemonId,
    pub level: u8,
    pub nickname: Option<String>,
    pub ability_id: Option<AbilityId>,
    pub item_id: Option<ItemId>,
    pub move_ids: Vec<MoveId>,
    pub move_pp: Vec<u8>,
    pub ivs: StatLine,
    pub evs: StatLine,
    pub base_stats: StatLine,
    pub stat_stages: StatStages,
    pub status_condition: Option<StatusCondition>,
    pub volatile_conditions: Vec<VolatileCondition>,
    pub current_hp: u16,
    pub max_hp: u16,
}

impl BattlePokemon {
    pub fn new(pokemon_id: PokemonId, max_hp: u16) -> Self {
        Self {
            pokemon_id,
            level: 100,
            nickname: None,
            ability_id: None,
            item_id: None,
            move_ids: Vec::new(),
            move_pp: Vec::new(),
            ivs: StatLine::zero(),
            evs: StatLine::zero(),
            base_stats: StatLine::zero(),
            stat_stages: StatStages::default(),
            status_condition: None,
            volatile_conditions: Vec::new(),
            current_hp: max_hp,
            max_hp,
        }
    }

    pub fn with_nickname(mut self, nickname: impl Into<String>) -> Self {
        self.nickname = Some(nickname.into());
        self
    }

    pub fn with_level(mut self, level: u8) -> Self {
        self.level = level.max(1);
        self
    }

    pub fn with_ability(mut self, ability_id: AbilityId) -> Self {
        self.ability_id = Some(ability_id);
        self
    }

    pub fn with_item(mut self, item_id: ItemId) -> Self {
        self.item_id = Some(item_id);
        self
    }

    pub fn with_current_hp(mut self, current_hp: u16) -> Self {
        self.current_hp = current_hp;
        self
    }

    pub fn with_moves(mut self, move_ids: impl IntoIterator<Item = MoveId>) -> Self {
        self.move_ids = move_ids.into_iter().collect();
        self
    }

    pub fn with_current_pp(mut self, move_pp: impl IntoIterator<Item = u8>) -> Self {
        self.move_pp = move_pp.into_iter().collect();
        self
    }

    pub fn with_ivs(mut self, ivs: StatLine) -> Self {
        self.ivs = ivs;
        self
    }

    pub fn with_evs(mut self, evs: StatLine) -> Self {
        self.evs = evs;
        self
    }

    pub fn with_base_stats(mut self, base_stats: StatLine) -> Self {
        self.base_stats = base_stats;
        self
    }

    pub fn with_stat_stages(mut self, stat_stages: StatStages) -> Self {
        self.stat_stages = stat_stages;
        self
    }

    pub fn with_status_condition(mut self, status_condition: StatusCondition) -> Self {
        self.status_condition = Some(status_condition);
        self
    }

    pub fn with_volatile_conditions(
        mut self,
        volatile_conditions: impl IntoIterator<Item = VolatileCondition>,
    ) -> Self {
        self.volatile_conditions = volatile_conditions.into_iter().collect();
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BattleTeam {
    pub pokemon: Vec<BattlePokemon>,
}

impl BattleTeam {
    pub fn new(pokemon: Vec<BattlePokemon>) -> Self {
        Self { pokemon }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BattleSideSetup {
    pub team: BattleTeam,
    pub brought: Vec<TeamSlot>,
    pub on_field: Vec<TeamSlot>,
}

impl BattleSideSetup {
    pub fn singles(team: BattleTeam, active_index: TeamSlot) -> Self {
        let brought = (0..team.pokemon.len()).map(TeamSlot::new).collect();
        Self {
            team,
            brought,
            on_field: vec![active_index],
        }
    }

    pub fn doubles(team: BattleTeam, active_indices: [TeamSlot; 2]) -> Self {
        let brought = (0..team.pokemon.len()).map(TeamSlot::new).collect();
        Self {
            team,
            brought,
            on_field: Vec::from(active_indices),
        }
    }

    pub fn with_brought(mut self, brought: impl IntoIterator<Item = TeamSlot>) -> Self {
        self.brought = brought.into_iter().collect();
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BattleSide {
    pub team: BattleTeam,
    pub brought: Vec<TeamSlot>,
    pub on_field: Vec<BroughtSlot>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct StatLine {
    pub hp: u16,
    pub attack: u16,
    pub defense: u16,
    pub special_attack: u16,
    pub special_defense: u16,
    pub speed: u16,
}

impl StatLine {
    pub const fn new(
        hp: u16,
        attack: u16,
        defense: u16,
        special_attack: u16,
        special_defense: u16,
        speed: u16,
    ) -> Self {
        Self {
            hp,
            attack,
            defense,
            special_attack,
            special_defense,
            speed,
        }
    }

    pub const fn zero() -> Self {
        Self::new(0, 0, 0, 0, 0, 0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct StatStages {
    pub attack: i8,
    pub defense: i8,
    pub special_attack: i8,
    pub special_defense: i8,
    pub speed: i8,
    pub accuracy: i8,
    pub evasion: i8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatusCondition {
    Burn,
    Freeze,
    Paralysis,
    Poison,
    Toxic { counter: u8 },
    Sleep { turns_remaining: u8 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VolatileCondition {
    LeechSeed,
    Confusion {
        turns_remaining: u8,
    },
    Taunt {
        turns_remaining: u8,
    },
    Protect,
    Substitute {
        hp: u16,
    },
    Encore {
        turns_remaining: u8,
        move_id: MoveId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Terrain {
    Electric { turns_remaining: u8 },
    Grassy { turns_remaining: u8 },
    Misty { turns_remaining: u8 },
    Psychic { turns_remaining: u8 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Weather {
    Rain { turns_remaining: u8 },
    HarshSunlight { turns_remaining: u8 },
    Sandstorm { turns_remaining: u8 },
    Hail { turns_remaining: u8 },
    Snow { turns_remaining: u8 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BattleAction {
    UseMove {
        active_slot: FieldSlot,
        move_id: MoveId,
        target_slot: FieldSlot,
    },
    Switch {
        active_slot: FieldSlot,
        target: BroughtSlot,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BattleTurnEvent {
    Switched {
        side: Side,
        active_slot: FieldSlot,
        from_brought_slot: BroughtSlot,
        to_brought_slot: BroughtSlot,
        from_team_slot: TeamSlot,
        to_team_slot: TeamSlot,
    },
    MoveUsed {
        side: Side,
        active_slot: FieldSlot,
        move_id: MoveId,
        target_side: Side,
        target_slot: FieldSlot,
        outcome: MoveOutcome,
        target_hp_before: u16,
        target_hp_after: u16,
    },
    MoveMissed {
        side: Side,
        active_slot: FieldSlot,
        move_id: MoveId,
        target_side: Side,
        target_slot: FieldSlot,
        accuracy: Accuracy,
    },
    MoveHadNoEffect {
        side: Side,
        active_slot: FieldSlot,
        move_id: MoveId,
        target_side: Side,
        target_slot: FieldSlot,
        outcome: MoveOutcome,
    },
    PokemonHealed {
        side: Side,
        active_slot: FieldSlot,
        move_id: MoveId,
        target_side: Side,
        target_slot: FieldSlot,
        hp_before: u16,
        hp_after: u16,
    },
    ProtectStarted {
        side: Side,
        active_slot: FieldSlot,
        move_id: MoveId,
    },
    MoveBlockedByProtect {
        side: Side,
        active_slot: FieldSlot,
        move_id: MoveId,
        target_side: Side,
        target_slot: FieldSlot,
    },
    StatStagesChanged {
        side: Side,
        active_slot: FieldSlot,
        move_id: MoveId,
        target_side: Side,
        target_slot: FieldSlot,
        before: StatStages,
        after: StatStages,
    },
    StatusConditionApplied {
        side: Side,
        active_slot: FieldSlot,
        move_id: MoveId,
        target_side: Side,
        target_slot: FieldSlot,
        status_condition: StatusCondition,
    },
    FieldMoveUsed {
        side: Side,
        active_slot: FieldSlot,
        move_id: MoveId,
        target_side: Side,
        outcome: MoveOutcome,
    },
    EntireFieldMoveUsed {
        side: Side,
        active_slot: FieldSlot,
        move_id: MoveId,
        outcome: MoveOutcome,
    },
    WeatherDamage {
        side: Side,
        active_slot: FieldSlot,
        team_slot: TeamSlot,
        weather: Weather,
        hp_before: u16,
        hp_after: u16,
    },
    StatusConditionDamage {
        side: Side,
        active_slot: FieldSlot,
        team_slot: TeamSlot,
        status_condition: StatusCondition,
        hp_before: u16,
        hp_after: u16,
    },
    Fainted {
        side: Side,
        team_slot: TeamSlot,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedTurn {
    pub turn: u16,
    pub events: Vec<BattleTurnEvent>,
}

#[derive(Debug)]
pub struct BattleState<M> {
    pub mechanics: M,
    pub generation: Generation,
    pub flavor: MechanicsFlavor,
    pub version_group: VersionGroup,
    pub style: BattleStyle,
    pub snapshot: DexSnapshot,
    pub sides: [BattleSide; 2],
    pub pending_actions: Vec<Vec<Option<BattleAction>>>,
    pub pending_forced_switches: Vec<Vec<bool>>,
    pub turn: u16,
    pub terrain: Option<Terrain>,
    pub weather: Option<Weather>,
}
