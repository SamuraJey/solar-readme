use anyhow::{Result, ensure};
use chrono::{Datelike, Utc};
use clap::Parser;
use solar_calendar::calendar::{build_dashboard, local_dashboard_date};
use solar_calendar::cli::{Cli, Command};
use solar_calendar::config::Config;
use solar_calendar::model::Layout;
use solar_calendar::output::{daily_is_current, write_dashboards};
use solar_calendar::render::render_dashboard;
use tracing_subscriber::EnvFilter;

fn main() -> std::process::ExitCode {
    if let Err(error) = run() {
        eprintln!("{error:#}");
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}

fn run() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn")),
        )
        .with_target(false)
        .without_time()
        .try_init()
        .map_err(|error| anyhow::anyhow!("initializing logging: {error}"))?;
    let cli = Cli::parse();
    let config = Config::load(&cli.config)?;
    match cli.command {
        Command::Validate => {
            println!(
                "Configuration valid: {} ({})",
                config.location.name, config.location.timezone
            );
        }
        Command::Generate {
            date,
            daily,
            output_dir,
        } => {
            let date =
                date.unwrap_or_else(|| local_dashboard_date(config.location.timezone, Utc::now()));
            ensure!(
                (1900..=2100).contains(&date.year()),
                "dashboard date must be between 1900 and 2100"
            );
            let directory = output_dir.as_deref().unwrap_or(&config.output.directory);
            if daily && daily_is_current(directory, &config.dashboard.themes, date)? {
                println!("Solar Calendar already up to date for {date}");
                return Ok(());
            }
            let model = build_dashboard(&config, date)?;
            let mut dashboards =
                Vec::with_capacity(config.dashboard.themes.len() * Layout::ALL.len());
            for &theme in &config.dashboard.themes {
                for layout in Layout::ALL {
                    dashboards.push((theme, layout, render_dashboard(&model, theme, layout)?));
                }
            }
            let updated = write_dashboards(directory, date, &dashboards)?;
            println!("Solar Calendar for {date}: {updated} file(s) updated");
        }
    }
    Ok(())
}
