// SPDX-License-Identifier: AGPL-3.0-or-later
//! Flow profile: identified flow-model parameters for one hotend + nozzle + filament
//! (CAL-001…003, FLOW-L-1).
//!
//! **Provisional (schema v1).** The parameter set follows CAL-nozzle-identification.md and
//! will be refined in M2. Every model parameter is optional, so a profile can be filled in
//! one calibration test at a time.

use rheo_core::units::{Celsius, Mm3PerS};
use serde::{Deserialize, Serialize};

use crate::validate::Checker;
use crate::{Issue, Profile, ProfileKind};

/// A value with its one-sigma uncertainty.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Estimate {
    /// Best estimate.
    pub value: f64,
    /// One-sigma uncertainty (same unit as `value`).
    pub sigma: f64,
}

/// A flow profile.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlowProfile {
    /// Profile schema version.
    pub schema_version: u32,
    /// Always `flow`.
    pub kind: ProfileKind,
    /// Human-readable name.
    pub name: String,
    /// Parent profile, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inherits: Option<String>,
    /// What this profile was measured on.
    pub applies_to: AppliesTo,
    /// Lumped model parameters.
    #[serde(default)]
    pub model: FlowModelParams,
    /// Melt-capacity limit: maximum sustainable flow per nozzle temperature.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub melt_capacity: Vec<MeltCapacityPoint>,
    /// Delivered fraction η(Q) (FLOW-L-1). One curve per temperature where measured.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub delivery: Vec<DeliveryPoint>,
    /// Where the numbers came from.
    #[serde(default)]
    pub provenance: Provenance,
}

/// The hardware/material combination a flow profile is valid for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppliesTo {
    /// Printer profile name.
    pub printer: String,
    /// Hotend description (e.g. `Chube Compact`).
    pub hotend: String,
    /// Nozzle description (e.g. `3DKatten TC 0.5`).
    pub nozzle: String,
    /// Filament profile name.
    pub filament: String,
}

/// Lumped model parameters: `ΔP = K_eff · a_T(T) · Q^n`, compliance `C`, Arrhenius shift.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlowModelParams {
    /// Shear-thinning index `n` (dimensionless).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n: Option<Estimate>,
    /// Effective nozzle constant, folding in all geometry (MPa·(s/mm³)^n at the reference temperature).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub k_eff: Option<Estimate>,
    /// Feed-path + melt compliance `C` (mm³/MPa).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compliance: Option<Estimate>,
    /// Flow activation energy (kJ/mol) for the Arrhenius shift `a_T`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activation_energy: Option<Estimate>,
    /// Reference temperature for `k_eff`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_temperature: Option<Celsius>,
}

/// One point of the melt-capacity curve.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeltCapacityPoint {
    /// Nozzle temperature.
    pub temperature: Celsius,
    /// Maximum flow before delivery falls off.
    pub max_flow: Mm3PerS,
    /// One-sigma uncertainty of `max_flow`.
    #[serde(default)]
    pub sigma: Mm3PerS,
}

/// One point of the delivered-fraction curve η(Q).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeliveryPoint {
    /// Nozzle temperature the point was measured at.
    pub temperature: Celsius,
    /// Commanded volumetric flow.
    pub flow: Mm3PerS,
    /// Delivered / commanded (≤ 1 in practice).
    pub eta: f64,
    /// One-sigma uncertainty of `eta`.
    #[serde(default)]
    pub sigma: f64,
}

/// Provenance of a flow profile.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Provenance {
    /// Measurement files used (relative paths).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub measurements: Vec<String>,
    /// When the fit was made (ISO 8601).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fitted_at: Option<String>,
    /// rheoslice version that made the fit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rheoslice_version: Option<String>,
}

impl Profile for FlowProfile {
    const KIND: ProfileKind = ProfileKind::Flow;

    fn validate(&self) -> Vec<Issue> {
        let mut c = Checker::default();
        let m = &self.model;
        let estimates = [
            ("model.n", m.n),
            ("model.k_eff", m.k_eff),
            ("model.compliance", m.compliance),
            ("model.activation_energy", m.activation_energy),
        ];
        for (path, est) in estimates {
            if let Some(e) = est {
                c.positive(&format!("{path}.value"), e.value);
                c.non_negative(&format!("{path}.sigma"), e.sigma);
            }
        }
        if let Some(n) = m.n {
            c.range("model.n.value", n.value, 0.05, 1.0);
        }
        for (i, p) in self.melt_capacity.iter().enumerate() {
            c.positive(&format!("melt_capacity[{i}].max_flow"), p.max_flow.get());
        }
        for (i, p) in self.delivery.iter().enumerate() {
            c.non_negative(&format!("delivery[{i}].flow"), p.flow.get());
            c.range(&format!("delivery[{i}].eta"), p.eta, 0.5, 1.05);
        }
        c.finish()
    }
}
