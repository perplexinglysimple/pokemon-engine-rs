use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

use rp_core::{Generation, MechanicsFlavor};
use rp_pokemon::{
    import_pokeapi_generation_snapshot_to_dir, import_pokeapi_generation_snapshot_to_file,
    import_pokeapi_snapshot_to_dir, import_pokeapi_snapshot_to_file, ImportError,
    PokeApiImportConfig,
};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

fn main() -> ExitCode {
    match run(env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Vec<String>) -> Result<(), String> {
    let options = CliOptions::parse(args)?;
    let mut config = PokeApiImportConfig::try_new(
        options.generation,
        options.version_group,
        options.mechanics_flavor,
    )
    .map_err(|error| error.to_string())?;
    config.base_url = options.base_url;
    config.dataset_key = options.dataset_key.unwrap_or_else(|| {
        format!(
            "gen{}-{}",
            generation_number(options.generation),
            config.version_group.key
        )
    });
    config.pokemon = options.pokemon;
    config.moves = options.moves;
    config.abilities = options.abilities;
    config.items = options.items;
    config.fetched_at = options.fetched_at;
    config.upstream_revision = options.upstream_revision;
    config.request_retries = options.request_retries;
    config.retry_backoff_ms = options.retry_backoff_ms;
    config.source_cache_dir = options.source_cache_dir;

    let result = match options.output {
        OutputTarget::File(path) if options.full_generation => {
            create_parent_dir(&path)?;
            import_pokeapi_generation_snapshot_to_file(&config, path)
        }
        OutputTarget::Dir(path) if options.full_generation => {
            import_pokeapi_generation_snapshot_to_dir(&config, path)
        }
        OutputTarget::File(path) => {
            create_parent_dir(&path)?;
            import_pokeapi_snapshot_to_file(&config, path)
        }
        OutputTarget::Dir(path) => import_pokeapi_snapshot_to_dir(&config, path),
    };

    result.map(|_| ()).map_err(render_import_error)
}

fn create_parent_dir(path: &std::path::Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| {
            format!(
                "failed to create output directory {}: {error}",
                parent.display()
            )
        })?;
    }
    Ok(())
}

fn render_import_error(error: ImportError) -> String {
    format!("snapshot generation failed: {error}")
}

#[derive(Debug)]
struct CliOptions {
    base_url: String,
    generation: Generation,
    version_group: String,
    mechanics_flavor: MechanicsFlavor,
    dataset_key: Option<String>,
    fetched_at: String,
    upstream_revision: Option<String>,
    request_retries: usize,
    retry_backoff_ms: u64,
    source_cache_dir: Option<PathBuf>,
    pokemon: Vec<String>,
    moves: Vec<String>,
    abilities: Vec<String>,
    items: Vec<String>,
    full_generation: bool,
    output: OutputTarget,
}

#[derive(Debug)]
enum OutputTarget {
    File(PathBuf),
    Dir(PathBuf),
}

impl CliOptions {
    fn parse(args: Vec<String>) -> Result<Self, String> {
        if args.iter().any(|arg| arg == "--help" || arg == "-h") {
            return Err(usage());
        }

        let mut base_url = String::from(rp_pokemon::POKEAPI_BASE_URL);
        let mut generation = None;
        let mut version_group = None;
        let mut mechanics_flavor = None;
        let mut dataset_key = None;
        let mut fetched_at = None;
        let mut upstream_revision = None;
        let mut request_retries = 2;
        let mut retry_backoff_ms = 200;
        let mut source_cache_dir = None;
        let mut pokemon = Vec::new();
        let mut moves = Vec::new();
        let mut abilities = Vec::new();
        let mut items = Vec::new();
        let mut full_generation = false;
        let mut output_file = None;
        let mut output_dir = None;

        let mut index = 0;
        while index < args.len() {
            let arg = &args[index];
            let next = |index: &mut usize| -> Result<String, String> {
                *index += 1;
                args.get(*index)
                    .cloned()
                    .ok_or_else(|| format!("missing value for {arg}\n\n{}", usage()))
            };

            match arg.as_str() {
                "--base-url" => base_url = next(&mut index)?,
                "--generation" => generation = Some(parse_generation(&next(&mut index)?)?),
                "--version-group" => version_group = Some(next(&mut index)?),
                "--mechanics-flavor" => {
                    mechanics_flavor = Some(parse_mechanics_flavor(&next(&mut index)?)?)
                }
                "--dataset-key" => dataset_key = Some(next(&mut index)?),
                "--fetched-at" => fetched_at = Some(next(&mut index)?),
                "--upstream-revision" => upstream_revision = Some(next(&mut index)?),
                "--request-retries" => {
                    request_retries = next(&mut index)?
                        .parse::<usize>()
                        .map_err(|_| format!("invalid --request-retries value\n\n{}", usage()))?
                }
                "--retry-backoff-ms" => {
                    retry_backoff_ms = next(&mut index)?
                        .parse::<u64>()
                        .map_err(|_| format!("invalid --retry-backoff-ms value\n\n{}", usage()))?
                }
                "--source-cache-dir" => source_cache_dir = Some(PathBuf::from(next(&mut index)?)),
                "--pokemon" => pokemon.push(next(&mut index)?),
                "--move" => moves.push(next(&mut index)?),
                "--ability" => abilities.push(next(&mut index)?),
                "--item" => items.push(next(&mut index)?),
                "--full-generation" => full_generation = true,
                "--output-file" => output_file = Some(PathBuf::from(next(&mut index)?)),
                "--output-dir" => output_dir = Some(PathBuf::from(next(&mut index)?)),
                _ => return Err(format!("unknown argument: {arg}\n\n{}", usage())),
            }

            index += 1;
        }

        let generation =
            generation.ok_or_else(|| format!("--generation is required\n\n{}", usage()))?;
        let version_group =
            version_group.ok_or_else(|| format!("--version-group is required\n\n{}", usage()))?;
        let mechanics_flavor = mechanics_flavor
            .ok_or_else(|| format!("--mechanics-flavor is required\n\n{}", usage()))?;
        let fetched_at = fetched_at.unwrap_or_else(current_timestamp);

        let output = match (output_file, output_dir) {
            (Some(_), Some(_)) => {
                return Err(format!(
                    "use either --output-file or --output-dir, not both\n\n{}",
                    usage()
                ))
            }
            (Some(path), None) => OutputTarget::File(path),
            (None, Some(path)) => OutputTarget::Dir(path),
            (None, None) => {
                return Err(format!(
                    "one of --output-file or --output-dir is required\n\n{}",
                    usage()
                ))
            }
        };

        if !full_generation
            && pokemon.is_empty()
            && moves.is_empty()
            && abilities.is_empty()
            && items.is_empty()
        {
            return Err(format!(
                "selected import mode requires at least one --pokemon/--move/--ability/--item\n\n{}",
                usage()
            ));
        }

        Ok(Self {
            base_url,
            generation,
            version_group,
            mechanics_flavor,
            dataset_key,
            fetched_at,
            upstream_revision,
            request_retries,
            retry_backoff_ms,
            source_cache_dir,
            pokemon,
            moves,
            abilities,
            items,
            full_generation,
            output,
        })
    }
}

fn parse_generation(value: &str) -> Result<Generation, String> {
    match value {
        "1" | "gen1" | "Gen1" => Ok(Generation::Gen1),
        "2" | "gen2" | "Gen2" => Ok(Generation::Gen2),
        "3" | "gen3" | "Gen3" => Ok(Generation::Gen3),
        "4" | "gen4" | "Gen4" => Ok(Generation::Gen4),
        "5" | "gen5" | "Gen5" => Ok(Generation::Gen5),
        "6" | "gen6" | "Gen6" => Ok(Generation::Gen6),
        "7" | "gen7" | "Gen7" => Ok(Generation::Gen7),
        "8" | "gen8" | "Gen8" => Ok(Generation::Gen8),
        "9" | "gen9" | "Gen9" => Ok(Generation::Gen9),
        _ => Err(format!("unsupported generation {value}\n\n{}", usage())),
    }
}

fn parse_mechanics_flavor(value: &str) -> Result<MechanicsFlavor, String> {
    match value {
        "showdown-competitive" => Ok(MechanicsFlavor::ShowdownCompetitive),
        "cartridge-accurate" => Ok(MechanicsFlavor::CartridgeAccurate),
        _ => Err(format!(
            "unsupported mechanics flavor {value}\n\n{}",
            usage()
        )),
    }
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

fn usage() -> String {
    String::from(
        "Usage:
  rp-pokemon-snapshot --generation <gen> --version-group <key> --mechanics-flavor <flavor> --fetched-at <timestamp> [--base-url <url>] [--dataset-key <key>] [--upstream-revision <rev>] [--request-retries <count>] [--retry-backoff-ms <ms>] [--source-cache-dir <path>] (--output-file <path> | --output-dir <path>) [--full-generation] [--pokemon <name>]... [--move <name>]... [--ability <name>]... [--item <name>]...

Mechanics flavors:
  showdown-competitive
  cartridge-accurate",
    )
}

fn current_timestamp() -> String {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .expect("current UTC time should format as RFC3339")
}

#[cfg(test)]
mod tests {
    use super::{current_timestamp, parse_generation, parse_mechanics_flavor, CliOptions};
    use rp_core::{Generation, MechanicsFlavor};

    #[test]
    fn parses_selected_import_args() {
        let options = CliOptions::parse(vec![
            String::from("--generation"),
            String::from("gen3"),
            String::from("--version-group"),
            String::from("ruby-sapphire"),
            String::from("--mechanics-flavor"),
            String::from("cartridge-accurate"),
            String::from("--fetched-at"),
            String::from("2026-04-17T00:00:00Z"),
            String::from("--pokemon"),
            String::from("treecko"),
            String::from("--output-file"),
            String::from("/tmp/snapshot.json"),
        ])
        .unwrap();

        assert_eq!(options.generation, Generation::Gen3);
        assert_eq!(options.mechanics_flavor, MechanicsFlavor::CartridgeAccurate);
        assert_eq!(options.pokemon, vec![String::from("treecko")]);
    }

    #[test]
    fn parses_generation_and_flavor_aliases() {
        assert_eq!(parse_generation("6").unwrap(), Generation::Gen6);
        assert_eq!(
            parse_mechanics_flavor("showdown-competitive").unwrap(),
            MechanicsFlavor::ShowdownCompetitive
        );
    }

    #[test]
    fn defaults_fetched_at_when_not_provided() {
        let options = CliOptions::parse(vec![
            String::from("--generation"),
            String::from("gen1"),
            String::from("--version-group"),
            String::from("red-blue"),
            String::from("--mechanics-flavor"),
            String::from("cartridge-accurate"),
            String::from("--pokemon"),
            String::from("bulbasaur"),
            String::from("--output-file"),
            String::from("/tmp/snapshot.json"),
        ])
        .unwrap();

        assert!(options.fetched_at.contains('T'));
        assert!(options.fetched_at.ends_with('Z'));
    }

    #[test]
    fn current_timestamp_is_rfc3339_like() {
        let timestamp = current_timestamp();
        assert!(timestamp.contains('T'));
        assert!(timestamp.ends_with('Z'));
    }
}
