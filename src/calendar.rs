use anyhow::{Context, Result, ensure};
use chrono::{DateTime, Datelike, NaiveDate, Utc};
use chrono_tz::Tz;

use crate::astronomy::{calculate_annual_daylight, calculate_daily, calculate_seasonal_events};
use crate::config::Config;
use crate::model::DashboardModel;

/// Resolve a dashboard date from an instant in the observer's own timezone.
pub fn local_dashboard_date(timezone: Tz, now: DateTime<Utc>) -> NaiveDate {
    now.with_timezone(&timezone).date_naive()
}

/// Assemble a deterministic dashboard for one requested local calendar date.
pub fn build_dashboard(config: &Config, date: NaiveDate) -> Result<DashboardModel> {
    let year = date.year();
    ensure!(
        (1900..=2100).contains(&year),
        "date {date} is outside 1900–2100"
    );

    let daily = calculate_daily(&config.location, date)
        .with_context(|| format!("calculating solar data for {date}"))?;
    let annual_daylight = calculate_annual_daylight(&config.location, year)
        .with_context(|| format!("calculating daylight calendar for {year}"))?;
    let seasonal_events = calculate_seasonal_events(year)
        .with_context(|| format!("calculating seasonal events for {year}"))?;

    // At a daily granularity an event on the requested date is still upcoming,
    // regardless of its UTC clock time or the user's timezone offset.
    let next_seasonal_event = if let Some(event) = seasonal_events.iter().find(|event| {
        event
            .timestamp
            .with_timezone(&config.location.timezone)
            .date_naive()
            >= date
    }) {
        event.clone()
    } else {
        calculate_seasonal_events(year + 1)
            .with_context(|| format!("calculating next seasonal event after {date}"))?
            .into_iter()
            .find(|event| {
                event
                    .timestamp
                    .with_timezone(&config.location.timezone)
                    .date_naive()
                    >= date
            })
            .context("no next seasonal event in the following year")?
    };
    let next_date = next_seasonal_event
        .timestamp
        .with_timezone(&config.location.timezone)
        .date_naive();
    let days_until_next_event = (next_date - date).num_days() as u32;
    let days_in_year = annual_daylight.len() as u32;
    let day_of_year = date.ordinal();

    Ok(DashboardModel {
        title: config.dashboard.title.clone(),
        location: config.location.clone(),
        daily,
        annual_daylight,
        seasonal_events,
        next_seasonal_event,
        days_until_next_event,
        day_of_year,
        days_in_year,
        year_progress: f64::from(day_of_year) / f64::from(days_in_year),
    })
}
