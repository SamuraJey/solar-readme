use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use chrono_tz::Tz;
use serde::Deserialize;

use crate::model::{Location, Theme};

#[derive(Clone, Debug)]
pub struct Config {
    pub location: Location,
    pub dashboard: DashboardConfig,
    pub output: OutputConfig,
}

#[derive(Clone, Debug)]
pub struct DashboardConfig {
    pub title: String,
    pub themes: Vec<Theme>,
}

#[derive(Clone, Debug)]
pub struct OutputConfig {
    pub directory: PathBuf,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    location: RawLocation,
    dashboard: RawDashboard,
    output: RawOutput,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLocation {
    name: String,
    latitude: f64,
    longitude: f64,
    timezone: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDashboard {
    title: String,
    themes: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawOutput {
    directory: PathBuf,
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        let text = fs::read_to_string(path)
            .with_context(|| format!("failed to read configuration {}", path.display()))?;
        let mut config = Self::from_toml(&text)
            .with_context(|| format!("invalid configuration {}", path.display()))?;
        if config.output.directory.is_relative() {
            config.output.directory = path
                .parent()
                .unwrap_or_else(|| Path::new(""))
                .join(&config.output.directory);
        }
        Ok(config)
    }

    pub fn from_toml(input: &str) -> Result<Self> {
        let raw: RawConfig = toml::from_str(input).context("invalid TOML or unknown setting")?;
        ensure!(
            raw.location.latitude.is_finite() && (-90.0..=90.0).contains(&raw.location.latitude),
            "latitude must be finite and between -90 and 90 degrees"
        );
        ensure!(
            raw.location.longitude.is_finite()
                && (-180.0..=180.0).contains(&raw.location.longitude),
            "longitude must be finite and between -180 and 180 degrees"
        );
        validate_label("location name", &raw.location.name)?;
        validate_label("dashboard title", &raw.dashboard.title)?;
        let timezone: Tz = raw
            .location
            .timezone
            .parse()
            .map_err(|_| anyhow::anyhow!("invalid IANA timezone: {}", raw.location.timezone))?;
        ensure!(
            !raw.dashboard.themes.is_empty(),
            "at least one theme is required"
        );
        let mut themes = Vec::with_capacity(raw.dashboard.themes.len());
        for name in raw.dashboard.themes {
            let theme = match name.as_str() {
                "light" => Theme::Light,
                "dark" => Theme::Dark,
                _ => bail!("unknown theme: {name} (expected light or dark)"),
            };
            ensure!(!themes.contains(&theme), "duplicate theme: {name}");
            themes.push(theme);
        }
        ensure!(
            !raw.output.directory.as_os_str().is_empty(),
            "output directory cannot be empty"
        );
        Ok(Self {
            location: Location {
                name: raw.location.name,
                latitude: raw.location.latitude,
                longitude: raw.location.longitude,
                timezone,
            },
            dashboard: DashboardConfig {
                title: raw.dashboard.title,
                themes,
            },
            output: OutputConfig {
                directory: raw.output.directory,
            },
        })
    }
}

fn validate_label(field: &str, value: &str) -> Result<()> {
    ensure!(
        !value.trim().is_empty()
            && value.chars().count() <= 100
            && !value.chars().any(char::is_control),
        "{field} must be 1–100 visible characters"
    );
    Ok(())
}
