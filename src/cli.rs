use std::path::PathBuf;

use chrono::NaiveDate;
use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "solar-calendar",
    version,
    about = "Generate an offline solar calendar dashboard"
)]
pub struct Cli {
    /// TOML configuration file
    #[arg(long, global = true, default_value = "config.toml")]
    pub config: PathBuf,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Generate SVG dashboards for the local day or an explicit date
    Generate {
        /// ISO 8601 local calendar date (1900–2100)
        #[arg(long, value_parser = parse_date, conflicts_with = "daily")]
        date: Option<NaiveDate>,

        /// Skip an already published local date and reject missed dates
        #[arg(long)]
        daily: bool,

        /// Override the configured output directory
        #[arg(long)]
        output_dir: Option<PathBuf>,
    },
    /// Validate the TOML configuration without generating files
    Validate,
}

fn parse_date(input: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(input, "%Y-%m-%d")
        .map_err(|_| format!("invalid ISO 8601 date: {input} (expected YYYY-MM-DD)"))
}
