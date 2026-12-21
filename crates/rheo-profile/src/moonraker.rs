// SPDX-License-Identifier: AGPL-3.0-or-later
//! Builds a [`PrinterProfile`] from Moonraker's view of the live Klipper/Kalico config
//! (T0.6). No networking here: the CLI fetches the two JSON documents and passes them in.
//!
//! - `settings`: `GET /printer/objects/query?configfile=settings` (the full response, or
//!   just the `settings` object)
//! - `info`: `GET /printer/info` (optional; gives the firmware name and version)

use rheo_core::units::{Hertz, Mm, Mm2, MmPerS, MmPerS2, Seconds, Watts};
use serde_json::{Map, Value};

use crate::printer::{
    AxisShaper, Extruder, Firmware, FirmwareTarget, Heater, InputShaper, Kinematics, KinematicsKind, PaModel,
    PressureAdvance, PrinterProfile, ShaperType,
};
use crate::{ProfileKind, SCHEMA_VERSION};

/// The imported profile plus anything the user should check by hand.
#[derive(Clone, Debug)]
pub struct Import {
    /// The profile.
    pub profile: PrinterProfile,
    /// Things that were guessed, defaulted or not understood.
    pub warnings: Vec<String>,
}

/// Errors that stop an import.
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    /// The JSON doesn't look like a Moonraker `configfile.settings` response.
    #[error("not a Moonraker configfile settings document: {0}")]
    BadDocument(&'static str),
    /// A required config value is missing or has the wrong type.
    #[error("[{section}] {key}: missing or not a {expected}")]
    Missing {
        /// Config section.
        section: &'static str,
        /// Config key.
        key: &'static str,
        /// Expected JSON type.
        expected: &'static str,
    },
    /// A config value is not one rheoslice understands.
    #[error("[{section}] {key}: unsupported value `{value}`")]
    Unsupported {
        /// Config section.
        section: &'static str,
        /// Config key.
        key: &'static str,
        /// The value found.
        value: String,
    },
}

type Section = Map<String, Value>;

/// Maps Moonraker's config view to a printer profile.
///
/// # Errors
/// If a required section or value is missing, or kinematics / PA model are unsupported.
pub fn printer_from_moonraker(
    name: &str,
    settings: &Value,
    info: Option<&Value>,
) -> Result<Import, ImportError> {
    let settings = unwrap_settings(settings)?;
    let mut warnings = Vec::new();

    let printer = section(settings, "printer")?;
    let extruder = section(settings, "extruder")?;

    let kinematics = kinematics(printer)?;
    let extruder_profile = extruder_section(extruder, &mut warnings)?;
    let firmware = firmware(info, extruder, &mut warnings);
    let input_shaper = settings
        .get("input_shaper")
        .and_then(Value::as_object)
        .map(|s| input_shaper(s, &mut warnings))
        .transpose()?
        .flatten();
    if input_shaper.is_none() {
        warnings.push("no [input_shaper] configured (or all frequencies are 0)".to_owned());
    }
    let heater = str_of(extruder, "control").map(|control| Heater {
        control: control.to_owned(),
        power: num_of(extruder, "heater_power").map(Watts),
    });

    let profile = PrinterProfile {
        schema_version: SCHEMA_VERSION,
        kind: ProfileKind::Printer,
        name: name.to_owned(),
        inherits: None,
        firmware,
        kinematics,
        extruder: extruder_profile,
        input_shaper,
        heater,
    };
    Ok(Import { profile, warnings })
}

fn unwrap_settings(doc: &Value) -> Result<&Section, ImportError> {
    let inner = doc
        .pointer("/result/status/configfile/settings")
        .or_else(|| doc.pointer("/status/configfile/settings"))
        .or_else(|| doc.pointer("/configfile/settings"))
        .unwrap_or(doc);
    inner
        .as_object()
        .ok_or(ImportError::BadDocument("expected a JSON object"))
}

fn section<'a>(settings: &'a Section, name: &'static str) -> Result<&'a Section, ImportError> {
    settings
        .get(name)
        .and_then(Value::as_object)
        .ok_or(ImportError::Missing {
            section: name,
            key: "(section)",
            expected: "table",
        })
}

fn num_of(s: &Section, key: &str) -> Option<f64> {
    s.get(key).and_then(Value::as_f64)
}

fn str_of<'a>(s: &'a Section, key: &str) -> Option<&'a str> {
    s.get(key).and_then(Value::as_str)
}

fn num(s: &Section, section: &'static str, key: &'static str) -> Result<f64, ImportError> {
    num_of(s, key).ok_or(ImportError::Missing {
        section,
        key,
        expected: "number",
    })
}

fn kinematics(p: &Section) -> Result<Kinematics, ImportError> {
    let kind_name = str_of(p, "kinematics").ok_or(ImportError::Missing {
        section: "printer",
        key: "kinematics",
        expected: "string",
    })?;
    let kind = KinematicsKind::from_klipper(kind_name).ok_or_else(|| ImportError::Unsupported {
        section: "printer",
        key: "kinematics",
        value: kind_name.to_owned(),
    })?;
    let limited = kind.is_limited();
    Ok(Kinematics {
        kind,
        max_velocity: MmPerS(num(p, "printer", "max_velocity")?),
        max_accel: MmPerS2(num(p, "printer", "max_accel")?),
        max_x_accel: limited.then(|| num_of(p, "max_x_accel").map(MmPerS2)).flatten(),
        max_y_accel: limited.then(|| num_of(p, "max_y_accel").map(MmPerS2)).flatten(),
        scale_xy_accel: limited && p.get("scale_xy_accel").and_then(Value::as_bool).unwrap_or(false),
        minimum_cruise_ratio: num_of(p, "minimum_cruise_ratio").unwrap_or(0.5),
        square_corner_velocity: MmPerS(num_of(p, "square_corner_velocity").unwrap_or(5.0)),
        max_z_velocity: num_of(p, "max_z_velocity").map(MmPerS),
        max_z_accel: num_of(p, "max_z_accel").map(MmPerS2),
    })
}

fn extruder_section(e: &Section, warnings: &mut Vec<String>) -> Result<Extruder, ImportError> {
    let gear_ratio = match e.get("gear_ratio") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(stages)) => stages
            .iter()
            .map(|stage| match stage.as_array().map(Vec::as_slice) {
                Some([a, b]) => match (a.as_f64(), b.as_f64()) {
                    (Some(a), Some(b)) => Ok([a, b]),
                    _ => Err(()),
                },
                _ => Err(()),
            })
            .collect::<Result<_, ()>>()
            .map_err(|()| ImportError::Unsupported {
                section: "extruder",
                key: "gear_ratio",
                value: e.get("gear_ratio").map(ToString::to_string).unwrap_or_default(),
            })?,
        Some(other) => {
            return Err(ImportError::Unsupported {
                section: "extruder",
                key: "gear_ratio",
                value: other.to_string(),
            });
        }
    };

    let model = match str_of(e, "pressure_advance_model") {
        None => PaModel::Linear,
        Some(m) => PaModel::from_klipper(m).ok_or_else(|| ImportError::Unsupported {
            section: "extruder",
            key: "pressure_advance_model",
            value: m.to_owned(),
        })?,
    };
    let pressure_advance = match model {
        PaModel::Linear => PressureAdvance {
            model,
            advance: Seconds(num_of(e, "pressure_advance").unwrap_or(0.0)),
            offset: Mm::ZERO,
            velocity: MmPerS::ZERO,
            smooth_time: Seconds(num_of(e, "pressure_advance_smooth_time").unwrap_or(0.04)),
            time_offset: Seconds(num_of(e, "pressure_advance_time_offset").unwrap_or(0.0)),
        },
        PaModel::Tanh | PaModel::Recipr => PressureAdvance {
            model,
            advance: Seconds(num_of(e, "linear_advance").unwrap_or(0.0)),
            offset: Mm(num_of(e, "nonlinear_offset").unwrap_or(0.0)),
            velocity: MmPerS(num_of(e, "linearization_velocity").unwrap_or(0.0)),
            smooth_time: Seconds(num_of(e, "pressure_advance_smooth_time").unwrap_or(0.04)),
            time_offset: Seconds(num_of(e, "pressure_advance_time_offset").unwrap_or(0.0)),
        },
    };

    let microsteps = num(e, "extruder", "microsteps")?;
    let full_steps = num_of(e, "full_steps_per_rotation").unwrap_or(200.0);
    if microsteps.fract() != 0.0 || full_steps.fract() != 0.0 {
        warnings.push("extruder microsteps/full_steps_per_rotation are not integers; rounded".to_owned());
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (microsteps, full_steps) = (microsteps.round() as u32, full_steps.round() as u32);

    Ok(Extruder {
        nozzle_diameter: Mm(num(e, "extruder", "nozzle_diameter")?),
        filament_diameter: Mm(num(e, "extruder", "filament_diameter")?),
        rotation_distance: Mm(num(e, "extruder", "rotation_distance")?),
        gear_ratio,
        full_steps_per_rotation: full_steps,
        microsteps,
        instantaneous_corner_velocity: MmPerS(num_of(e, "instantaneous_corner_velocity").unwrap_or(1.0)),
        max_extrude_cross_section: num_of(e, "max_extrude_cross_section").map(Mm2),
        max_extrude_only_velocity: num_of(e, "max_extrude_only_velocity").map(MmPerS),
        max_extrude_only_accel: num_of(e, "max_extrude_only_accel").map(MmPerS2),
        pressure_advance,
    })
}

fn input_shaper(s: &Section, warnings: &mut Vec<String>) -> Result<Option<InputShaper>, ImportError> {
    let default_type = str_of(s, "shaper_type").unwrap_or("mzv");
    let mut axis = |name: &'static str,
                    type_key: &'static str,
                    freq_key: &str,
                    smoother_key: &str,
                    damping_key: &str| {
        let type_name = str_of(s, type_key).unwrap_or(default_type);
        let freq = num_of(s, freq_key)
            .or_else(|| num_of(s, smoother_key))
            .unwrap_or(0.0);
        if freq <= 0.0 {
            warnings.push(format!("input shaper disabled on {name} (frequency 0)"));
            return Ok(None);
        }
        let kind = ShaperType::from_klipper(type_name).ok_or_else(|| ImportError::Unsupported {
            section: "input_shaper",
            key: type_key,
            value: type_name.to_owned(),
        })?;
        Ok(Some(AxisShaper {
            kind,
            freq: Hertz(freq),
            damping_ratio: num_of(s, damping_key).unwrap_or(0.1),
        }))
    };
    let x = axis(
        "X",
        "shaper_type_x",
        "shaper_freq_x",
        "smoother_freq_x",
        "damping_ratio_x",
    )?;
    let y = axis(
        "Y",
        "shaper_type_y",
        "shaper_freq_y",
        "smoother_freq_y",
        "damping_ratio_y",
    )?;
    let enabled_extruders = match s.get("enabled_extruders") {
        Some(Value::Array(a)) => a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect(),
        Some(Value::String(v)) => v
            .split(',')
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(str::to_owned)
            .collect(),
        _ => Vec::new(),
    };
    Ok((x.is_some() || y.is_some()).then_some(InputShaper {
        x,
        y,
        enabled_extruders,
    }))
}

fn firmware(info: Option<&Value>, extruder: &Section, warnings: &mut Vec<String>) -> Firmware {
    let info = info.map(|i| i.get("result").unwrap_or(i));
    let app = info.and_then(|i| i.get("app")).and_then(Value::as_str);
    let target = match app {
        Some(a) if a.eq_ignore_ascii_case("kalico") => FirmwareTarget::Kalico,
        Some(a) if a.eq_ignore_ascii_case("klipper") => FirmwareTarget::Klipper,
        other => {
            warnings.push(format!(
                "firmware app {} not recognised; assuming Klipper",
                other.map_or_else(|| "(unknown)".to_owned(), |a| format!("`{a}`"))
            ));
            FirmwareTarget::Klipper
        }
    };
    let version = info
        .and_then(|i| i.get("software_version"))
        .and_then(Value::as_str);
    let (commit, dirty) = version.map_or((None, false), parse_git_describe);
    if version.is_none() {
        warnings.push("firmware version unknown (no /printer/info); set firmware.commit".to_owned());
    }

    // Only Kalico bleeding-edge-v2 has `pressure_advance_model`.
    let branch = if target == FirmwareTarget::Kalico && extruder.contains_key("pressure_advance_model") {
        Some("bleeding-edge-v2".to_owned())
    } else {
        if target == FirmwareTarget::Kalico {
            warnings.push(
                "Kalico branch can't be determined from the config; set firmware.branch \
                 (`main` or `bleeding-edge-v2`)"
                    .to_owned(),
            );
        }
        None
    };
    Firmware {
        target,
        branch,
        commit,
        dirty,
        extensions: Vec::new(),
    }
}

/// Extracts the commit hash and dirty flag from `git describe` output such as
/// `v2026.12.00-1-gd13618c6-dirty`.
fn parse_git_describe(version: &str) -> (Option<String>, bool) {
    let dirty = version.ends_with("-dirty");
    let commit = version
        .split('-')
        .filter_map(|part| part.strip_prefix('g'))
        .find(|hex| hex.len() >= 7 && hex.chars().all(|c| c.is_ascii_hexdigit()))
        .map(str::to_owned);
    (commit, dirty)
}

#[cfg(test)]
mod tests {
    use super::parse_git_describe;

    #[test]
    fn git_describe() {
        assert_eq!(
            parse_git_describe("v2026.12.00-1-gd13618c6-dirty"),
            (Some("d13618c6".into()), true)
        );
        assert_eq!(
            parse_git_describe("v0.12.0-300-g0123abc"),
            (Some("0123abc".into()), false)
        );
        assert_eq!(parse_git_describe("v0.12.0"), (None, false));
    }
}
