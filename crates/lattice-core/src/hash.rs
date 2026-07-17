//! Content hashing: blake3, hex-encoded, used as the object id everywhere.

use serde::{Deserialize, Serialize};
use std::fmt;

/// A blake3 content hash rendered as lowercase hex.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Hash(pub String);

impl Hash {
    /// Hash raw bytes into a Hash.
    pub fn of_bytes(bytes: &[u8]) -> Self {
        Hash(blake3::hash(bytes).to_hex().to_string())
    }

    /// Return the two-char fanout prefix and the remainder of the hex digest.
    pub fn fanout(&self) -> (&str, &str) {
        self.0.split_at(2)
    }

    /// Return a short 12-char prefix for human display.
    pub fn short(&self) -> &str {
        &self.0[..12.min(self.0.len())]
    }
}

impl fmt::Display for Hash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Debug for Hash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Hash({})", self.short())
    }
}
