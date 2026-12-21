// SPDX-License-Identifier: AGPL-3.0-or-later
//! Printer, filament and flow profiles (architecture §7, T0.5/T0.6).
//!
//! Profiles are TOML files with a common header:
//!
//! ```toml
//! schema_version = 1
//! kind = "printer"            # printer | filament | flow
//! name = "Voron Trident"
//! inherits = "voron-base"     # optional: a sibling file `voron-base.toml`, or a relative path
//! ```
//!
//! Loading ([`load::load`]) resolves inheritance (child values override parent values;
//! tables merge recursively, arrays are replaced), checks the schema version and kind,
//! deserializes with field-path error messages, then validates values.

pub mod error;
pub mod filament;
pub mod flow;
pub mod load;
pub mod moonraker;
pub mod printer;
mod validate;

use serde::{Deserialize, Serialize, de::DeserializeOwned};

pub use error::{Issue, ProfileError};
pub use filament::FilamentProfile;
pub use flow::FlowProfile;
pub use printer::PrinterProfile;

/// The profile schema version this build reads and writes.
pub const SCHEMA_VERSION: u32 = 1;

/// Which kind of profile a file holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProfileKind {
    /// Machine, firmware and extruder.
    Printer,
    /// Material properties and temperatures.
    Filament,
    /// Identified flow-model parameters for one hotend + nozzle + filament.
    Flow,
}

impl ProfileKind {
    /// The `kind` string used in TOML.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Printer => "printer",
            Self::Filament => "filament",
            Self::Flow => "flow",
        }
    }
}

/// Common behaviour of every profile type.
pub trait Profile: DeserializeOwned + Serialize {
    /// The `kind` this type is stored as.
    const KIND: ProfileKind;

    /// Semantic checks beyond what deserialization enforces. Empty means valid.
    fn validate(&self) -> Vec<Issue>;
}
