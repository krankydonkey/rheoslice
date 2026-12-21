// SPDX-License-Identifier: AGPL-3.0-or-later
//! `rheoslice printer …` commands.

use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use clap::{Args, Subcommand};
use rheo_profile::load::to_toml_string;
use rheo_profile::moonraker::printer_from_moonraker;

#[derive(Debug, Subcommand)]
pub enum PrinterCommand {
    /// Build a printer profile from a running Klipper/Kalico via Moonraker (read-only).
    Import(ImportArgs),
}

#[derive(Debug, Args)]
pub struct ImportArgs {
    /// Moonraker base URL, e.g. http://printer.local:7125
    #[arg(long, conflicts_with = "settings_file")]
    moonraker: Option<String>,
    /// Use a saved `/printer/objects/query?configfile=settings` response instead of a live printer.
    #[arg(long, requires = "name")]
    settings_file: Option<PathBuf>,
    /// Saved `/printer/info` response (optional, with --settings-file).
    #[arg(long, requires = "settings_file")]
    info_file: Option<PathBuf>,
    /// Profile name (default: the printer's hostname).
    #[arg(long)]
    name: Option<String>,
    /// Output TOML file.
    #[arg(short, long)]
    output: PathBuf,
    /// Overwrite the output file if it exists.
    #[arg(long)]
    force: bool,
}

pub fn run(cmd: PrinterCommand) -> Result<()> {
    match cmd {
        PrinterCommand::Import(args) => import(&args),
    }
}

fn import(args: &ImportArgs) -> Result<()> {
    if args.output.exists() && !args.force {
        bail!("{} exists; pass --force to overwrite", args.output.display());
    }
    let (settings, info) = match (&args.moonraker, &args.settings_file) {
        (Some(url), _) => {
            let base = url.trim_end_matches('/');
            let settings = get_json(&format!("{base}/printer/objects/query?configfile=settings"))?;
            let info = get_json(&format!("{base}/printer/info")).ok();
            (settings, info)
        }
        (None, Some(path)) => {
            let settings = read_json(path)?;
            let info = args.info_file.as_deref().map(read_json).transpose()?;
            (settings, info)
        }
        (None, None) => bail!("pass --moonraker URL or --settings-file FILE"),
    };

    let name = args
        .name
        .clone()
        .or_else(|| {
            info.as_ref()
                .and_then(|i| i.pointer("/result/hostname"))
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "Imported printer".to_owned());

    let import = printer_from_moonraker(&name, &settings, info.as_ref())?;
    let mut text = format!(
        "# Imported by rheoslice {} from Moonraker.\n",
        env!("CARGO_PKG_VERSION")
    );
    if !import.warnings.is_empty() {
        text.push_str("# Check these before use:\n");
        for warning in &import.warnings {
            text.push_str(&format!("#   - {warning}\n"));
        }
    }
    text.push_str(&to_toml_string(&import.profile)?);
    std::fs::write(&args.output, text).with_context(|| format!("writing {}", args.output.display()))?;

    eprintln!("wrote {}", args.output.display());
    for warning in &import.warnings {
        eprintln!("warning: {warning}");
    }
    Ok(())
}

fn get_json(url: &str) -> Result<serde_json::Value> {
    let body = ureq::get(url)
        .timeout(Duration::from_secs(10))
        .call()
        .with_context(|| format!("GET {url}"))?
        .into_string()
        .with_context(|| format!("reading response from {url}"))?;
    serde_json::from_str(&body).with_context(|| format!("parsing JSON from {url}"))
}

fn read_json(path: &std::path::Path) -> Result<serde_json::Value> {
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))
}
