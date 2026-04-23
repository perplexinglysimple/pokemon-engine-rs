#!/usr/bin/env node

const fs = require('fs');
const {calculate, Field, Generations, Move, Pokemon} = require('@smogon/calc');

const input = JSON.parse(fs.readFileSync(0, 'utf8'));
const gen = Generations.get(input.generation);

const result = calculate(
  gen,
  makePokemon(gen, input.attacker),
  makePokemon(gen, input.defender),
  new Move(gen, input.move_data.name, makeMoveOptions(input.move_data)),
  input.field ? new Field(input.field) : undefined,
);

const rolls = Array.isArray(result.damage) ? result.damage : result.range();
const values = Array.isArray(rolls) ? rolls : [rolls];

process.stdout.write(JSON.stringify({
  min: Math.min(...values),
  max: Math.max(...values),
  rolls: values,
}));

function makePokemon(gen, spec) {
  const options = {
    level: spec.level,
    ivs: mapStats(spec.ivs),
    evs: mapStats(spec.evs),
    boosts: mapBoosts(spec.boosts),
  };

  if (spec.item) {
    options.item = spec.item;
  }
  if (spec.ability) {
    options.ability = spec.ability;
  }
  if (spec.current_hp) {
    options.curHP = spec.current_hp;
  }
  if (spec.status) {
    options.status = spec.status;
  }

  return new Pokemon(gen, spec.name, options);
}

function makeMoveOptions(spec = {}) {
  const options = {};
  if (spec.is_crit) {
    options.isCrit = true;
  }
  return options;
}

function mapStats(stats = {}) {
  const mapped = {};
  if ('hp' in stats) mapped.hp = stats.hp;
  if ('attack' in stats) mapped.atk = stats.attack;
  if ('defense' in stats) mapped.def = stats.defense;
  if ('special_attack' in stats) mapped.spa = stats.special_attack;
  if ('special_defense' in stats) mapped.spd = stats.special_defense;
  if ('speed' in stats) mapped.spe = stats.speed;
  return mapped;
}

function mapBoosts(boosts = {}) {
  const mapped = {};
  if ('attack' in boosts) mapped.atk = boosts.attack;
  if ('defense' in boosts) mapped.def = boosts.defense;
  if ('special_attack' in boosts) mapped.spa = boosts.special_attack;
  if ('special_defense' in boosts) mapped.spd = boosts.special_defense;
  if ('speed' in boosts) mapped.spe = boosts.speed;
  if ('accuracy' in boosts) mapped.accuracy = boosts.accuracy;
  if ('evasion' in boosts) mapped.evasion = boosts.evasion;
  return mapped;
}
