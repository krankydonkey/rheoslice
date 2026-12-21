// SPDX-License-Identifier: AGPL-3.0-or-later
//! rheoslice command-line interface.

mod printer;

use clap::{Parser, Subcommand};

/// Physics-based extrusion compensation and brick layers for 3D printing.
#[derive(Debug, Parser)]
#[command(name = "rheoslice", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Printer profile commands.
    #[command(subcommand)]
    Printer(printer::PrinterCommand),
}

fn main() -> anyhow::Result<()> {
    match Cli::parse().command {
        Command::Printer(cmd) => printer::run(cmd),
    }
}
