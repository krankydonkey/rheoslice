// SPDX-License-Identifier: AGPL-3.0-or-later
//! Profile errors.

use std::fmt;
use std::path::PathBuf;

use crate::ProfileKind;

/// One validation problem, located by its field path (e.g. `extruder.rotation_distance`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    /// Dotted path of the offending field.
    pub path: String,
    /// What is wrong with it.
    pub message: String,
}

impl fmt::Display for Issue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.message)
    }
}

fn list(issues: &[Issue]) -> String {
    issues
        .iter()
        .map(|i| format!("  - {i}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Errors from loading or saving a profile.
#[derive(Debug, thiserror::Error)]
pub enum ProfileError {
    /// The file could not be read.
    #[error("{}: {source}", path.display())]
    Io {
        /// File involved.
        path: PathBuf,
        /// Underlying error.
        #[source]
        source: std::io::Error,
    },
    /// The file is not valid TOML.
    #[error("{}: TOML syntax error: {source}", path.display())]
    Syntax {
        /// File involved.
        path: PathBuf,
        /// Underlying error (boxed: it is large, and `PathBuf` is bigger on Windows).
        #[source]
        source: Box<toml::de::Error>,
    },
    /// A field is missing or has the wrong type.
    #[error("{}: field `{field}`: {message}", path.display())]
    Field {
        /// File involved.
        path: PathBuf,
        /// Dotted field path.
        field: String,
        /// Description.
        message: String,
    },
    /// The file was written by a newer rheoslice.
    #[error("{}: schema_version {found} is newer than this rheoslice supports ({supported})", path.display())]
    TooNew {
        /// File involved.
        path: PathBuf,
        /// Version in the file.
        found: u32,
        /// Newest version this build reads.
        supported: u32,
    },
    /// The file holds a different kind of profile.
    #[error("{}: expected a {} profile, found `{found}`", path.display(), expected.as_str())]
    WrongKind {
        /// File involved.
        path: PathBuf,
        /// Kind the caller asked for.
        expected: ProfileKind,
        /// Kind in the file.
        found: String,
    },
    /// `inherits` points back to a file already in the chain.
    #[error("{}: inheritance cycle via `{name}`", path.display())]
    Cycle {
        /// File involved.
        path: PathBuf,
        /// The `inherits` value that closes the cycle.
        name: String,
    },
    /// The values parsed but are not acceptable.
    #[error("{}: invalid profile:\n{}", path.display(), list(issues))]
    Invalid {
        /// File involved.
        path: PathBuf,
        /// Every problem found.
        issues: Vec<Issue>,
    },
}
