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
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum VersionGroupError {
    #[error("version group key is empty")]
    EmptyKey,
}

impl TryFrom<(Generation, &str)> for VersionGroup {
    type Error = VersionGroupError;

    fn try_from(value: (Generation, &str)) -> Result<Self, Self::Error> {
        let (generation, key) = value;
        if key.is_empty() {
            return Err(VersionGroupError::EmptyKey);
        }

        Ok(Self::new(generation, key))
    }
}
