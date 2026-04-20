use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Generation {
    Gen1,
    Gen2,
    Gen3,
    Gen4,
    Gen5,
    Gen6,
    Gen7,
    Gen8,
    Gen9,
}

impl Generation {
    pub const ALL: [Generation; 9] = [
        Generation::Gen1,
        Generation::Gen2,
        Generation::Gen3,
        Generation::Gen4,
        Generation::Gen5,
        Generation::Gen6,
        Generation::Gen7,
        Generation::Gen8,
        Generation::Gen9,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MechanicsFlavor {
    ShowdownCompetitive,
    CartridgeAccurate,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct VersionGroup {
    pub generation: Generation,
    pub key: String,
}

impl VersionGroup {
    pub fn new(generation: Generation, key: impl Into<String>) -> Self {
        Self {
            generation,
            key: key.into(),
        }
    }

    pub fn supported(
        generation: Generation,
        key: impl Into<String>,
    ) -> Result<Self, VersionGroupError> {
        let key = key.into();
        Self::validate(generation, &key)?;
        Ok(Self { generation, key })
    }

    pub fn validate(generation: Generation, key: &str) -> Result<(), VersionGroupError> {
        if key.is_empty() {
            return Err(VersionGroupError::EmptyKey);
        }
        if supported_version_group_keys(generation).contains(&key) {
            return Ok(());
        }
        Err(VersionGroupError::UnsupportedForGeneration {
            generation,
            key: key.to_string(),
        })
    }

    pub fn is_supported(&self) -> bool {
        Self::validate(self.generation, &self.key).is_ok()
    }

    pub fn supported_keys(generation: Generation) -> &'static [&'static str] {
        supported_version_group_keys(generation)
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum VersionGroupError {
    #[error("version group key is empty")]
    EmptyKey,
    #[error("unsupported version group {key} for generation {generation:?}")]
    UnsupportedForGeneration { generation: Generation, key: String },
}

impl TryFrom<(Generation, &str)> for VersionGroup {
    type Error = VersionGroupError;

    fn try_from(value: (Generation, &str)) -> Result<Self, Self::Error> {
        let (generation, key) = value;
        Self::supported(generation, key)
    }
}

fn supported_version_group_keys(generation: Generation) -> &'static [&'static str] {
    match generation {
        Generation::Gen1 => &["red-blue", "yellow"],
        Generation::Gen2 => &["gold-silver", "crystal"],
        Generation::Gen3 => &["ruby-sapphire", "emerald", "firered-leafgreen"],
        Generation::Gen4 => &["diamond-pearl", "platinum", "heartgold-soulsilver"],
        Generation::Gen5 => &["black-white", "black-2-white-2"],
        Generation::Gen6 => &["x-y", "omega-ruby-alpha-sapphire"],
        Generation::Gen7 => &[
            "sun-moon",
            "ultra-sun-ultra-moon",
            "lets-go-pikachu-lets-go-eevee",
        ],
        Generation::Gen8 => &[
            "sword-shield",
            "brilliant-diamond-shining-pearl",
            "legends-arceus",
        ],
        Generation::Gen9 => &["scarlet-violet"],
    }
}

#[cfg(test)]
mod tests {
    use super::{Generation, VersionGroup, VersionGroupError};

    #[test]
    fn accepts_supported_version_group() {
        let version_group = VersionGroup::supported(Generation::Gen6, "x-y").unwrap();
        assert_eq!(version_group.key, "x-y");
    }

    #[test]
    fn rejects_unsupported_version_group_for_generation() {
        let error = VersionGroup::supported(Generation::Gen6, "red-blue").unwrap_err();
        assert_eq!(
            error,
            VersionGroupError::UnsupportedForGeneration {
                generation: Generation::Gen6,
                key: String::from("red-blue"),
            }
        );
    }
}
