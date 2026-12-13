use anyhow::{Context, Result, bail, ensure};
use chrono::{DateTime, Datelike, NaiveDate, TimeZone, Utc};
use chrono_tz::Tz;
use solunatus::astro::Location as AstroLocation;
use solunatus::astro::seasons::{SeasonalEventKind as SolsticeKind, seasonal_events};
use solunatus::astro::sun::{solar_noon, solar_position};

use crate::model::{
    AnnualDaylightPoint, DailySolarData, DaylightInterval, DaylightState, Location, SeasonalEvent,
    SeasonalEventKind, SolarSample,
};

// solar_position returns the geometric centre of the sun, not its refracted upper limb.
const HORIZON_ALTITUDE: f64 = -0.833;
const TRAJECTORY_STEP_SECONDS: i64 = 300;
const ANNUAL_STEP_SECONDS: i64 = 1_200;

#[derive(Clone, Copy)]
struct Knot {
    second: i64,
    altitude: f64,
    azimuth: f64,
}

impl Knot {
    fn horizon(self) -> f64 {
        self.altitude - HORIZON_ALTITUDE
    }

    fn sample(self) -> SolarSample {
        SolarSample {
            timestamp: utc_at(self.second),
            elevation: self.altitude,
            azimuth: self.azimuth,
        }
    }
}

struct DayAnalysis {
    sunrise: Option<DateTime<Utc>>,
    sunset: Option<DateTime<Utc>>,
    solar_noon: Option<DateTime<Utc>>,
    daylight_seconds: u32,
    state: DaylightState,
    samples: Vec<SolarSample>,
    daylight_intervals: Vec<DaylightInterval>,
}

/// Calculate all sunlit intervals within a local civil date, including dates with DST changes.
pub fn calculate_daily(location: &Location, date: NaiveDate) -> Result<DailySolarData> {
    ensure!(
        (1900..=2100).contains(&date.year()),
        "date {date} is outside 1900–2100"
    );
    let observer = observer(location)?;
    let (start, end) = civil_bounds(location.timezone, date)?
        .with_context(|| format!("local date {date} does not exist in {}", location.timezone))?;
    let today = analyze_day(
        &observer,
        location.timezone,
        start,
        end,
        TRAJECTORY_STEP_SECONDS,
        true,
    );

    let yesterday_date = date.pred_opt().context("date has no preceding day")?;
    let yesterday_seconds = match civil_bounds(location.timezone, yesterday_date)? {
        Some((previous_start, previous_end)) => {
            analyze_day(
                &observer,
                location.timezone,
                previous_start,
                previous_end,
                ANNUAL_STEP_SECONDS,
                false,
            )
            .daylight_seconds
        }
        None => 0, // The preceding local date was skipped when the date line moved.
    };
    let civil_day_seconds = duration_seconds(start, end);

    Ok(DailySolarData {
        date,
        start_utc: start,
        end_utc: end,
        sunrise: today.sunrise,
        sunset: today.sunset,
        solar_noon: today.solar_noon,
        daylight_seconds: today.daylight_seconds,
        night_seconds: civil_day_seconds - today.daylight_seconds,
        civil_day_seconds,
        daylight_delta_seconds: i64::from(today.daylight_seconds) - i64::from(yesterday_seconds),
        state: today.state,
        samples: today.samples,
        daylight_intervals: today.daylight_intervals,
    })
}

/// Calculate daylight for each calendar date without constructing daily chart trajectories.
pub fn calculate_annual_daylight(
    location: &Location,
    year: i32,
) -> Result<Vec<AnnualDaylightPoint>> {
    ensure!(
        (1900..=2100).contains(&year),
        "year {year} is outside 1900–2100"
    );
    let observer = observer(location)?;
    let mut date = NaiveDate::from_ymd_opt(year, 1, 1).context("invalid annual start date")?;
    let year_end = NaiveDate::from_ymd_opt(year + 1, 1, 1).context("invalid annual end date")?;
    let mut points = Vec::with_capacity((year_end - date).num_days() as usize);

    while date < year_end {
        // A date skipped by a date-line change still occupies one slot on the annual axis.
        let daylight_seconds = match civil_bounds(location.timezone, date)? {
            Some((start, end)) => {
                analyze_day(
                    &observer,
                    location.timezone,
                    start,
                    end,
                    ANNUAL_STEP_SECONDS,
                    false,
                )
                .daylight_seconds
            }
            None => 0,
        };
        points.push(AnnualDaylightPoint {
            date,
            daylight_seconds,
        });
        date = date.succ_opt().context("annual date overflow")?;
    }
    Ok(points)
}

/// Meeus equinox and solstice instants, in UTC. The adjacent year is also needed
/// to find the next event in late December of the last supported dashboard year.
pub fn calculate_seasonal_events(year: i32) -> Result<Vec<SeasonalEvent>> {
    ensure!(
        (1900..=2101).contains(&year),
        "season year {year} is outside 1900–2101"
    );
    let events = seasonal_events(year)
        .into_iter()
        .map(|event| SeasonalEvent {
            kind: match event.kind {
                SolsticeKind::MarchEquinox => SeasonalEventKind::MarchEquinox,
                SolsticeKind::JuneSolstice => SeasonalEventKind::JuneSolstice,
                SolsticeKind::SeptemberEquinox => SeasonalEventKind::SeptemberEquinox,
                SolsticeKind::DecemberSolstice => SeasonalEventKind::DecemberSolstice,
            },
            timestamp: event.datetime,
        })
        .collect::<Vec<_>>();
    ensure!(events.len() == 4, "expected four seasonal events in {year}");
    Ok(events)
}

fn observer(location: &Location) -> Result<AstroLocation> {
    AstroLocation::new(location.latitude, location.longitude)
        .map_err(anyhow::Error::msg)
        .with_context(|| format!("invalid coordinates for {}", location.name))
}

/// Find the first UTC instant at which the local wall clock reaches `date 00:00`.
/// Direct timezone conversion covers the common case, including ambiguous midnights.
/// Searching UTC also covers nonexistent midnights and dates skipped by the date line.
fn midnight_utc(timezone: Tz, date: NaiveDate) -> Result<DateTime<Utc>> {
    let midnight = date
        .and_hms_opt(0, 0, 0)
        .context("invalid local midnight")?;
    if let Some(local) = timezone.from_local_datetime(&midnight).earliest() {
        return Ok(local.with_timezone(&Utc));
    }

    let centre = midnight.and_utc().timestamp();
    let lo = centre - 2 * 86_400;
    let hi = centre + 2 * 86_400;
    let mut previous = lo;
    ensure!(
        utc_at(previous).with_timezone(&timezone).naive_local() < midnight,
        "could not bracket local midnight {date} in {timezone}"
    );

    // Scan, rather than assuming a monotone wall clock: timezone offsets can
    // jump across midnight, even across an entire date.
    for current in ((lo + 900)..=hi).step_by(900) {
        if utc_at(current).with_timezone(&timezone).naive_local() >= midnight {
            let mut low = previous;
            let mut high = current;
            while high - low > 1 {
                let mid = low + (high - low) / 2;
                if utc_at(mid).with_timezone(&timezone).naive_local() >= midnight {
                    high = mid;
                } else {
                    low = mid;
                }
            }
            return Ok(utc_at(high));
        }
        previous = current;
    }
    bail!("could not find local midnight {date} in {timezone}")
}

fn civil_bounds(timezone: Tz, date: NaiveDate) -> Result<Option<(DateTime<Utc>, DateTime<Utc>)>> {
    let next = date.succ_opt().context("local date overflow")?;
    let start = midnight_utc(timezone, date)
        .with_context(|| format!("finding start of {date} in {timezone}"))?;
    let end = midnight_utc(timezone, next)
        .with_context(|| format!("finding end of {date} in {timezone}"))?;
    ensure!(end >= start, "invalid UTC bounds for {date} in {timezone}");
    Ok((end > start).then_some((start, end)))
}

fn duration_seconds(start: DateTime<Utc>, end: DateTime<Utc>) -> u32 {
    (end - start).num_seconds() as u32
}

fn utc_at(second: i64) -> DateTime<Utc> {
    // All callers operate on supported dates (1899–2101), well within Chrono's range.
    DateTime::from_timestamp(second, 0).expect("supported date must have a UTC timestamp")
}

fn position(observer: &AstroLocation, second: i64) -> Knot {
    let value = solar_position(observer, &utc_at(second));
    Knot {
        second,
        altitude: value.altitude,
        azimuth: value.azimuth,
    }
}

/// Narrow an extremum of the continuous solar altitude to one UTC second.
/// Inserting extrema prevents a short sunrise/sunset pair hidden between two
/// same-sign grid points from being misclassified as polar night/day.
fn refine_extremum(observer: &AstroLocation, mut low: i64, mut high: i64, maximum: bool) -> Knot {
    while high - low > 3 {
        let third = (high - low) / 3;
        let left = position(observer, low + third);
        let right = position(observer, high - third);
        if (left.altitude < right.altitude) == maximum {
            low = left.second;
        } else {
            high = right.second;
        }
    }
    let mut best = position(observer, low);
    for second in low + 1..=high {
        let candidate = position(observer, second);
        if (candidate.altitude > best.altitude) == maximum {
            best = candidate;
        }
    }
    best
}

fn refine_crossing(observer: &AstroLocation, mut left: Knot, mut right: Knot) -> i64 {
    while right.second - left.second > 1 {
        let middle = position(observer, left.second + (right.second - left.second) / 2);
        if (middle.horizon() >= 0.0) == (left.horizon() >= 0.0) {
            left = middle;
        } else {
            right = middle;
        }
    }
    if left.horizon().abs() <= right.horizon().abs() {
        left.second
    } else {
        right.second
    }
}

fn analyze_day(
    observer: &AstroLocation,
    timezone: Tz,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    step_seconds: i64,
    include_samples: bool,
) -> DayAnalysis {
    let start_second = start.timestamp();
    let end_second = end.timestamp();
    let mut knots = Vec::with_capacity(((end_second - start_second) / step_seconds + 2) as usize);
    let mut second = start_second;
    while second < end_second {
        knots.push(position(observer, second));
        second = (second + step_seconds).min(end_second);
    }
    knots.push(position(observer, end_second));

    // The transit is a meridian crossing, not necessarily the day's altitude
    // maximum: near the pole, seasonal elevation change can dominate the cycle.
    let transit = if include_samples {
        [start - chrono::Duration::days(1), start, end]
            .into_iter()
            .map(|candidate| {
                solar_noon(observer, &candidate.with_timezone(&timezone)).with_timezone(&Utc)
            })
            .find(|candidate| *candidate >= start && *candidate < end)
    } else {
        None
    };

    // The first/last altitude extremum can occur in the first/last sampling
    // bin. Exterior knots make those boundary knots eligible as brackets.
    let mut bracketing = Vec::with_capacity(knots.len() + 2);
    bracketing.push(position(observer, start_second - step_seconds));
    bracketing.extend(knots.iter().copied());
    bracketing.push(position(observer, end_second + step_seconds));
    let mut extrema = Vec::new();
    for triple in bracketing.windows(3) {
        let maximum =
            triple[1].altitude >= triple[0].altitude && triple[1].altitude >= triple[2].altitude;
        let minimum =
            triple[1].altitude <= triple[0].altitude && triple[1].altitude <= triple[2].altitude;
        if maximum || minimum {
            let extreme = refine_extremum(observer, triple[0].second, triple[2].second, maximum);
            if extreme.second > start_second && extreme.second < end_second {
                extrema.push(extreme);
            }
        }
    }
    knots.extend(extrema);
    knots.sort_unstable_by_key(|knot| knot.second);
    knots.dedup_by_key(|knot| knot.second);

    let mut samples = if include_samples {
        knots.iter().copied().map(Knot::sample).collect()
    } else {
        Vec::new()
    };
    // (instant, rising). There can be more than two crossings near the polar circles.
    let mut crossings = Vec::new();
    if knots[0].horizon().abs() < 1e-9 {
        let before = position(observer, start_second - 1).horizon();
        let after = position(observer, start_second + 1).horizon();
        if before < 0.0 && after > 0.0 {
            crossings.push((start_second, true));
        } else if before > 0.0 && after < 0.0 {
            crossings.push((start_second, false));
        }
    }
    for pair in knots.windows(2) {
        let left = pair[0].horizon();
        let right = pair[1].horizon();
        let rising = left < 0.0 && right >= 0.0;
        let setting = left > 0.0 && right <= 0.0;
        if rising || setting {
            let instant = refine_crossing(observer, pair[0], pair[1]);
            if crossings.last().is_none_or(|last| last.0 != instant) {
                crossings.push((instant, rising));
            }
        }
    }
    crossings.sort_unstable_by_key(|crossing| crossing.0);

    let mut sunrise = None;
    let mut sunset = None;
    let mut intervals = Vec::new();
    let initially_sunlit =
        knots[0].horizon() > 0.0 || (knots[0].horizon() == 0.0 && knots[1].horizon() > 0.0);
    let mut open = initially_sunlit.then_some(start);
    for (instant, rising) in &crossings {
        let timestamp = utc_at(*instant);
        if *rising {
            sunrise.get_or_insert(timestamp);
            if open.is_none() {
                open = Some(timestamp);
            }
        } else {
            sunset = Some(timestamp);
            if let Some(interval_start) = open.take()
                && timestamp > interval_start
            {
                intervals.push(DaylightInterval {
                    start: interval_start,
                    end: timestamp,
                });
            }
        }
        if include_samples {
            samples.push(position(observer, *instant).sample());
        }
    }
    if let Some(interval_start) = open
        && end > interval_start
    {
        intervals.push(DaylightInterval {
            start: interval_start,
            end,
        });
    }
    if include_samples {
        if let Some(noon) = transit {
            samples.push(position(observer, noon.timestamp()).sample());
        }
        samples.sort_unstable_by_key(|sample| sample.timestamp);
        samples.dedup_by_key(|sample| sample.timestamp);
    }

    let daylight_seconds = intervals
        .iter()
        .map(|interval| duration_seconds(interval.start, interval.end))
        .sum();
    let state = if crossings.is_empty() {
        if initially_sunlit {
            DaylightState::PolarDay
        } else {
            DaylightState::PolarNight
        }
    } else if crossings.len() == 2
        && crossings[0].1
        && !crossings[1].1
        && intervals.len() == 1
        && intervals[0].start > start
        && intervals[0].end < end
    {
        DaylightState::Normal
    } else {
        DaylightState::Transition
    };
    DayAnalysis {
        sunrise,
        sunset,
        solar_noon: transit,
        daylight_seconds,
        state,
        samples,
        daylight_intervals: intervals,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn location(timezone: Tz, latitude: f64, longitude: f64) -> Location {
        Location {
            name: "Test location".into(),
            latitude,
            longitude,
            timezone,
        }
    }

    #[test]
    fn daylight_uses_actual_length_of_dst_dates() {
        let new_york = location(chrono_tz::America::New_York, 40.7128, -74.0060);
        for (month, day, expected_seconds) in [(3, 8, 82_800), (11, 1, 90_000)] {
            let date = NaiveDate::from_ymd_opt(2026, month, day).unwrap();
            let daily = calculate_daily(&new_york, date).unwrap();
            assert_eq!(daily.civil_day_seconds, expected_seconds);
            assert_eq!(
                daily.daylight_seconds + daily.night_seconds,
                expected_seconds
            );
            assert!(daily.daylight_intervals.iter().all(|interval| {
                interval.start >= daily.start_utc && interval.end <= daily.end_utc
            }));
            assert!(daily.samples.windows(2).all(|pair| {
                let seconds = (pair[1].timestamp - pair[0].timestamp).num_seconds();
                seconds > 0 && seconds <= TRAJECTORY_STEP_SECONDS
            }));
        }
    }

    #[test]
    fn skipped_date_has_no_local_day_and_next_day_uses_zero_delta_baseline() {
        let apia = location(chrono_tz::Pacific::Apia, -13.8333, -171.75);
        let skipped = NaiveDate::from_ymd_opt(2011, 12, 30).unwrap();
        assert!(calculate_daily(&apia, skipped).is_err());
        let next = calculate_daily(&apia, skipped.succ_opt().unwrap()).unwrap();
        assert_eq!(next.civil_day_seconds, 86_400);
        assert_eq!(
            next.daylight_delta_seconds,
            i64::from(next.daylight_seconds)
        );
    }

    #[test]
    fn solar_noon_survives_monotonic_polar_elevation() {
        let pole = location(chrono_tz::UTC, 89.99, 0.0);
        let daily = calculate_daily(&pole, NaiveDate::from_ymd_opt(2026, 3, 20).unwrap()).unwrap();
        let noon = daily
            .solar_noon
            .expect("the solar meridian still transits near the pole");
        assert!(noon >= daily.start_utc && noon < daily.end_utc);
    }

    #[test]
    fn first_bin_polar_midnight_gap_is_not_lost() {
        let date = NaiveDate::from_ymd_opt(2026, 6, 21).unwrap();
        let start = date.and_hms_opt(0, 0, 0).unwrap().and_utc().timestamp();
        // Locate a longitude whose solar minimum falls inside the first five
        // minutes, then a latitude where just that short interval is dark.
        let longitude = (-20..=20)
            .map(|i| i as f64 / 20.0)
            .find(|lon| {
                let observer = AstroLocation::new(65.73, *lon).unwrap();
                let first = position(&observer, start).altitude;
                let middle = position(&observer, start + 150).altitude;
                let last = position(&observer, start + 300).altitude;
                middle < first && middle < last
            })
            .expect("solar midnight can be placed in the first sampling bin");
        let mut lower = 65.0;
        let mut upper = 67.0;
        for _ in 0..36 {
            let latitude = (lower + upper) / 2.0;
            let observer = AstroLocation::new(latitude, longitude).unwrap();
            if position(&observer, start + 150).horizon() > 0.0 {
                upper = latitude;
            } else {
                lower = latitude;
            }
        }
        let observer = AstroLocation::new(upper, longitude).unwrap();
        let gap = position(&observer, start)
            .altitude
            .min(position(&observer, start + 300).altitude)
            - position(&observer, start + 150).altitude;
        let latitude = upper - gap / 3.0;
        let observer = AstroLocation::new(latitude, longitude).unwrap();
        assert!(position(&observer, start).horizon() > 0.0);
        assert!(position(&observer, start + 150).horizon() < 0.0);
        assert!(position(&observer, start + 300).horizon() > 0.0);
        let site = location(chrono_tz::UTC, latitude, longitude);
        let daily = calculate_daily(&site, date).unwrap();
        assert_eq!(daily.state, DaylightState::Transition);
        assert!(daily.sunrise.is_some() && daily.sunset.is_some());
        assert!(daily.daylight_seconds > 86_100 && daily.daylight_seconds < 86_400);
        let annual = calculate_annual_daylight(&site, 2026).unwrap();
        assert_eq!(
            annual[date.ordinal0() as usize].daylight_seconds,
            daily.daylight_seconds
        );
    }

    #[test]
    fn sunrise_and_sunset_are_geometric_threshold_crossings() {
        let stockholm = location(chrono_tz::Europe::Stockholm, 59.33, 18.07);
        let date = NaiveDate::from_ymd_opt(2026, 6, 21).unwrap();
        let daily = calculate_daily(&stockholm, date).unwrap();
        let observer = observer(&stockholm).unwrap();
        for event in [daily.sunrise.unwrap(), daily.sunset.unwrap()] {
            let altitude = solar_position(&observer, &event).altitude;
            assert!((altitude - HORIZON_ALTITUDE).abs() < 0.01);
        }
    }
}
