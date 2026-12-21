// SPDX-License-Identifier: AGPL-3.0-or-later
//! Loading and saving profiles: inheritance, schema version, kind, field-path errors.

use std::fs;
use std::path::{Path, PathBuf};

use toml::{Table, Value};

use crate::{Profile, ProfileError, SCHEMA_VERSION};

/// How many `inherits` levels are followed before giving up.
const MAX_DEPTH: usize = 16;

/// Loads a profile file, resolving `inherits`, then validates it.
///
/// `inherits = "name"` refers to `name.toml` in the same directory as the child file;
/// a value ending in `.toml` is treated as a path relative to that directory.
///
/// # Errors
/// Any [`ProfileError`]: unreadable file, bad TOML, missing parent, inheritance cycle,
/// unsupported schema version, wrong kind, bad field, or failed validation.
pub fn load<T: Profile>(path: &Path) -> Result<T, ProfileError> {
    let table = merged_table(path, &mut Vec::new())?;
    finish(table, path)
}

/// Parses a profile from a string with no inheritance (an `inherits` key is rejected).
/// `origin` is only used in error messages.
///
/// # Errors
/// As for [`load`]; an `inherits` key is a [`ProfileError::Field`] error.
pub fn from_str<T: Profile>(text: &str, origin: &Path) -> Result<T, ProfileError> {
    let table = parse(text, origin)?;
    if table.contains_key("inherits") {
        return Err(field_error(
            origin,
            "inherits",
            "not supported when parsing from a string; use load()",
        ));
    }
    finish(table, origin)
}

/// Serializes a profile to TOML.
///
/// # Errors
/// If the profile contains values TOML cannot represent (e.g. NaN in a required field).
pub fn to_toml_string<T: Profile>(profile: &T) -> Result<String, toml::ser::Error> {
    toml::to_string_pretty(profile)
}

fn finish<T: Profile>(table: Table, path: &Path) -> Result<T, ProfileError> {
    check_version(&table, path)?;
    check_kind::<T>(&table, path)?;
    let profile: T = serde_path_to_error::deserialize(Value::Table(table)).map_err(|e| {
        let field = e.path().to_string();
        let message = e.into_inner().message().trim().to_owned();
        ProfileError::Field {
            path: path.to_owned(),
            field,
            message,
        }
    })?;
    let issues = profile.validate();
    if issues.is_empty() {
        Ok(profile)
    } else {
        Err(ProfileError::Invalid {
            path: path.to_owned(),
            issues,
        })
    }
}

fn parse(text: &str, path: &Path) -> Result<Table, ProfileError> {
    text.parse::<Table>().map_err(|source| ProfileError::Syntax {
        path: path.to_owned(),
        source: Box::new(source),
    })
}

fn read(path: &Path) -> Result<Table, ProfileError> {
    let text = fs::read_to_string(path).map_err(|source| ProfileError::Io {
        path: path.to_owned(),
        source,
    })?;
    parse(&text, path)
}

fn merged_table(path: &Path, chain: &mut Vec<PathBuf>) -> Result<Table, ProfileError> {
    let key = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    if chain.contains(&key) || chain.len() >= MAX_DEPTH {
        let name = chain.last().map_or_else(String::new, |p| p.display().to_string());
        return Err(ProfileError::Cycle {
            path: path.to_owned(),
            name,
        });
    }
    chain.push(key);
    let table = read(path)?;
    let Some(parent) = table.get("inherits") else {
        return Ok(table);
    };
    let Some(parent) = parent.as_str() else {
        return Err(field_error(path, "inherits", "must be a string"));
    };
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let parent_path = if Path::new(parent).extension().is_some_and(|e| e == "toml") {
        dir.join(parent)
    } else {
        dir.join(format!("{parent}.toml"))
    };
    let base = merged_table(&parent_path, chain)?;
    Ok(deep_merge(base, table))
}

/// Child values override parent values; tables merge recursively; arrays are replaced.
fn deep_merge(mut base: Table, over: Table) -> Table {
    for (key, value) in over {
        match (base.get_mut(&key), value) {
            (Some(Value::Table(b)), Value::Table(o)) => {
                let merged = deep_merge(std::mem::take(b), o);
                *b = merged;
            }
            (_, value) => {
                base.insert(key, value);
            }
        }
    }
    base
}

fn check_version(table: &Table, path: &Path) -> Result<(), ProfileError> {
    let Some(v) = table.get("schema_version") else {
        return Err(field_error(path, "schema_version", "missing"));
    };
    let Some(found) = v.as_integer().and_then(|v| u32::try_from(v).ok()) else {
        return Err(field_error(
            path,
            "schema_version",
            "must be a non-negative integer",
        ));
    };
    if found > SCHEMA_VERSION {
        return Err(ProfileError::TooNew {
            path: path.to_owned(),
            found,
            supported: SCHEMA_VERSION,
        });
    }
    // Migrations from older versions go here once schema v2 exists (PROJ-002).
    if found < 1 {
        return Err(field_error(path, "schema_version", "must be at least 1"));
    }
    Ok(())
}

fn check_kind<T: Profile>(table: &Table, path: &Path) -> Result<(), ProfileError> {
    match table.get("kind").and_then(Value::as_str) {
        Some(found) if found == T::KIND.as_str() => Ok(()),
        Some(found) => Err(ProfileError::WrongKind {
            path: path.to_owned(),
            expected: T::KIND,
            found: found.to_owned(),
        }),
        None => Err(field_error(path, "kind", "missing")),
    }
}

fn field_error(path: &Path, field: &str, message: &str) -> ProfileError {
    ProfileError::Field {
        path: path.to_owned(),
        field: field.to_owned(),
        message: message.to_owned(),
    }
}
