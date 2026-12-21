// SPDX-License-Identifier: AGPL-3.0-or-later
//! Printer profile: firmware, kinematics, extruder, input shaper, hotend heater.
//!
//! Field names follow Klipper/Kalico config names where one exists, so values can be
//! copied from `printer.cfg` and imported from Moonraker without translation.

use rheo_core::units::{Hertz, Mm, Mm2, MmPerS, MmPerS2, Seconds, Watts};
use serde::{Deserialize, Serialize};

use crate::validate::Checker;
use crate::{Issue, Profile, ProfileKind};

/// A printer profile.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrinterProfile {
    /// Profile schema version (see [`crate::SCHEMA_VERSION`]).
    pub schema_version: u32,
    /// Always `printer`.
    pub kind: ProfileKind,
    /// Human-readable name.
    pub name: String,
    /// Parent profile this one was merged onto, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inherits: Option<String>,
    /// Firmware the G-code targets.
    pub firmware: Firmware,
    /// Motion limits and kinematics.
    pub kinematics: Kinematics,
    /// Extruder and nozzle.
    pub extruder: Extruder,
    /// Input shaping, if enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_shaper: Option<InputShaper>,
    /// Hotend heater control.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heater: Option<Heater>,
}

/// Firmware identity (FW-003).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Firmware {
    /// Firmware family.
    pub target: FirmwareTarget,
    /// Branch, e.g. `main` or `bleeding-edge-v2` for Kalico.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// Commit hash (abbreviated is fine).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// The firmware checkout has local modifications.
    #[serde(default, skip_serializing_if = "is_false")]
    pub dirty: bool,
    /// rheoslice firmware extensions available (e.g. `rheo_pa`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extensions: Vec<String>,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's skip_serializing_if passes a reference
fn is_false(b: &bool) -> bool {
    !*b
}

/// Firmware family (architecture §6, MOTION-005).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FirmwareTarget {
    /// Kalico (Klipper fork). Reference target.
    Kalico,
    /// Mainline Klipper.
    Klipper,
    /// Marlin (best effort, post-v1).
    Marlin,
    /// RepRapFirmware (best effort, post-v1).
    Rrf,
}

/// Kinematics and motion limits (`[printer]` section).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kinematics {
    /// Kinematics type.
    pub kind: KinematicsKind,
    /// `max_velocity`.
    pub max_velocity: MmPerS,
    /// `max_accel`.
    pub max_accel: MmPerS2,
    /// `max_x_accel` (limited kinematics only; defaults to `max_accel` in firmware).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_x_accel: Option<MmPerS2>,
    /// `max_y_accel` (limited kinematics only; defaults to `max_accel` in firmware).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_y_accel: Option<MmPerS2>,
    /// `scale_xy_accel` (limited kinematics only).
    #[serde(default, skip_serializing_if = "is_false")]
    pub scale_xy_accel: bool,
    /// `minimum_cruise_ratio`.
    #[serde(default = "default_min_cruise_ratio")]
    pub minimum_cruise_ratio: f64,
    /// `square_corner_velocity`.
    #[serde(default = "default_scv")]
    pub square_corner_velocity: MmPerS,
    /// `max_z_velocity` (firmware default: `max_velocity`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_z_velocity: Option<MmPerS>,
    /// `max_z_accel` (firmware default: `max_accel`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_z_accel: Option<MmPerS2>,
}

fn default_min_cruise_ratio() -> f64 {
    0.5
}

fn default_scv() -> MmPerS {
    MmPerS(5.0)
}

/// Kinematics type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KinematicsKind {
    /// Cartesian.
    Cartesian,
    /// CoreXY.
    Corexy,
    /// Kalico `limited_cartesian` (per-axis accel limits).
    LimitedCartesian,
    /// Kalico `limited_corexy` (per-axis accel limits).
    LimitedCorexy,
}

impl KinematicsKind {
    /// Parses a Klipper/Kalico `kinematics:` value.
    #[must_use]
    pub fn from_klipper(name: &str) -> Option<Self> {
        match name {
            "cartesian" => Some(Self::Cartesian),
            "corexy" => Some(Self::Corexy),
            "limited_cartesian" => Some(Self::LimitedCartesian),
            "limited_corexy" => Some(Self::LimitedCorexy),
            _ => None,
        }
    }

    /// Whether per-axis acceleration limits apply.
    #[must_use]
    pub const fn is_limited(self) -> bool {
        matches!(self, Self::LimitedCartesian | Self::LimitedCorexy)
    }
}

/// Extruder and nozzle (`[extruder]` section).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Extruder {
    /// `nozzle_diameter`.
    pub nozzle_diameter: Mm,
    /// `filament_diameter`.
    pub filament_diameter: Mm,
    /// `rotation_distance`.
    pub rotation_distance: Mm,
    /// `gear_ratio` as Klipper stages, e.g. `[[50, 8]]`. Empty means 1:1.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gear_ratio: Vec<[f64; 2]>,
    /// `full_steps_per_rotation`.
    #[serde(default = "default_full_steps")]
    pub full_steps_per_rotation: u32,
    /// `microsteps`.
    pub microsteps: u32,
    /// `instantaneous_corner_velocity` (extruder junction rule).
    #[serde(default = "default_icv")]
    pub instantaneous_corner_velocity: MmPerS,
    /// `max_extrude_cross_section` (firmware default: 4 × nozzle diameter²).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_extrude_cross_section: Option<Mm2>,
    /// `max_extrude_only_velocity` (filament mm/s).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_extrude_only_velocity: Option<MmPerS>,
    /// `max_extrude_only_accel` (filament mm/s²).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_extrude_only_accel: Option<MmPerS2>,
    /// Pressure advance as configured at print start.
    pub pressure_advance: PressureAdvance,
}

fn default_full_steps() -> u32 {
    200
}

fn default_icv() -> MmPerS {
    MmPerS(1.0)
}

impl Extruder {
    /// Overall gear ratio (product of stages).
    #[must_use]
    pub fn gear_ratio_value(&self) -> f64 {
        self.gear_ratio.iter().map(|[a, b]| a / b).product()
    }

    /// Microsteps per mm of filament.
    #[must_use]
    pub fn steps_per_mm(&self) -> f64 {
        f64::from(self.full_steps_per_rotation) * f64::from(self.microsteps) * self.gear_ratio_value()
            / self.rotation_distance.get()
    }

    /// Filament cross-section area.
    #[must_use]
    pub fn filament_area(&self) -> Mm2 {
        self.filament_diameter * self.filament_diameter * (std::f64::consts::PI / 4.0)
    }

    /// `max_extrude_cross_section`, or the firmware default when unset.
    #[must_use]
    pub fn effective_max_cross_section(&self) -> Mm2 {
        self.max_extrude_cross_section
            .unwrap_or(self.nozzle_diameter * self.nozzle_diameter * 4.0)
    }
}

/// Pressure-advance configuration (Kalico BE2 models, MOTION-006).
///
/// For `linear`, `advance` is Klipper's `pressure_advance`. For `tanh`/`recipr`, `advance`
/// is Kalico's `linear_advance`, `offset` its `nonlinear_offset` and `velocity` its
/// `linearization_velocity`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PressureAdvance {
    /// PA model.
    #[serde(default)]
    pub model: PaModel,
    /// Linear coefficient, in seconds (mm of filament per mm/s of filament velocity).
    pub advance: Seconds,
    /// Nonlinear offset (filament mm).
    #[serde(default, skip_serializing_if = "is_zero_mm")]
    pub offset: Mm,
    /// Linearization velocity (filament mm/s).
    #[serde(default, skip_serializing_if = "is_zero_speed")]
    pub velocity: MmPerS,
    /// `pressure_advance_smooth_time`.
    #[serde(default = "default_smooth_time")]
    pub smooth_time: Seconds,
    /// `pressure_advance_time_offset` (BE2).
    #[serde(default, skip_serializing_if = "is_zero_time")]
    pub time_offset: Seconds,
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero_mm(v: &Mm) -> bool {
    v.get() == 0.0
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero_speed(v: &MmPerS) -> bool {
    v.get() == 0.0
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero_time(v: &Seconds) -> bool {
    v.get() == 0.0
}

fn default_smooth_time() -> Seconds {
    Seconds(0.04)
}

/// Pressure-advance model.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PaModel {
    /// Klipper linear PA.
    #[default]
    Linear,
    /// Kalico BE2 `tanh`.
    Tanh,
    /// Kalico BE2 `recipr`.
    Recipr,
}

impl PaModel {
    /// Parses a Kalico `pressure_advance_model:` value.
    #[must_use]
    pub fn from_klipper(name: &str) -> Option<Self> {
        match name {
            "linear" => Some(Self::Linear),
            "tanh" => Some(Self::Tanh),
            "recipr" => Some(Self::Recipr),
            _ => None,
        }
    }
}

/// Input shaping (`[input_shaper]`). An axis without shaping is `None`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputShaper {
    /// X axis shaper.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<AxisShaper>,
    /// Y axis shaper.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<AxisShaper>,
    /// Extruders synchronised with input shaping (Kalico BE2 `enabled_extruders`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub enabled_extruders: Vec<String>,
}

/// Shaper for one axis.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AxisShaper {
    /// Shaper or smoother type.
    #[serde(rename = "type")]
    pub kind: ShaperType,
    /// `shaper_freq_*` (or BE2 `smoother_freq_*`).
    pub freq: Hertz,
    /// `damping_ratio_*` (not used by BE2 smoothers).
    #[serde(default = "default_damping")]
    pub damping_ratio: f64,
}

fn default_damping() -> f64 {
    0.1
}

/// Input shaper / smoother types supported by Kalico (main and BE2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs)]
pub enum ShaperType {
    Zv,
    Mzv,
    Zvd,
    Ei,
    #[serde(rename = "2hump_ei")]
    TwoHumpEi,
    #[serde(rename = "3hump_ei")]
    ThreeHumpEi,
    SmoothZv,
    SmoothMzv,
    SmoothEi,
    #[serde(rename = "smooth_2hump_ei")]
    Smooth2HumpEi,
    SmoothZvdEi,
    SmoothSi,
}

impl ShaperType {
    /// Parses a Klipper/Kalico shaper name.
    #[must_use]
    pub fn from_klipper(name: &str) -> Option<Self> {
        Some(match name {
            "zv" => Self::Zv,
            "mzv" => Self::Mzv,
            "zvd" => Self::Zvd,
            "ei" => Self::Ei,
            "2hump_ei" => Self::TwoHumpEi,
            "3hump_ei" => Self::ThreeHumpEi,
            "smooth_zv" => Self::SmoothZv,
            "smooth_mzv" => Self::SmoothMzv,
            "smooth_ei" => Self::SmoothEi,
            "smooth_2hump_ei" => Self::Smooth2HumpEi,
            "smooth_zvd_ei" => Self::SmoothZvdEi,
            "smooth_si" => Self::SmoothSi,
            _ => return None,
        })
    }

    /// Whether this is a BE2 smooth shaper.
    #[must_use]
    pub const fn is_smoother(self) -> bool {
        matches!(
            self,
            Self::SmoothZv
                | Self::SmoothMzv
                | Self::SmoothEi
                | Self::Smooth2HumpEi
                | Self::SmoothZvdEi
                | Self::SmoothSi
        )
    }
}

/// Hotend heater control.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Heater {
    /// `control` (e.g. `mpc`, `pid`).
    pub control: String,
    /// `heater_power` (MPC).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<Watts>,
}

impl Profile for PrinterProfile {
    const KIND: ProfileKind = ProfileKind::Printer;

    fn validate(&self) -> Vec<Issue> {
        let mut c = Checker::default();
        let k = &self.kinematics;
        c.positive("kinematics.max_velocity", k.max_velocity.get());
        c.positive("kinematics.max_accel", k.max_accel.get());
        c.range(
            "kinematics.minimum_cruise_ratio",
            k.minimum_cruise_ratio,
            0.0,
            1.0,
        );
        c.non_negative(
            "kinematics.square_corner_velocity",
            k.square_corner_velocity.get(),
        );
        for (path, value) in [
            ("kinematics.max_x_accel", k.max_x_accel),
            ("kinematics.max_y_accel", k.max_y_accel),
        ] {
            if let Some(v) = value {
                if k.kind.is_limited() {
                    c.positive(path, v.get());
                } else {
                    c.fail(
                        path,
                        "only valid with limited_corexy / limited_cartesian kinematics",
                    );
                }
            }
        }
        if k.scale_xy_accel && !k.kind.is_limited() {
            c.fail("kinematics.scale_xy_accel", "only valid with limited kinematics");
        }

        let e = &self.extruder;
        c.positive("extruder.nozzle_diameter", e.nozzle_diameter.get());
        c.positive("extruder.filament_diameter", e.filament_diameter.get());
        c.positive("extruder.rotation_distance", e.rotation_distance.get());
        c.positive("extruder.microsteps", f64::from(e.microsteps));
        c.positive(
            "extruder.full_steps_per_rotation",
            f64::from(e.full_steps_per_rotation),
        );
        for (i, [a, b]) in e.gear_ratio.iter().enumerate() {
            c.positive(&format!("extruder.gear_ratio[{i}][0]"), *a);
            c.positive(&format!("extruder.gear_ratio[{i}][1]"), *b);
        }
        c.non_negative(
            "extruder.instantaneous_corner_velocity",
            e.instantaneous_corner_velocity.get(),
        );
        if let Some(v) = e.max_extrude_cross_section {
            c.positive("extruder.max_extrude_cross_section", v.get());
        }

        let pa = &e.pressure_advance;
        c.non_negative("extruder.pressure_advance.advance", pa.advance.get());
        c.range(
            "extruder.pressure_advance.smooth_time",
            pa.smooth_time.get(),
            0.0,
            0.2,
        );
        c.range(
            "extruder.pressure_advance.time_offset",
            pa.time_offset.get(),
            -0.2,
            0.2,
        );
        match pa.model {
            PaModel::Linear => {
                if pa.offset.get() != 0.0 || pa.velocity.get() != 0.0 {
                    c.fail(
                        "extruder.pressure_advance",
                        "offset/velocity only apply to tanh/recipr models",
                    );
                }
            }
            PaModel::Tanh | PaModel::Recipr => {
                c.non_negative("extruder.pressure_advance.offset", pa.offset.get());
                if pa.offset.get() > 0.0 {
                    c.positive("extruder.pressure_advance.velocity", pa.velocity.get());
                }
            }
        }

        if let Some(shaper) = &self.input_shaper {
            for (axis, s) in [("x", &shaper.x), ("y", &shaper.y)] {
                if let Some(s) = s {
                    c.positive(&format!("input_shaper.{axis}.freq"), s.freq.get());
                    c.range(
                        &format!("input_shaper.{axis}.damping_ratio"),
                        s.damping_ratio,
                        0.0,
                        1.0,
                    );
                }
            }
        }
        c.finish()
    }
}
