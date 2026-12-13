use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Tz;

#[derive(Clone, Debug)]
pub struct Location {
    pub name: String,
    pub latitude: f64,
    pub longitude: f64,
    pub timezone: Tz,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Compact,
    Full,
}

impl Layout {
    pub const ALL: [Self; 2] = [Self::Compact, Self::Full];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
}

impl Theme {
    pub fn slug(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DaylightState {
    Normal,
    PolarDay,
    PolarNight,
    Transition,
}

#[derive(Clone, Debug)]
pub struct DaylightInterval {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

#[derive(Clone, Debug)]
pub struct SolarSample {
    pub timestamp: DateTime<Utc>,
    pub elevation: f64,
    pub azimuth: f64,
}

#[derive(Clone, Debug)]
pub struct DailySolarData {
    pub date: NaiveDate,
    pub start_utc: DateTime<Utc>,
    pub end_utc: DateTime<Utc>,
    pub sunrise: Option<DateTime<Utc>>,
    pub sunset: Option<DateTime<Utc>>,
    pub solar_noon: Option<DateTime<Utc>>,
    pub daylight_seconds: u32,
    pub night_seconds: u32,
    pub civil_day_seconds: u32,
    pub daylight_delta_seconds: i64,
    pub state: DaylightState,
    pub samples: Vec<SolarSample>,
    pub daylight_intervals: Vec<DaylightInterval>,
}

#[derive(Clone, Debug)]
pub struct AnnualDaylightPoint {
    pub date: NaiveDate,
    pub daylight_seconds: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeasonalEventKind {
    MarchEquinox,
    JuneSolstice,
    SeptemberEquinox,
    DecemberSolstice,
}

impl SeasonalEventKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::MarchEquinox => "March equinox",
            Self::JuneSolstice => "June solstice",
            Self::SeptemberEquinox => "September equinox",
            Self::DecemberSolstice => "December solstice",
        }
    }
}

#[derive(Clone, Debug)]
pub struct SeasonalEvent {
    pub kind: SeasonalEventKind,
    pub timestamp: DateTime<Utc>,
}

#[derive(Clone, Debug)]
pub struct DashboardModel {
    pub title: String,
    pub location: Location,
    pub daily: DailySolarData,
    pub annual_daylight: Vec<AnnualDaylightPoint>,
    pub seasonal_events: Vec<SeasonalEvent>,
    pub next_seasonal_event: SeasonalEvent,
    pub days_until_next_event: u32,
    pub day_of_year: u32,
    pub days_in_year: u32,
    pub year_progress: f64,
}
