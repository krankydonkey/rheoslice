// SPDX-License-Identifier: AGPL-3.0-or-later
//! Filament profile: material properties and temperatures.

use rheo_core::units::{Celsius, Mm};
use serde::{Deserialize, Serialize};

use crate::validate::Checker;
use crate::{Issue, Profile, ProfileKind};

/// A filament profile.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilamentProfile {
    /// Profile schema version.
    pub schema_version: u32,
    /// Always `filament`.
    pub kind: ProfileKind,
    /// Human-readable name.
    pub name: String,
    /// Parent profile, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inherits: Option<String>,
    /// Material family, e.g. `ABS`, `ASA`, `PLA`.
    pub material: String,
    /// Nominal diameter.
    pub diameter: Mm,
    /// Solid density in g/cm³ (used for mass ↔ volume in calibration, and by MPC).
    pub density: f64,
    /// Specific heat capacity in J/(g·K) (used by MPC feed-forward and the thermal model).
    pub heat_capacity: f64,
    /// Temperatures.
    pub temperature: FilamentTemperatures,
}

/// Temperatures for a filament.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilamentTemperatures {
    /// Default nozzle temperature.
    pub nozzle: Celsius,
    /// Usable nozzle range `[min, max]` (bounds for calibration sweeps).
    pub nozzle_range: [Celsius; 2],
    /// Bed temperature.
    pub bed: Celsius,
    /// Chamber target, for enclosed materials.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chamber: Option<Celsius>,
}

impl Profile for FilamentProfile {
    const KIND: ProfileKind = ProfileKind::Filament;

    fn validate(&self) -> Vec<Issue> {
        let mut c = Checker::default();
        c.positive("diameter", self.diameter.get());
        c.range("density", self.density, 0.5, 3.0);
        c.range("heat_capacity", self.heat_capacity, 0.5, 4.0);
        let t = &self.temperature;
        let [lo, hi] = t.nozzle_range;
        if lo > hi {
            c.fail("temperature.nozzle_range", "min is above max");
        } else if !(lo..=hi).contains(&t.nozzle) {
            c.fail(
                "temperature.nozzle",
                format!("{} is outside nozzle_range", t.nozzle),
            );
        }
        c.range("temperature.nozzle", t.nozzle.get(), 150.0, 500.0);
        c.range("temperature.bed", t.bed.get(), 0.0, 150.0);
        if let Some(ch) = t.chamber {
            c.range("temperature.chamber", ch.get(), 0.0, 120.0);
        }
        c.finish()
    }
}
