mod damage;

use rp_core::{Generation, MechanicsFlavor, VersionGroup};
use rp_pokemon::{DexSnapshot, MoveData, PokemonData, Type};

use crate::{BattlePokemon, Side, Terrain, Weather};

use self::damage::{damage_for_roll, damage_range};

#[cfg(test)]
use self::damage::{attacker_ability_name, final_damage_modifier_percent, is_poisoned};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DamageRange {
    pub min: u16,
    pub max: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Accuracy {
    pub percent: Option<u8>,
}

impl Accuracy {
    pub const fn always_hits() -> Self {
        Self { percent: None }
    }

    pub const fn chance(percent: u8) -> Self {
        Self {
            percent: Some(percent),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Probability {
    pub numerator: u16,
    pub denominator: u16,
}

impl Probability {
    pub const fn new(numerator: u16, denominator: u16) -> Self {
        Self {
            numerator,
            denominator,
        }
    }

    pub const fn never() -> Self {
        Self::new(0, 1)
    }

    pub const fn always() -> Self {
        Self::new(1, 1)
    }

    pub fn as_f64(self) -> f64 {
        f64::from(self.numerator) / f64::from(self.denominator)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MoveOutcome {
    pub damage: DamageRange,
    pub accuracy: Accuracy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MoveOutcomeBranches {
    pub normal: MoveOutcome,
    pub critical: MoveOutcome,
    pub critical_hit_chance: Probability,
}

impl MoveOutcomeBranches {
    pub const fn pick(self, is_critical_hit: bool) -> MoveOutcome {
        if is_critical_hit {
            self.critical
        } else {
            self.normal
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveContext<'a> {
    pub snapshot: &'a DexSnapshot,
    pub attacker: MoveContextPokemon<'a>,
    pub defender: MoveContextPokemon<'a>,
    pub move_data: &'a MoveData,
    pub is_critical_hit: bool,
    pub terrain: Option<&'a Terrain>,
    pub weather: Option<&'a Weather>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveContextPokemon<'a> {
    pub side: Side,
    pub dex: &'a PokemonData,
    pub battle: &'a BattlePokemon,
}

pub trait BattleMechanics {
    fn generation(&self) -> Generation;
    fn flavor(&self) -> MechanicsFlavor;
    fn version_group(&self) -> VersionGroup;

    fn move_outcome(&self, context: MoveContext<'_>) -> MoveOutcome;

    fn damage_for_roll(&self, context: MoveContext<'_>, _roll: u16) -> u16 {
        self.move_outcome(context).damage.max
    }

    fn damage_range(&self, context: MoveContext<'_>) -> DamageRange {
        self.move_outcome(context).damage
    }

    fn accuracy(&self, context: MoveContext<'_>) -> Accuracy {
        self.move_outcome(context).accuracy
    }

    fn critical_hit_chance(&self, context: &MoveContext<'_>) -> Probability {
        reported_critical_hit_chance(context)
    }

    fn move_outcome_branches(&self, mut context: MoveContext<'_>) -> MoveOutcomeBranches {
        context.is_critical_hit = false;
        let normal = self.move_outcome(context.clone());
        let critical_hit_chance = self.critical_hit_chance(&context);
        let critical = if critical_hit_chance == Probability::never() {
            normal
        } else {
            context.is_critical_hit = true;
            self.move_outcome(context)
        };

        MoveOutcomeBranches {
            normal,
            critical,
            critical_hit_chance,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StubMechanics {
    generation: Generation,
    flavor: MechanicsFlavor,
    version_group: VersionGroup,
}

impl StubMechanics {
    pub const fn new(
        generation: Generation,
        flavor: MechanicsFlavor,
        version_group: VersionGroup,
    ) -> Self {
        Self {
            generation,
            flavor,
            version_group,
        }
    }
}

impl BattleMechanics for StubMechanics {
    fn generation(&self) -> Generation {
        self.generation
    }

    fn flavor(&self) -> MechanicsFlavor {
        self.flavor
    }

    fn version_group(&self) -> VersionGroup {
        self.version_group.clone()
    }

    fn move_outcome(&self, _context: MoveContext<'_>) -> MoveOutcome {
        basic_move_outcome(_context)
    }

    fn damage_for_roll(&self, context: MoveContext<'_>, roll: u16) -> u16 {
        damage_for_roll(&context, roll)
    }
}

pub fn basic_move_outcome(context: MoveContext<'_>) -> MoveOutcome {
    MoveOutcome {
        damage: damage_range(&context),
        accuracy: reported_accuracy(&context),
    }
}

pub fn reported_accuracy(context: &MoveContext<'_>) -> Accuracy {
    if let Some(accuracy) = weather_accuracy_override(context) {
        return accuracy;
    }

    let Some(base_accuracy) = context.move_data.accuracy else {
        return Accuracy::always_hits();
    };

    let attacker_stage = context.attacker.battle.stat_stages.accuracy;
    let defender_stage = context.defender.battle.stat_stages.evasion;
    let modified = apply_stage_ratio(
        u32::from(base_accuracy),
        attacker_stage.saturating_sub(defender_stage),
    );

    Accuracy::chance(saturate_u8(modified.min(100)))
}

pub fn reported_critical_hit_chance(context: &MoveContext<'_>) -> Probability {
    if context.move_data.power.unwrap_or(0) == 0 {
        return Probability::never();
    }

    if matches!(
        defender_ability_name(context),
        Some("Battle Armor") | Some("Shell Armor")
    ) {
        return Probability::never();
    }

    match context.move_data.generation {
        Generation::Gen1 => gen1_critical_hit_chance(context),
        Generation::Gen2 | Generation::Gen3 | Generation::Gen4 | Generation::Gen5 => {
            critical_hit_chance_from_stage(context.move_data.crit_rate, &GEN2_TO_5_CRIT_STAGES)
        }
        Generation::Gen6 | Generation::Gen7 | Generation::Gen8 | Generation::Gen9 => {
            critical_hit_chance_from_stage(context.move_data.crit_rate, &GEN6_PLUS_CRIT_STAGES)
        }
    }
}

fn weather_accuracy_override(context: &MoveContext<'_>) -> Option<Accuracy> {
    let move_name = context.move_data.name.to_ascii_lowercase();
    match context.weather {
        Some(Weather::Rain { .. }) if move_name == "thunder" || move_name == "hurricane" => {
            Some(Accuracy::always_hits())
        }
        Some(Weather::HarshSunlight { .. })
            if move_name == "thunder" || move_name == "hurricane" =>
        {
            Some(Accuracy::chance(50))
        }
        Some(Weather::Hail { .. }) if move_name == "blizzard" => Some(Accuracy::always_hits()),
        _ => None,
    }
}

const GEN2_TO_5_CRIT_STAGES: [Probability; 5] = [
    Probability::new(1, 16),
    Probability::new(1, 8),
    Probability::new(1, 4),
    Probability::new(1, 3),
    Probability::new(1, 2),
];

const GEN6_PLUS_CRIT_STAGES: [Probability; 4] = [
    Probability::new(1, 24),
    Probability::new(1, 8),
    Probability::new(1, 2),
    Probability::always(),
];

fn critical_hit_chance_from_stage(stage: u8, table: &[Probability]) -> Probability {
    table
        .get(usize::from(stage))
        .copied()
        .unwrap_or_else(|| *table.last().expect("crit stage table must not be empty"))
}

fn gen1_critical_hit_chance(context: &MoveContext<'_>) -> Probability {
    let base_speed = nonzero_or(
        context.attacker.battle.base_stats.speed,
        context.attacker.dex.base_stats.speed,
    );
    if base_speed == 0 {
        return Probability::never();
    }

    let mut numerator = u32::from(base_speed) / 2;
    if context.move_data.crit_rate > 0 {
        numerator = numerator.saturating_mul(8);
    }

    Probability::new(numerator.min(255) as u16, 256)
}

fn defender_ability_name<'a>(context: &'a MoveContext<'a>) -> Option<&'a str> {
    let ability_id = context.defender.battle.ability_id?;
    context
        .snapshot
        .abilities
        .iter()
        .find(|ability| ability.id == ability_id)
        .map(|ability| ability.name.as_str())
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{StatStages, StatusCondition};
    use rp_core::{AbilityId, MoveId, PokemonId, SpeciesId, VersionGroup};
    use rp_pokemon::{AbilityData, TypeMatchup};

    #[test]
    fn rain_boosts_water_damage_and_reduces_fire_damage() {
        let no_weather_water = basic_move_outcome(sample_context(
            Generation::Gen3,
            Type::Water,
            Type::Water,
            Type::Normal,
            false,
            None,
        ));
        let rain_water = basic_move_outcome(sample_context(
            Generation::Gen3,
            Type::Water,
            Type::Water,
            Type::Normal,
            false,
            Some(Weather::Rain { turns_remaining: 5 }),
        ));
        let no_weather_fire = basic_move_outcome(sample_context(
            Generation::Gen3,
            Type::Fire,
            Type::Fire,
            Type::Normal,
            false,
            None,
        ));
        let rain_fire = basic_move_outcome(sample_context(
            Generation::Gen3,
            Type::Fire,
            Type::Fire,
            Type::Normal,
            false,
            Some(Weather::Rain { turns_remaining: 5 }),
        ));

        assert!(rain_water.damage.max > no_weather_water.damage.max);
        assert!(rain_fire.damage.max < no_weather_fire.damage.max);
    }

    #[test]
    fn harsh_sunlight_boosts_fire_damage_and_reduces_water_damage() {
        let no_weather_fire = basic_move_outcome(sample_context(
            Generation::Gen3,
            Type::Fire,
            Type::Fire,
            Type::Normal,
            false,
            None,
        ));
        let sun_fire = basic_move_outcome(sample_context(
            Generation::Gen3,
            Type::Fire,
            Type::Fire,
            Type::Normal,
            false,
            Some(Weather::HarshSunlight { turns_remaining: 5 }),
        ));
        let no_weather_water = basic_move_outcome(sample_context(
            Generation::Gen3,
            Type::Water,
            Type::Water,
            Type::Normal,
            false,
            None,
        ));
        let sun_water = basic_move_outcome(sample_context(
            Generation::Gen3,
            Type::Water,
            Type::Water,
            Type::Normal,
            false,
            Some(Weather::HarshSunlight { turns_remaining: 5 }),
        ));

        assert!(sun_fire.damage.max > no_weather_fire.damage.max);
        assert!(sun_water.damage.max < no_weather_water.damage.max);
    }

    #[test]
    fn sandstorm_boosts_rock_special_defense_for_special_moves() {
        let no_weather = basic_move_outcome(sample_context(
            Generation::Gen4,
            Type::Water,
            Type::Water,
            Type::Rock,
            false,
            None,
        ));
        let sandstorm = basic_move_outcome(sample_context(
            Generation::Gen4,
            Type::Water,
            Type::Water,
            Type::Rock,
            false,
            Some(Weather::Sandstorm { turns_remaining: 5 }),
        ));

        assert!(sandstorm.damage.max < no_weather.damage.max);
    }

    #[test]
    fn sandstorm_does_not_boost_rock_defense_for_physical_moves() {
        let no_weather = basic_move_outcome(sample_context(
            Generation::Gen4,
            Type::Rock,
            Type::Rock,
            Type::Rock,
            true,
            None,
        ));
        let sandstorm = basic_move_outcome(sample_context(
            Generation::Gen4,
            Type::Rock,
            Type::Rock,
            Type::Rock,
            true,
            Some(Weather::Sandstorm { turns_remaining: 5 }),
        ));

        assert_eq!(sandstorm.damage, no_weather.damage);
    }

    #[test]
    fn rain_makes_thunder_and_hurricane_always_hit() {
        let thunder = reported_accuracy(&sample_named_context(
            "thunder",
            80,
            70,
            Generation::Gen3,
            Type::Electric,
            Type::Electric,
            Type::Normal,
            false,
            Some(Weather::Rain { turns_remaining: 5 }),
        ));
        let hurricane = reported_accuracy(&sample_named_context(
            "hurricane",
            80,
            70,
            Generation::Gen5,
            Type::Flying,
            Type::Flying,
            Type::Normal,
            false,
            Some(Weather::Rain { turns_remaining: 5 }),
        ));

        assert_eq!(thunder, Accuracy::always_hits());
        assert_eq!(hurricane, Accuracy::always_hits());
    }

    #[test]
    fn harsh_sunlight_reduces_thunder_and_hurricane_accuracy() {
        let thunder = reported_accuracy(&sample_named_context(
            "thunder",
            80,
            70,
            Generation::Gen3,
            Type::Electric,
            Type::Electric,
            Type::Normal,
            false,
            Some(Weather::HarshSunlight { turns_remaining: 5 }),
        ));
        let hurricane = reported_accuracy(&sample_named_context(
            "hurricane",
            80,
            70,
            Generation::Gen5,
            Type::Flying,
            Type::Flying,
            Type::Normal,
            false,
            Some(Weather::HarshSunlight { turns_remaining: 5 }),
        ));

        assert_eq!(thunder, Accuracy::chance(50));
        assert_eq!(hurricane, Accuracy::chance(50));
    }

    #[test]
    fn reports_gen4_standard_critical_hit_probability() {
        let context = sample_context(
            Generation::Gen4,
            Type::Normal,
            Type::Normal,
            Type::Normal,
            false,
            None,
        );

        assert_eq!(reported_critical_hit_chance(&context), Probability::new(1, 16));
    }

    #[test]
    fn reports_gen4_high_crit_probability() {
        let context = sample_context_with_crit_rate(
            Generation::Gen4,
            Type::Normal,
            Type::Normal,
            Type::Normal,
            false,
            None,
            1,
        );

        assert_eq!(reported_critical_hit_chance(&context), Probability::new(1, 8));
    }

    #[test]
    fn shell_armor_blocks_reported_critical_hit_probability() {
        let context = sample_context_with_defender_ability(
            Generation::Gen4,
            Type::Normal,
            Type::Normal,
            Type::Normal,
            false,
            None,
            (AbilityId::new(99), "Shell Armor"),
        );

        assert_eq!(reported_critical_hit_chance(&context), Probability::never());
    }

    #[test]
    fn hail_makes_blizzard_always_hit() {
        let blizzard = reported_accuracy(&sample_named_context(
            "blizzard",
            80,
            70,
            Generation::Gen3,
            Type::Ice,
            Type::Ice,
            Type::Normal,
            false,
            Some(Weather::Hail { turns_remaining: 5 }),
        ));

        assert_eq!(blizzard, Accuracy::always_hits());
    }

    #[test]
    fn rain_reduces_solar_beam_damage() {
        let no_weather = basic_move_outcome(sample_named_context(
            "solar beam",
            80,
            100,
            Generation::Gen3,
            Type::Grass,
            Type::Grass,
            Type::Normal,
            false,
            None,
        ));
        let rain = basic_move_outcome(sample_named_context(
            "solar beam",
            80,
            100,
            Generation::Gen3,
            Type::Grass,
            Type::Grass,
            Type::Normal,
            false,
            Some(Weather::Rain { turns_remaining: 5 }),
        ));

        assert!(rain.damage.max < no_weather.damage.max);
    }

    #[test]
    fn harsh_sunlight_does_not_reduce_solar_beam_damage() {
        let no_weather = basic_move_outcome(sample_named_context(
            "solar beam",
            80,
            100,
            Generation::Gen3,
            Type::Grass,
            Type::Grass,
            Type::Normal,
            false,
            None,
        ));
        let sunlight = basic_move_outcome(sample_named_context(
            "solar beam",
            80,
            100,
            Generation::Gen3,
            Type::Grass,
            Type::Grass,
            Type::Normal,
            false,
            Some(Weather::HarshSunlight { turns_remaining: 5 }),
        ));

        assert_eq!(sunlight.damage, no_weather.damage);
    }

    #[test]
    fn hail_reduces_solar_blade_damage() {
        let no_weather = basic_move_outcome(sample_named_context(
            "solar blade",
            80,
            100,
            Generation::Gen7,
            Type::Grass,
            Type::Grass,
            Type::Normal,
            true,
            None,
        ));
        let hail = basic_move_outcome(sample_named_context(
            "solar blade",
            80,
            100,
            Generation::Gen7,
            Type::Grass,
            Type::Grass,
            Type::Normal,
            true,
            Some(Weather::Hail { turns_remaining: 5 }),
        ));

        assert!(hail.damage.max < no_weather.damage.max);
    }

    #[test]
    fn rain_turns_weather_ball_into_a_boosted_water_move() {
        let weather_ball = basic_move_outcome(sample_named_context(
            "weather ball",
            50,
            100,
            Generation::Gen3,
            Type::Normal,
            Type::Normal,
            Type::Normal,
            false,
            Some(Weather::Rain { turns_remaining: 5 }),
        ));
        let water_move = basic_move_outcome(sample_named_context(
            "sample-water-move",
            100,
            100,
            Generation::Gen3,
            Type::Water,
            Type::Normal,
            Type::Normal,
            false,
            Some(Weather::Rain { turns_remaining: 5 }),
        ));

        assert_eq!(weather_ball.damage, water_move.damage);
    }

    #[test]
    fn harsh_sunlight_turns_weather_ball_into_a_boosted_fire_move() {
        let weather_ball = basic_move_outcome(sample_named_context(
            "weather ball",
            50,
            100,
            Generation::Gen3,
            Type::Normal,
            Type::Normal,
            Type::Normal,
            false,
            Some(Weather::HarshSunlight { turns_remaining: 5 }),
        ));
        let fire_move = basic_move_outcome(sample_named_context(
            "sample-fire-move",
            100,
            100,
            Generation::Gen3,
            Type::Fire,
            Type::Normal,
            Type::Normal,
            false,
            Some(Weather::HarshSunlight { turns_remaining: 5 }),
        ));

        assert_eq!(weather_ball.damage, fire_move.damage);
    }

    #[test]
    fn snow_turns_weather_ball_into_a_boosted_ice_move() {
        let weather_ball = basic_move_outcome(sample_named_context(
            "weather ball",
            50,
            100,
            Generation::Gen9,
            Type::Normal,
            Type::Normal,
            Type::Normal,
            false,
            Some(Weather::Snow { turns_remaining: 5 }),
        ));
        let ice_move = basic_move_outcome(sample_named_context(
            "sample-ice-move",
            100,
            100,
            Generation::Gen9,
            Type::Ice,
            Type::Normal,
            Type::Normal,
            false,
            Some(Weather::Snow { turns_remaining: 5 }),
        ));

        assert_eq!(weather_ball.damage, ice_move.damage);
    }

    #[test]
    fn toxic_boost_is_visible_in_modifier_lookup() {
        let context = sample_named_context_with_attacker_ability(
            "tackle",
            35,
            100,
            Generation::Gen5,
            Type::Normal,
            Type::Normal,
            Type::Normal,
            true,
            None,
            Some((
                AbilityId::new(1),
                "Toxic Boost",
                Some(StatusCondition::Poison),
            )),
        );

        assert_eq!(attacker_ability_name(&context), Some("Toxic Boost"));
        assert!(is_poisoned(context.attacker.battle));
        assert_eq!(final_damage_modifier_percent(&context, 100), 100);
    }

    #[test]
    fn toxic_boost_increases_local_damage() {
        let baseline = basic_move_outcome(sample_named_context(
            "tackle",
            35,
            100,
            Generation::Gen5,
            Type::Normal,
            Type::Normal,
            Type::Normal,
            true,
            None,
        ));
        let boosted = basic_move_outcome(sample_named_context_with_attacker_ability(
            "tackle",
            35,
            100,
            Generation::Gen5,
            Type::Normal,
            Type::Normal,
            Type::Normal,
            true,
            None,
            Some((
                AbilityId::new(1),
                "Toxic Boost",
                Some(StatusCondition::Poison),
            )),
        ));

        assert!(boosted.damage.min > baseline.damage.min);
        assert!(boosted.damage.max > baseline.damage.max);
    }

    #[test]
    fn critical_hits_increase_damage_for_simple_gen4_case() {
        let normal = basic_move_outcome(sample_named_context(
            "tackle",
            80,
            100,
            Generation::Gen4,
            Type::Normal,
            Type::Normal,
            Type::Normal,
            true,
            None,
        ));
        let critical = basic_move_outcome(sample_named_critical_hit_context(
            "tackle",
            80,
            100,
            Generation::Gen4,
            Type::Normal,
            Type::Normal,
            Type::Normal,
            true,
            None,
        ));

        assert!(critical.damage.min > normal.damage.min);
        assert!(critical.damage.max > normal.damage.max);
    }

    #[test]
    fn critical_hits_ignore_negative_attack_stages_and_positive_defense_stages() {
        let disadvantaged = basic_move_outcome(sample_named_context_with_stages(
            "tackle",
            Generation::Gen4,
            StatStages {
                attack: -2,
                ..StatStages::default()
            },
            StatStages {
                defense: 2,
                ..StatStages::default()
            },
        ));
        let critical = basic_move_outcome(sample_named_critical_hit_context_with_stages(
            "tackle",
            Generation::Gen4,
            StatStages {
                attack: -2,
                ..StatStages::default()
            },
            StatStages {
                defense: 2,
                ..StatStages::default()
            },
        ));

        assert!(critical.damage.min > disadvantaged.damage.min);
        assert!(critical.damage.max > disadvantaged.damage.max);
    }

    fn sample_context(
        generation: Generation,
        move_type: Type,
        attacker_type: Type,
        defender_type: Type,
        is_physical: bool,
        weather: Option<Weather>,
    ) -> MoveContext<'static> {
        sample_named_context(
            "sample-move",
            80,
            100,
            generation,
            move_type,
            attacker_type,
            defender_type,
            is_physical,
            weather,
        )
    }

    fn sample_context_with_crit_rate(
        generation: Generation,
        move_type: Type,
        attacker_type: Type,
        defender_type: Type,
        is_physical: bool,
        weather: Option<Weather>,
        crit_rate: u8,
    ) -> MoveContext<'static> {
        sample_named_context_with_crit_rate(
            "sample-move",
            80,
            100,
            generation,
            move_type,
            attacker_type,
            defender_type,
            is_physical,
            weather,
            crit_rate,
        )
    }

    fn sample_context_with_defender_ability(
        generation: Generation,
        move_type: Type,
        attacker_type: Type,
        defender_type: Type,
        is_physical: bool,
        weather: Option<Weather>,
        defender_ability: (AbilityId, &str),
    ) -> MoveContext<'static> {
        sample_named_context_with_flags(
            "sample-move",
            80,
            100,
            generation,
            move_type,
            attacker_type,
            defender_type,
            is_physical,
            weather,
            None,
            Some(defender_ability),
            StatStages::default(),
            StatStages::default(),
            false,
            0,
        )
    }

    fn sample_named_context(
        move_name: &str,
        move_power: u16,
        move_accuracy: u8,
        generation: Generation,
        move_type: Type,
        attacker_type: Type,
        defender_type: Type,
        is_physical: bool,
        weather: Option<Weather>,
    ) -> MoveContext<'static> {
        sample_named_context_with_crit_rate(
            move_name,
            move_power,
            move_accuracy,
            generation,
            move_type,
            attacker_type,
            defender_type,
            is_physical,
            weather,
            0,
        )
    }

    fn sample_named_context_with_crit_rate(
        move_name: &str,
        move_power: u16,
        move_accuracy: u8,
        generation: Generation,
        move_type: Type,
        attacker_type: Type,
        defender_type: Type,
        is_physical: bool,
        weather: Option<Weather>,
        crit_rate: u8,
    ) -> MoveContext<'static> {
        sample_named_context_with_flags(
            move_name,
            move_power,
            move_accuracy,
            generation,
            move_type,
            attacker_type,
            defender_type,
            is_physical,
            weather,
            None,
            None,
            StatStages::default(),
            StatStages::default(),
            false,
            crit_rate,
        )
    }

    fn sample_named_critical_hit_context(
        move_name: &str,
        move_power: u16,
        move_accuracy: u8,
        generation: Generation,
        move_type: Type,
        attacker_type: Type,
        defender_type: Type,
        is_physical: bool,
        weather: Option<Weather>,
    ) -> MoveContext<'static> {
        sample_named_context_with_flags(
            move_name,
            move_power,
            move_accuracy,
            generation,
            move_type,
            attacker_type,
            defender_type,
            is_physical,
            weather,
            None,
            None,
            StatStages::default(),
            StatStages::default(),
            true,
            0,
        )
    }

    fn sample_named_context_with_stages(
        move_name: &str,
        generation: Generation,
        attacker_stages: StatStages,
        defender_stages: StatStages,
    ) -> MoveContext<'static> {
        sample_named_context_with_flags(
            move_name,
            80,
            100,
            generation,
            Type::Normal,
            Type::Normal,
            Type::Normal,
            true,
            None,
            None,
            None,
            attacker_stages,
            defender_stages,
            false,
            0,
        )
    }

    fn sample_named_critical_hit_context_with_stages(
        move_name: &str,
        generation: Generation,
        attacker_stages: StatStages,
        defender_stages: StatStages,
    ) -> MoveContext<'static> {
        sample_named_context_with_flags(
            move_name,
            80,
            100,
            generation,
            Type::Normal,
            Type::Normal,
            Type::Normal,
            true,
            None,
            None,
            None,
            attacker_stages,
            defender_stages,
            true,
            0,
        )
    }

    fn sample_named_context_with_attacker_ability(
        move_name: &str,
        move_power: u16,
        move_accuracy: u8,
        generation: Generation,
        move_type: Type,
        attacker_type: Type,
        defender_type: Type,
        is_physical: bool,
        weather: Option<Weather>,
        attacker_ability: Option<(AbilityId, &str, Option<StatusCondition>)>,
    ) -> MoveContext<'static> {
        sample_named_context_with_flags(
            move_name,
            move_power,
            move_accuracy,
            generation,
            move_type,
            attacker_type,
            defender_type,
            is_physical,
            weather,
            attacker_ability,
            None,
            StatStages::default(),
            StatStages::default(),
            false,
            0,
        )
    }

    fn sample_named_context_with_flags(
        move_name: &str,
        move_power: u16,
        move_accuracy: u8,
        generation: Generation,
        move_type: Type,
        attacker_type: Type,
        defender_type: Type,
        is_physical: bool,
        weather: Option<Weather>,
        attacker_ability: Option<(AbilityId, &str, Option<StatusCondition>)>,
        defender_ability: Option<(AbilityId, &str)>,
        attacker_stages: StatStages,
        defender_stages: StatStages,
        is_critical_hit: bool,
        crit_rate: u8,
    ) -> MoveContext<'static> {
        let mut attacker_ability_ids = Vec::new();
        let mut defender_ability_ids = Vec::new();
        let mut abilities = Vec::new();
        if let Some((ability_id, ability_name, _)) = attacker_ability {
            attacker_ability_ids.push(ability_id);
            abilities.push(AbilityData {
                id: ability_id,
                name: String::from(ability_name),
                generation,
                is_main_series: true,
                short_effect: None,
                pokemon_ids: vec![PokemonId::new(1)],
            });
        }
        if let Some((ability_id, ability_name)) = defender_ability {
            defender_ability_ids.push(ability_id);
            abilities.push(AbilityData {
                id: ability_id,
                name: String::from(ability_name),
                generation,
                is_main_series: true,
                short_effect: None,
                pokemon_ids: vec![PokemonId::new(2)],
            });
        }
        let snapshot = Box::leak(Box::new(DexSnapshot {
            pokemon: vec![
                PokemonData {
                    id: PokemonId::new(1),
                    species_id: SpeciesId::new(1),
                    name: String::from("attacker"),
                    generation,
                    version_group: VersionGroup::new(generation, "emerald"),
                    primary_type: attacker_type,
                    secondary_type: None,
                    ability_ids: attacker_ability_ids,
                    item_ids: vec![],
                    base_stats: rp_pokemon::BaseStats::default(),
                },
                PokemonData {
                    id: PokemonId::new(2),
                    species_id: SpeciesId::new(2),
                    name: String::from("defender"),
                    generation,
                    version_group: VersionGroup::new(generation, "emerald"),
                    primary_type: defender_type,
                    secondary_type: None,
                    ability_ids: defender_ability_ids,
                    item_ids: vec![],
                    base_stats: rp_pokemon::BaseStats::default(),
                },
            ],
            moves: vec![MoveData {
                id: MoveId::new(1),
                name: String::from(move_name),
                generation,
                version_group: VersionGroup::new(generation, "emerald"),
                power: Some(move_power),
                accuracy: Some(move_accuracy),
                priority: 0,
                target_key: String::from("selected-pokemon"),
                short_effect: None,
                move_type,
                is_physical,
                pp: 0,
                crit_rate,
                flags: Vec::new(),
            }],
            type_chart: vec![TypeMatchup {
                attacking_type: move_type,
                defending_type: defender_type,
                modifier_percent: 100,
            }],
            abilities,
            ..DexSnapshot::default()
        }));
        let mut attacker_battle = BattlePokemon::new(PokemonId::new(1), 100);
        if let Some((ability_id, _, status_condition)) = attacker_ability {
            attacker_battle = attacker_battle.with_ability(ability_id);
            if let Some(status_condition) = status_condition {
                attacker_battle = attacker_battle.with_status_condition(status_condition);
            }
        }
        attacker_battle = attacker_battle.with_stat_stages(attacker_stages);
        let attacker_battle = Box::leak(Box::new(attacker_battle));
        let mut defender_battle =
            BattlePokemon::new(PokemonId::new(2), 100).with_stat_stages(defender_stages);
        if let Some((ability_id, _)) = defender_ability {
            defender_battle = defender_battle.with_ability(ability_id);
        }
        let defender_battle = Box::leak(Box::new(defender_battle));

        MoveContext {
            snapshot,
            attacker: MoveContextPokemon {
                side: Side::Left,
                dex: &snapshot.pokemon[0],
                battle: attacker_battle,
            },
            defender: MoveContextPokemon {
                side: Side::Right,
                dex: &snapshot.pokemon[1],
                battle: defender_battle,
            },
            move_data: &snapshot.moves[0],
            is_critical_hit,
            terrain: None,
            weather: weather
                .map(Box::new)
                .map(Box::leak)
                .map(|weather| weather as &Weather),
        }
    }
}

fn nonzero_or(value: u16, fallback: u16) -> u16 {
    if value == 0 {
        fallback
    } else {
        value
    }
}

fn is_grounded(pokemon: &PokemonData) -> bool {
    pokemon.primary_type != Type::Flying && pokemon.secondary_type != Some(Type::Flying)
}

fn apply_percent(value: u32, percent: u16) -> u32 {
    (value * u32::from(percent)) / 100
}

fn apply_fraction(value: u32, numerator: u32, denominator: u32) -> u32 {
    (value * numerator) / denominator
}

fn apply_fixed_modifier(value: u32, modifier: u32) -> u32 {
    (value * modifier + 2048) / 4096
}


fn saturate_u8(value: u32) -> u8 {
    u8::try_from(value).unwrap_or(u8::MAX)
}
