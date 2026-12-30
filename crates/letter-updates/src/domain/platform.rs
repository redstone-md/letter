use std::{env::consts, fmt};

use serde::{Deserialize, Serialize};

/// The kind of computer a file was built for, in the words of the Rust
/// compiler: `windows`, `macos` or `linux`, with `x86_64` or `aarch64`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Platform {
    pub system: String,
    pub architecture: String,
}

impl Platform {
    pub fn new(system: impl Into<String>, architecture: impl Into<String>) -> Self {
        Self {
            system: system.into(),
            architecture: architecture.into(),
        }
    }

    /// The one that the running program was built for.
    pub fn current() -> Self {
        Self::new(consts::OS, consts::ARCH)
    }
}

impl fmt::Display for Platform {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}-{}", self.system, self.architecture)
    }
}
