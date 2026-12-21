// SPDX-License-Identifier: AGPL-3.0-or-later
//! Profile loading, inheritance, errors and Moonraker import (T0.5, T0.6).

use std::path::{Path, PathBuf};

use rheo_core::units::{Hertz, Mm, MmPerS, MmPerS2, Seconds};
use rheo_profile::load::{from_str, load, to_toml_string};
use rheo_profile::moonraker::printer_from_moonraker;
use rheo_profile::printer::{FirmwareTarget, KinematicsKind, PaModel, ShaperType};
use rheo_profile::{FilamentProfile, PrinterProfile, ProfileError};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn json(name: &str) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    Ok(serde_json::from_str(&std::fs::read_to_string(fixture(name))?)?)
}

const MINIMAL: &str = r#"
schema_version = 1
kind = "printer"
name = "Minimal"

[firmware]
target = "kalico"

[kinematics]
kind = "corexy"
max_velocity = 300
max_accel = 10000

[extruder]
nozzle_diameter = 0.4
filament_diameter = 1.75
rotation_distance = 22.222
microsteps = 16

[extruder.pressure_advance]
advance = 0.04
"#;

#[test]
fn minimal_profile_gets_firmware_defaults() -> TestResult {
    let p: PrinterProfile = from_str(MINIMAL, Path::new("minimal.toml"))?;
    assert_eq!(p.kinematics.minimum_cruise_ratio, 0.5);
    assert_eq!(p.kinematics.square_corner_velocity, MmPerS(5.0));
    assert_eq!(p.extruder.instantaneous_corner_velocity, MmPerS(1.0));
    assert_eq!(p.extruder.pressure_advance.smooth_time, Seconds(0.04));
    assert_eq!(p.extruder.full_steps_per_rotation, 200);
    assert!((p.extruder.effective_max_cross_section().get() - 0.64).abs() < 1e-12);
    Ok(())
}

#[test]
fn round_trip() -> TestResult {
    let p: PrinterProfile = from_str(MINIMAL, Path::new("minimal.toml"))?;
    let text = to_toml_string(&p)?;
    let q: PrinterProfile = from_str(&text, Path::new("round-trip.toml"))?;
    assert_eq!(p, q);
    Ok(())
}

#[test]
fn inheritance_merges_tables_and_replaces_arrays() -> TestResult {
    let p: PrinterProfile = load(&fixture("inherit/trident.toml"))?;
    assert_eq!(p.name, "Trident");
    assert_eq!(p.kinematics.max_accel, MmPerS2(20000.0)); // overridden
    assert_eq!(p.kinematics.max_velocity, MmPerS(300.0)); // inherited
    assert_eq!(p.extruder.nozzle_diameter, Mm(0.5));
    assert_eq!(p.extruder.gear_ratio, vec![[50.0, 8.0]]); // array replaced, not appended
    assert_eq!(p.extruder.rotation_distance, Mm(22.222));
    assert_eq!(p.firmware.branch.as_deref(), Some("main"));
    Ok(())
}

#[test]
fn inheritance_cycle_is_an_error() {
    let err = load::<PrinterProfile>(&fixture("inherit/loop-a.toml"));
    assert!(matches!(err, Err(ProfileError::Cycle { .. })), "{err:?}");
}

#[test]
fn field_errors_name_the_field() {
    let bad = MINIMAL.replace("max_accel = 10000", "max_accel = \"fast\"");
    let err = from_str::<PrinterProfile>(&bad, Path::new("bad.toml"));
    match err {
        Err(ProfileError::Field { field, .. }) => assert_eq!(field, "kinematics.max_accel"),
        other => panic!("unexpected: {other:?}"),
    }

    let unknown = MINIMAL.replace("max_accel = 10000", "max_accel = 10000\nmax_acel = 5");
    let err = from_str::<PrinterProfile>(&unknown, Path::new("bad.toml"));
    assert!(
        matches!(&err, Err(ProfileError::Field { field, .. }) if field == "kinematics.max_acel"),
        "{err:?}"
    );
}

#[test]
fn validation_errors_list_every_issue() {
    let bad = MINIMAL
        .replace("rotation_distance = 22.222", "rotation_distance = -1")
        .replace("max_velocity = 300", "max_velocity = 300\nmax_x_accel = 5000");
    match from_str::<PrinterProfile>(&bad, Path::new("bad.toml")) {
        Err(ProfileError::Invalid { issues, .. }) => {
            let paths: Vec<_> = issues.iter().map(|i| i.path.as_str()).collect();
            assert!(paths.contains(&"extruder.rotation_distance"), "{paths:?}");
            assert!(paths.contains(&"kinematics.max_x_accel"), "{paths:?}");
        }
        other => panic!("unexpected: {other:?}"),
    }
}

#[test]
fn wrong_kind_and_future_version_are_rejected() {
    let err = from_str::<FilamentProfile>(MINIMAL, Path::new("p.toml"));
    assert!(matches!(err, Err(ProfileError::WrongKind { .. })), "{err:?}");
    let future = MINIMAL.replace("schema_version = 1", "schema_version = 99");
    let err = from_str::<PrinterProfile>(&future, Path::new("p.toml"));
    assert!(
        matches!(err, Err(ProfileError::TooNew { found: 99, .. })),
        "{err:?}"
    );
}

/// Values must match `specs/hardware.md` (snapshot of the reference printer, monolith toolhead).
#[test]
fn moonraker_import_matches_reference_printer() -> TestResult {
    let settings = json("moonraker-trident-settings.json")?;
    let info = json("moonraker-trident-info.json")?;
    let import = printer_from_moonraker("Voron Trident", &settings, Some(&info))?;
    let p = &import.profile;

    assert_eq!(p.firmware.target, FirmwareTarget::Kalico);
    assert_eq!(p.firmware.commit.as_deref(), Some("d13618c6"));
    assert!(p.firmware.dirty);
    assert_eq!(p.firmware.branch, None);
    assert!(
        import.warnings.iter().any(|w| w.contains("firmware.branch")),
        "{:?}",
        import.warnings
    );

    let k = &p.kinematics;
    assert_eq!(k.kind, KinematicsKind::Corexy);
    assert_eq!(k.max_velocity, MmPerS(450.0));
    assert_eq!(k.max_accel, MmPerS2(26000.0));
    assert_eq!(k.square_corner_velocity, MmPerS(20.0));
    assert_eq!(k.minimum_cruise_ratio, 0.5);

    let e = &p.extruder;
    assert_eq!(e.nozzle_diameter, Mm(0.5));
    assert_eq!(e.rotation_distance, Mm(51.08));
    assert_eq!(e.gear_ratio, vec![[37.0, 2.0]]);
    assert!((e.steps_per_mm() - 1159.0).abs() < 1.0, "{}", e.steps_per_mm());
    assert_eq!(e.instantaneous_corner_velocity, MmPerS(10.0));
    assert_eq!(e.pressure_advance.model, PaModel::Linear);
    assert_eq!(e.pressure_advance.advance, Seconds(0.05));
    assert_eq!(e.pressure_advance.smooth_time, Seconds(0.02));

    let shaper = p.input_shaper.as_ref().ok_or("no shaper")?;
    let (x, y) = (shaper.x.as_ref().ok_or("no x")?, shaper.y.as_ref().ok_or("no y")?);
    assert_eq!((x.kind, x.freq), (ShaperType::Mzv, Hertz(149.8)));
    assert_eq!((y.kind, y.freq), (ShaperType::Mzv, Hertz(95.8)));

    let heater = p.heater.as_ref().ok_or("no heater")?;
    assert_eq!(heater.control, "mpc");

    // The imported profile is itself valid and round-trips through TOML.
    let text = to_toml_string(p)?;
    let reloaded: PrinterProfile = from_str(&text, Path::new("imported.toml"))?;
    assert_eq!(&reloaded, p);
    Ok(())
}

#[test]
fn moonraker_import_reads_be2_nonlinear_pa() -> TestResult {
    let mut settings = json("moonraker-trident-settings.json")?;
    let ext = settings
        .pointer_mut("/result/status/configfile/settings/extruder")
        .and_then(serde_json::Value::as_object_mut)
        .ok_or("no extruder")?;
    ext.insert("pressure_advance_model".into(), "recipr".into());
    ext.insert("linear_advance".into(), 0.017.into());
    ext.insert("nonlinear_offset".into(), 0.12.into());
    ext.insert("linearization_velocity".into(), 1.0.into());
    let info = json("moonraker-trident-info.json")?;
    let import = printer_from_moonraker("BE2", &settings, Some(&info))?;
    let pa = &import.profile.extruder.pressure_advance;
    assert_eq!(pa.model, PaModel::Recipr);
    assert_eq!(
        (pa.advance, pa.offset, pa.velocity),
        (Seconds(0.017), Mm(0.12), MmPerS(1.0))
    );
    assert_eq!(
        import.profile.firmware.branch.as_deref(),
        Some("bleeding-edge-v2")
    );
    Ok(())
}
