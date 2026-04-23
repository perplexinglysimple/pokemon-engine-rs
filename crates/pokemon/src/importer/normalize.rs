use std::collections::{BTreeMap, BTreeSet};

use reqwest::blocking::Client;

use rp_core::{AbilityId, Generation, ItemId, MoveId, PokemonId, SpeciesId, VersionGroup};

use crate::dex::{
    AbilityData, BaseStats, FormBattleMechanic, ItemData, LearnsetEntry, MoveData, PokemonData,
    PokemonFormData, Type, TypeMatchup,
};
use crate::loader::DexSnapshotDocument;
use crate::snapshot::{
    DataRevision, DexSnapshot, DexSnapshotMeta, CURRENT_SNAPSHOT_SCHEMA_VERSION,
};

use super::api::{
    fetch_resource, fetch_url, PokeApiAbility, PokeApiGeneration, PokeApiItem, PokeApiMove,
    PokeApiNamedResourceList, PokeApiPokemon, PokeApiPokemonForm, PokeApiSpecies, PokeApiType,
};
use super::{ImportError, PokeApiImportConfig};

#[derive(Debug)]
pub(super) struct ImportedPokemonBundle {
    pub(super) pokemon: PokemonData,
    pub(super) learnsets: Vec<LearnsetEntry>,
    pub(super) forms: Vec<PokemonFormData>,
}

pub(super) fn import_pokeapi_snapshot(
    client: &Client,
    config: &PokeApiImportConfig,
) -> Result<DexSnapshotDocument, ImportError> {
    let mut pokemon = Vec::new();
    let mut learnsets = Vec::new();
    let mut forms = Vec::new();

    for pokemon_name in &config.pokemon {
        let bundle = import_pokemon(client, config, pokemon_name)?;
        pokemon.push(bundle.pokemon);
        learnsets.extend(bundle.learnsets);
        forms.extend(bundle.forms);
    }

    let mut moves = Vec::new();
    for move_name in &config.moves {
        moves.push(import_move(client, config, move_name)?);
    }

    let mut abilities = Vec::new();
    for ability_name in &config.abilities {
        abilities.push(import_ability(client, config, ability_name)?);
    }

    let mut items = Vec::new();
    for item_name in &config.items {
        items.push(import_item(client, config, item_name)?);
    }

    import_implicit_form_items(client, config, &forms, &mut items)?;
    attach_form_mechanics(&mut forms, &items);

    let active_types = observed_types_for_snapshot(&pokemon, &moves);
    let type_chart = import_type_chart(client, config, &active_types)?;

    Ok(build_document(
        config,
        DexSnapshot {
            pokemon,
            moves,
            abilities,
            items,
            learnsets,
            forms,
            type_chart,
        },
    ))
}

pub(super) fn import_pokeapi_generation_snapshot(
    client: &Client,
    config: &PokeApiImportConfig,
) -> Result<DexSnapshotDocument, ImportError> {
    let generation_key = generation_roman(config.generation);
    let generation: PokeApiGeneration =
        fetch_resource(client, config, "generation", generation_key)?;

    if !generation
        .version_groups
        .iter()
        .any(|version_group| version_group.name == config.version_group.key)
    {
        return Err(ImportError::MissingVersionGroup {
            version_group: config.version_group.key.clone(),
        });
    }

    let mut pokemon = Vec::new();
    let mut learnsets = Vec::new();
    let mut forms = Vec::new();

    for species in &generation.pokemon_species {
        let species: PokeApiSpecies =
            fetch_resource(client, config, "pokemon-species", &species.name)?;
        for bundle in import_pokemon_species_varieties(client, config, &species)? {
            pokemon.push(bundle.pokemon);
            learnsets.extend(bundle.learnsets);
            forms.extend(bundle.forms);
        }
    }

    let mut moves = Vec::new();
    for move_resource in &generation.moves {
        moves.push(import_move(client, config, &move_resource.name)?);
    }

    let mut abilities = Vec::new();
    for ability_resource in &generation.abilities {
        abilities.push(import_ability(client, config, &ability_resource.name)?);
    }

    let mut items = crawl_generation_items(client, config)?;
    attach_form_mechanics(&mut forms, &items);

    let active_types = if generation.types.is_empty() {
        active_types_for_generation(config.generation)
    } else {
        generation
            .types
            .iter()
            .map(|type_resource| map_type_name(&type_resource.name))
            .collect::<Result<BTreeSet<_>, _>>()?
    };

    let type_chart = import_type_chart(client, config, &active_types)?;

    items.sort_by_key(|item| item.id.get());

    Ok(build_document(
        config,
        DexSnapshot {
            pokemon,
            moves,
            abilities,
            items,
            learnsets,
            forms,
            type_chart,
        },
    ))
}

fn build_document(config: &PokeApiImportConfig, mut snapshot: DexSnapshot) -> DexSnapshotDocument {
    snapshot.pokemon.sort_by_key(|pokemon| pokemon.id.get());
    snapshot.moves.sort_by_key(|move_data| move_data.id.get());
    snapshot.abilities.sort_by_key(|ability| ability.id.get());
    snapshot.items.sort_by_key(|item| item.id.get());
    snapshot.learnsets.sort_by_key(|entry| {
        (
            entry.pokemon_id.get(),
            entry.move_id.get(),
            entry.version_group.key.clone(),
            entry.learn_method_key.clone(),
            entry.level_learned_at,
        )
    });
    snapshot.forms.sort_by_key(|form| {
        (
            form.species_id.get(),
            form.pokemon_id.get(),
            form.name.clone(),
            form.form_name.clone(),
        )
    });
    snapshot.type_chart.sort_by_key(|entry| {
        (
            type_sort_key(entry.attacking_type),
            type_sort_key(entry.defending_type),
        )
    });

    DexSnapshotDocument {
        meta: DexSnapshotMeta {
            schema_version: CURRENT_SNAPSHOT_SCHEMA_VERSION,
            dataset_key: config.dataset_key.clone(),
            generation: config.generation,
            mechanics_flavor: config.mechanics_flavor,
            revisions: vec![DataRevision {
                source: String::from("pokeapi"),
                fetched_at: config.fetched_at.clone(),
                upstream_revision: config.upstream_revision.clone(),
                schema_version: CURRENT_SNAPSHOT_SCHEMA_VERSION,
            }],
        },
        snapshot,
    }
}

fn import_pokemon(
    client: &Client,
    config: &PokeApiImportConfig,
    pokemon_name: &str,
) -> Result<ImportedPokemonBundle, ImportError> {
    let pokemon: PokeApiPokemon = fetch_resource(client, config, "pokemon", pokemon_name)?;
    let species: PokeApiSpecies =
        fetch_resource(client, config, "pokemon-species", &pokemon.id.to_string())?;

    let found_generation = map_generation_name(&species.generation.name)?;
    if generation_number(found_generation) > generation_number(config.generation) {
        return Err(ImportError::PokemonGenerationMismatch {
            pokemon: pokemon_name.to_string(),
            found: found_generation,
            expected: config.generation,
        });
    }

    let mut bundle = map_pokemon_bundle(client, config, species.id, pokemon)?;
    bundle.forms = import_species_forms(client, config, &species, &bundle.pokemon.name)?;
    Ok(bundle)
}

pub(super) fn import_pokemon_species_varieties(
    client: &Client,
    config: &PokeApiImportConfig,
    species: &PokeApiSpecies,
) -> Result<Vec<ImportedPokemonBundle>, ImportError> {
    let varieties = if species.varieties.is_empty() {
        vec![fetch_resource::<PokeApiPokemon>(
            client,
            config,
            "pokemon",
            &species.id.to_string(),
        )?]
    } else {
        let mut species_varieties = species.varieties.clone();
        species_varieties
            .sort_by_key(|variety| (!variety.is_default, variety.pokemon.name.clone()));
        let mut imported = Vec::new();
        for variety in &species_varieties {
            imported.push(fetch_resource::<PokeApiPokemon>(
                client,
                config,
                "pokemon",
                &variety.pokemon.name,
            )?);
        }
        imported
    };

    let mut bundles = Vec::new();
    for pokemon in varieties {
        let bundle = map_pokemon_bundle(client, config, species.id, pokemon)?;
        if !bundle.forms.is_empty() {
            bundles.push(bundle);
        }
    }
    Ok(bundles)
}

fn map_pokemon_bundle(
    client: &Client,
    config: &PokeApiImportConfig,
    species_id: u32,
    pokemon: PokeApiPokemon,
) -> Result<ImportedPokemonBundle, ImportError> {
    let mut types_by_slot = BTreeMap::new();
    for type_entry in &pokemon.types {
        types_by_slot.insert(
            type_entry.slot,
            map_type_name(&type_entry.type_resource.name)?,
        );
    }

    let primary_type = *types_by_slot
        .get(&1)
        .or_else(|| types_by_slot.values().next())
        .ok_or_else(|| ImportError::UnsupportedType {
            name: String::from("<missing>"),
        })?;
    let secondary_type = types_by_slot.get(&2).copied();

    let mut ability_ids = Vec::new();
    for ability in &pokemon.abilities {
        ability_ids.push(AbilityId::new(parse_resource_id(&ability.ability.url)?));
    }
    ability_ids.sort();
    ability_ids.dedup();

    let mut item_ids = Vec::new();
    for held_item in &pokemon.held_items {
        let item_id = ItemId::new(parse_resource_id(&held_item.item.url)?);
        if held_item.version_details.is_empty()
            || held_item
                .version_details
                .iter()
                .any(|detail| detail.version.name == config.version_group.key)
        {
            item_ids.push(item_id);
        }
    }
    item_ids.sort();
    item_ids.dedup();

    let mut learnsets = Vec::new();
    for move_entry in &pokemon.moves {
        let move_id = MoveId::new(parse_resource_id(&move_entry.move_resource.url)?);
        for detail in &move_entry.version_group_details {
            if detail.version_group.name != config.version_group.key {
                continue;
            }
            learnsets.push(LearnsetEntry {
                pokemon_id: PokemonId::new(pokemon.id),
                move_id,
                version_group: config.version_group.clone(),
                learn_method_key: detail.move_learn_method.name.clone(),
                level_learned_at: detail.level_learned_at,
            });
        }
    }

    let forms = import_forms_for_pokemon(
        client,
        config,
        SpeciesId::new(species_id),
        PokemonId::new(pokemon.id),
        PokemonId::new(pokemon.id),
        &pokemon,
    )?;

    let base_stats = map_base_stats(&pokemon.stats);

    Ok(ImportedPokemonBundle {
        pokemon: PokemonData {
            id: PokemonId::new(pokemon.id),
            species_id: SpeciesId::new(species_id),
            name: pokemon.name,
            generation: config.generation,
            version_group: config.version_group.clone(),
            primary_type,
            secondary_type,
            ability_ids,
            item_ids,
            base_stats,
        },
        learnsets,
        forms,
    })
}

fn import_species_forms(
    client: &Client,
    config: &PokeApiImportConfig,
    species: &PokeApiSpecies,
    current_pokemon_name: &str,
) -> Result<Vec<PokemonFormData>, ImportError> {
    let base_pokemon_id =
        default_species_pokemon_id(client, config, species, current_pokemon_name)?;
    let variety_names = if species.varieties.is_empty() {
        vec![current_pokemon_name.to_string()]
    } else {
        let mut species_varieties = species.varieties.clone();
        species_varieties
            .sort_by_key(|variety| (!variety.is_default, variety.pokemon.name.clone()));
        species_varieties
            .into_iter()
            .map(|variety| variety.pokemon.name)
            .collect()
    };

    let mut forms = Vec::new();
    for variety_name in variety_names {
        let variety: PokeApiPokemon = fetch_resource(client, config, "pokemon", &variety_name)?;
        forms.extend(import_forms_for_pokemon(
            client,
            config,
            SpeciesId::new(species.id),
            base_pokemon_id,
            PokemonId::new(variety.id),
            &variety,
        )?);
    }

    Ok(forms)
}

fn import_forms_for_pokemon(
    client: &Client,
    config: &PokeApiImportConfig,
    species_id: SpeciesId,
    base_pokemon_id: PokemonId,
    pokemon_id: PokemonId,
    pokemon: &PokeApiPokemon,
) -> Result<Vec<PokemonFormData>, ImportError> {
    if pokemon.forms.is_empty() {
        return Ok(vec![PokemonFormData {
            pokemon_id,
            species_id,
            base_pokemon_id: Some(base_pokemon_id),
            name: pokemon.name.clone(),
            form_name: String::from("default"),
            is_default: true,
            is_battle_only: false,
            is_mega: false,
            introduced_in_version_group_key: None,
            battle_mechanic: None,
            required_item_id: None,
            required_move_id: None,
            required_species_id: None,
        }]);
    }

    let mut forms = Vec::new();
    for form_resource in &pokemon.forms {
        if let Some(form) = import_form(
            client,
            config,
            base_pokemon_id,
            pokemon_id,
            species_id,
            &form_resource.name,
        )? {
            forms.push(form);
        }
    }
    Ok(forms)
}

fn default_species_pokemon_id(
    client: &Client,
    config: &PokeApiImportConfig,
    species: &PokeApiSpecies,
    current_pokemon_name: &str,
) -> Result<PokemonId, ImportError> {
    if species.varieties.is_empty() {
        let pokemon: PokeApiPokemon =
            fetch_resource(client, config, "pokemon", &species.id.to_string())?;
        return Ok(PokemonId::new(pokemon.id));
    }

    let default_name = species
        .varieties
        .iter()
        .find(|variety| variety.is_default)
        .map(|variety| variety.pokemon.name.as_str())
        .unwrap_or(current_pokemon_name);

    let default_pokemon: PokeApiPokemon = fetch_resource(client, config, "pokemon", default_name)?;
    Ok(PokemonId::new(default_pokemon.id))
}

fn import_implicit_form_items(
    client: &Client,
    config: &PokeApiImportConfig,
    forms: &[PokemonFormData],
    items: &mut Vec<ItemData>,
) -> Result<(), ImportError> {
    let existing_item_names: BTreeSet<String> =
        items.iter().map(|item| item.name.clone()).collect();
    let mut needed_names = BTreeSet::new();

    for form in forms {
        if let Some(item_name) = inferred_form_item_name(form) {
            if !existing_item_names.contains(&item_name) {
                needed_names.insert(item_name);
            }
        }
    }

    for item_name in needed_names {
        items.push(import_item(client, config, &item_name)?);
    }

    items.sort_by_key(|item| item.id.get());
    items.dedup_by_key(|item| item.id);
    Ok(())
}

fn attach_form_mechanics(forms: &mut [PokemonFormData], items: &[ItemData]) {
    let item_id_by_name: BTreeMap<&str, ItemId> = items
        .iter()
        .map(|item| (item.name.as_str(), item.id))
        .collect();

    for form in forms {
        form.required_item_id = inferred_form_item_name(form)
            .and_then(|item_name| item_id_by_name.get(item_name.as_str()).copied());
    }
}

fn import_move(
    client: &Client,
    config: &PokeApiImportConfig,
    move_name: &str,
) -> Result<MoveData, ImportError> {
    let move_data: PokeApiMove = fetch_resource(client, config, "move", move_name)?;
    let mut accuracy = move_data
        .accuracy
        .and_then(|value| u8::try_from(value).ok());
    let mut power = move_data.power;
    let mut move_type = map_type_name(&move_data.move_type.name)?;

    for past_value in &move_data.past_values {
        if past_value.version_group.name != config.version_group.key {
            continue;
        }
        accuracy = past_value
            .accuracy
            .and_then(|value| u8::try_from(value).ok());
        power = past_value.power;
        if let Some(type_resource) = &past_value.type_resource {
            move_type = map_type_name(&type_resource.name)?;
        }
    }

    let short_effect = move_data
        .effect_entries
        .iter()
        .find(|entry| entry.language.name == "en")
        .map(|entry| entry.short_effect.clone());

    let flags = move_data.flags.iter().map(|f| f.name.clone()).collect();
    let crit_rate = move_data.meta.as_ref().map(|m| m.crit_rate).unwrap_or(0);

    Ok(MoveData {
        id: MoveId::new(move_data.id),
        name: move_data.name,
        generation: config.generation,
        version_group: config.version_group.clone(),
        power,
        accuracy,
        priority: move_data.priority,
        target_key: move_data.target.name,
        short_effect,
        move_type,
        is_physical: move_data.damage_class.name == "physical",
        pp: move_data.pp,
        crit_rate,
        flags,
    })
}

fn import_ability(
    client: &Client,
    config: &PokeApiImportConfig,
    ability_name: &str,
) -> Result<AbilityData, ImportError> {
    let ability: PokeApiAbility = fetch_resource(client, config, "ability", ability_name)?;

    let short_effect = ability
        .effect_entries
        .iter()
        .find(|entry| entry.language.name == "en")
        .map(|entry| entry.short_effect.clone());

    let mut pokemon_ids = Vec::new();
    for pokemon in &ability.pokemon {
        pokemon_ids.push(PokemonId::new(parse_resource_id(&pokemon.pokemon.url)?));
    }
    pokemon_ids.sort();
    pokemon_ids.dedup();

    Ok(AbilityData {
        id: AbilityId::new(ability.id),
        name: ability.name,
        generation: config.generation,
        is_main_series: ability.is_main_series,
        short_effect,
        pokemon_ids,
    })
}

fn import_item(
    client: &Client,
    config: &PokeApiImportConfig,
    item_name: &str,
) -> Result<ItemData, ImportError> {
    let item: PokeApiItem = fetch_resource(client, config, "item", item_name)?;
    map_item(config.generation, &config.version_group, item)
}

fn map_item(
    generation: Generation,
    version_group: &VersionGroup,
    item: PokeApiItem,
) -> Result<ItemData, ImportError> {
    let mut held_by_pokemon_ids = Vec::new();
    for holder in &item.held_by_pokemon {
        if holder.version_details.is_empty()
            || holder
                .version_details
                .iter()
                .any(|detail| detail.version.name == version_group.key)
        {
            held_by_pokemon_ids.push(PokemonId::new(parse_resource_id(&holder.pokemon.url)?));
        }
    }
    held_by_pokemon_ids.sort();
    held_by_pokemon_ids.dedup();

    Ok(ItemData {
        id: ItemId::new(item.id),
        name: item.name,
        generation,
        version_group: version_group.clone(),
        cost: item.cost,
        fling_power: item.fling_power,
        category: item.category.name,
        held_by_pokemon_ids,
    })
}

fn import_form(
    client: &Client,
    config: &PokeApiImportConfig,
    base_pokemon_id: PokemonId,
    pokemon_id: PokemonId,
    species_id: SpeciesId,
    form_name: &str,
) -> Result<Option<PokemonFormData>, ImportError> {
    let form: PokeApiPokemonForm = fetch_resource(client, config, "pokemon-form", form_name)?;
    let introduced_in_version_group_key = Some(form.version_group.name);
    if let Some(introduced_generation) = introduced_in_version_group_key
        .as_deref()
        .and_then(version_group_generation)
    {
        if generation_number(introduced_generation) > generation_number(config.generation) {
            return Ok(None);
        }
        if introduced_generation == config.generation
            && introduced_in_version_group_key
                .as_deref()
                .is_some_and(|key| {
                    !is_version_group_available(config.generation, key, &config.version_group.key)
                })
        {
            return Ok(None);
        }
    }

    let battle_mechanic = if form.is_mega {
        Some(FormBattleMechanic::MegaEvolution)
    } else if is_gigantamax_form_name(&form.name, &form.form_name) {
        Some(FormBattleMechanic::Gigantamax)
    } else {
        None
    };

    Ok(Some(PokemonFormData {
        pokemon_id,
        species_id,
        base_pokemon_id: Some(base_pokemon_id),
        name: form.name,
        form_name: if form.form_name.is_empty() {
            String::from("default")
        } else {
            form.form_name
        },
        is_default: form.is_default,
        is_battle_only: form.is_battle_only,
        is_mega: form.is_mega,
        introduced_in_version_group_key,
        battle_mechanic,
        required_item_id: None,
        required_move_id: None,
        required_species_id: None,
    }))
}

fn import_type_chart(
    client: &Client,
    config: &PokeApiImportConfig,
    active_types: &BTreeSet<Type>,
) -> Result<Vec<TypeMatchup>, ImportError> {
    let mut entries = Vec::new();
    for attacking_type in active_types {
        let type_data: PokeApiType =
            fetch_resource(client, config, "type", type_name(*attacking_type))?;
        for defending_type in active_types {
            entries.push(TypeMatchup {
                attacking_type: *attacking_type,
                defending_type: *defending_type,
                modifier_percent: type_modifier_percent(&type_data, *defending_type)?,
            });
        }
    }
    Ok(entries)
}

fn type_modifier_percent(
    type_data: &PokeApiType,
    defending_type: Type,
) -> Result<u16, ImportError> {
    let defending_name = type_name(defending_type);
    if type_data
        .damage_relations
        .no_damage_to
        .iter()
        .any(|entry| entry.name == defending_name)
    {
        return Ok(0);
    }
    if type_data
        .damage_relations
        .double_damage_to
        .iter()
        .any(|entry| entry.name == defending_name)
    {
        return Ok(200);
    }
    if type_data
        .damage_relations
        .half_damage_to
        .iter()
        .any(|entry| entry.name == defending_name)
    {
        return Ok(50);
    }
    Ok(100)
}

fn crawl_generation_items(
    client: &Client,
    config: &PokeApiImportConfig,
) -> Result<Vec<ItemData>, ImportError> {
    let mut next = Some(format!("{}/item?limit=100&offset=0", config.base_url));
    let mut items = Vec::new();

    while let Some(url) = next {
        let page: PokeApiNamedResourceList = fetch_url(client, config, &url)?;
        next = page.next.clone();

        for resource in page.results {
            let item: PokeApiItem = fetch_resource(client, config, "item", &resource.name)?;
            if item.game_indices.iter().any(|index| {
                map_generation_name(&index.generation.name)
                    .map(|generation| generation == config.generation)
                    .unwrap_or(false)
            }) {
                items.push(map_item(config.generation, &config.version_group, item)?);
            }
        }
    }

    Ok(items)
}

fn generation_roman(generation: Generation) -> &'static str {
    match generation {
        Generation::Gen1 => "i",
        Generation::Gen2 => "ii",
        Generation::Gen3 => "iii",
        Generation::Gen4 => "iv",
        Generation::Gen5 => "v",
        Generation::Gen6 => "vi",
        Generation::Gen7 => "vii",
        Generation::Gen8 => "viii",
        Generation::Gen9 => "ix",
    }
}

fn map_generation_name(name: &str) -> Result<Generation, ImportError> {
    match name {
        "generation-i" => Ok(Generation::Gen1),
        "generation-ii" => Ok(Generation::Gen2),
        "generation-iii" => Ok(Generation::Gen3),
        "generation-iv" => Ok(Generation::Gen4),
        "generation-v" => Ok(Generation::Gen5),
        "generation-vi" => Ok(Generation::Gen6),
        "generation-vii" => Ok(Generation::Gen7),
        "generation-viii" => Ok(Generation::Gen8),
        "generation-ix" => Ok(Generation::Gen9),
        _ => Err(ImportError::UnsupportedGeneration {
            name: name.to_string(),
        }),
    }
}

fn map_type_name(name: &str) -> Result<Type, ImportError> {
    match name {
        "normal" => Ok(Type::Normal),
        "fire" => Ok(Type::Fire),
        "water" => Ok(Type::Water),
        "electric" => Ok(Type::Electric),
        "grass" => Ok(Type::Grass),
        "ice" => Ok(Type::Ice),
        "fighting" => Ok(Type::Fighting),
        "poison" => Ok(Type::Poison),
        "ground" => Ok(Type::Ground),
        "flying" => Ok(Type::Flying),
        "psychic" => Ok(Type::Psychic),
        "bug" => Ok(Type::Bug),
        "rock" => Ok(Type::Rock),
        "ghost" => Ok(Type::Ghost),
        "dragon" => Ok(Type::Dragon),
        "dark" => Ok(Type::Dark),
        "steel" => Ok(Type::Steel),
        "fairy" => Ok(Type::Fairy),
        "stellar" => Ok(Type::Stellar),
        _ => Err(ImportError::UnsupportedType {
            name: name.to_string(),
        }),
    }
}

fn type_sort_key(type_name: Type) -> u8 {
    match type_name {
        Type::Normal => 0,
        Type::Fire => 1,
        Type::Water => 2,
        Type::Electric => 3,
        Type::Grass => 4,
        Type::Ice => 5,
        Type::Fighting => 6,
        Type::Poison => 7,
        Type::Ground => 8,
        Type::Flying => 9,
        Type::Psychic => 10,
        Type::Bug => 11,
        Type::Rock => 12,
        Type::Ghost => 13,
        Type::Dragon => 14,
        Type::Dark => 15,
        Type::Steel => 16,
        Type::Fairy => 17,
        Type::Stellar => 18,
    }
}

fn active_types_for_generation(generation: Generation) -> BTreeSet<Type> {
    let mut active_types = BTreeSet::new();
    for type_name in [
        Type::Normal,
        Type::Fire,
        Type::Water,
        Type::Electric,
        Type::Grass,
        Type::Ice,
        Type::Fighting,
        Type::Poison,
        Type::Ground,
        Type::Flying,
        Type::Psychic,
        Type::Bug,
        Type::Rock,
        Type::Ghost,
        Type::Dragon,
    ] {
        active_types.insert(type_name);
    }

    if generation != Generation::Gen1 {
        active_types.insert(Type::Dark);
        active_types.insert(Type::Steel);
    }

    if matches!(
        generation,
        Generation::Gen6 | Generation::Gen7 | Generation::Gen8 | Generation::Gen9
    ) {
        active_types.insert(Type::Fairy);
    }

    if generation == Generation::Gen9 {
        active_types.insert(Type::Stellar);
    }

    active_types
}

fn type_name(type_name: Type) -> &'static str {
    match type_name {
        Type::Normal => "normal",
        Type::Fire => "fire",
        Type::Water => "water",
        Type::Electric => "electric",
        Type::Grass => "grass",
        Type::Ice => "ice",
        Type::Fighting => "fighting",
        Type::Poison => "poison",
        Type::Ground => "ground",
        Type::Flying => "flying",
        Type::Psychic => "psychic",
        Type::Bug => "bug",
        Type::Rock => "rock",
        Type::Ghost => "ghost",
        Type::Dragon => "dragon",
        Type::Dark => "dark",
        Type::Steel => "steel",
        Type::Fairy => "fairy",
        Type::Stellar => "stellar",
    }
}

fn observed_types_for_snapshot(pokemon: &[PokemonData], moves: &[MoveData]) -> BTreeSet<Type> {
    let mut active_types = BTreeSet::new();
    for pokemon in pokemon {
        active_types.insert(pokemon.primary_type);
        if let Some(secondary_type) = pokemon.secondary_type {
            active_types.insert(secondary_type);
        }
    }
    for move_data in moves {
        active_types.insert(move_data.move_type);
    }
    active_types
}

fn inferred_form_item_name(form: &PokemonFormData) -> Option<String> {
    match form.battle_mechanic {
        Some(FormBattleMechanic::MegaEvolution) => {
            if let Some(base_name) = form.name.strip_suffix("-mega-x") {
                return Some(format!("{base_name}ite-x"));
            }
            if let Some(base_name) = form.name.strip_suffix("-mega-y") {
                return Some(format!("{base_name}ite-y"));
            }
            if let Some(base_name) = form.name.strip_suffix("-mega") {
                return Some(format!("{base_name}ite"));
            }
            None
        }
        _ => None,
    }
}

fn is_gigantamax_form_name(name: &str, form_name: &str) -> bool {
    name.contains("-gmax") || form_name.contains("gmax") || form_name.contains("gigantamax")
}

fn version_group_generation(key: &str) -> Option<Generation> {
    match key {
        "red-blue" | "yellow" => Some(Generation::Gen1),
        "gold-silver" | "crystal" => Some(Generation::Gen2),
        "ruby-sapphire" | "emerald" | "firered-leafgreen" => Some(Generation::Gen3),
        "diamond-pearl" | "platinum" | "heartgold-soulsilver" => Some(Generation::Gen4),
        "black-white" | "black-2-white-2" => Some(Generation::Gen5),
        "x-y" | "omega-ruby-alpha-sapphire" => Some(Generation::Gen6),
        "sun-moon" | "ultra-sun-ultra-moon" | "lets-go-pikachu-lets-go-eevee" => {
            Some(Generation::Gen7)
        }
        "sword-shield" | "brilliant-diamond-shining-pearl" | "legends-arceus" => {
            Some(Generation::Gen8)
        }
        "scarlet-violet" => Some(Generation::Gen9),
        _ => None,
    }
}

fn is_version_group_available(
    generation: Generation,
    introduced_key: &str,
    target_key: &str,
) -> bool {
    let introduced_index = version_group_release_index(generation, introduced_key);
    let target_index = version_group_release_index(generation, target_key);

    match (introduced_index, target_index) {
        (Some(introduced_index), Some(target_index)) => introduced_index <= target_index,
        _ => false,
    }
}

fn version_group_release_index(generation: Generation, key: &str) -> Option<usize> {
    VersionGroup::supported_keys(generation)
        .iter()
        .position(|candidate| *candidate == key)
}

fn generation_number(generation: Generation) -> u8 {
    match generation {
        Generation::Gen1 => 1,
        Generation::Gen2 => 2,
        Generation::Gen3 => 3,
        Generation::Gen4 => 4,
        Generation::Gen5 => 5,
        Generation::Gen6 => 6,
        Generation::Gen7 => 7,
        Generation::Gen8 => 8,
        Generation::Gen9 => 9,
    }
}

fn map_base_stats(stats: &[super::api::PokeApiPokemonStat]) -> BaseStats {
    let mut base = BaseStats::default();
    for stat in stats {
        match stat.stat.name.as_str() {
            "hp" => base.hp = stat.base_stat,
            "attack" => base.attack = stat.base_stat,
            "defense" => base.defense = stat.base_stat,
            "special-attack" => base.special_attack = stat.base_stat,
            "special-defense" => base.special_defense = stat.base_stat,
            "speed" => base.speed = stat.base_stat,
            _ => {}
        }
    }
    base
}

fn parse_resource_id(url: &str) -> Result<u32, ImportError> {
    url.trim_end_matches('/')
        .rsplit('/')
        .next()
        .and_then(|segment| segment.parse::<u32>().ok())
        .ok_or_else(|| ImportError::InvalidResourceUrl {
            url: url.to_string(),
        })
}
