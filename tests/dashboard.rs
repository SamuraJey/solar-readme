use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use chrono::{Datelike, NaiveDate, Timelike};
use chrono_tz::Tz;
use solar_calendar::astronomy::{
    calculate_annual_daylight, calculate_daily, calculate_seasonal_events,
};
use solar_calendar::calendar::{build_dashboard, local_dashboard_date};
use solar_calendar::config::Config;
use solar_calendar::model::{DaylightState, Layout, Location, SeasonalEventKind, Theme};
use solar_calendar::output::{daily_is_current, validate_svg};
use solar_calendar::render::render_dashboard;
use tempfile::tempdir;

fn day(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

fn location(latitude: f64, longitude: f64, zone: Tz) -> Location {
    Location {
        name: "Reference".into(),
        latitude,
        longitude,
        timezone: zone,
    }
}

fn config(latitude: f64, longitude: f64, zone: Tz) -> Config {
    Config::from_toml(&format!(
        r#"
[location]
name = "Reference"
latitude = {latitude}
longitude = {longitude}
timezone = "{zone}"
[dashboard]
title = "Solar Year"
themes = ["light", "dark"]
[output]
directory = "output"
"#
    ))
    .unwrap()
}

fn cli(config: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_solar-calendar"))
        .arg("--config")
        .arg(config)
        .args(arguments)
        .output()
        .unwrap()
}

fn config_file(dir: &Path) -> std::path::PathBuf {
    let path = dir.join("config.toml");
    fs::write(
        &path,
        r#"
[location]
name = "UTC reference"
latitude = 40.7128
longitude = -74.006
 timezone = "UTC"
[dashboard]
title = "Solar Year"
themes = ["light", "dark"]
[output]
directory = "output"
"#,
    )
    .unwrap();
    path
}

#[test]
fn usno_portland_2026_summer_solstice_agrees_with_minute_reference() {
    // USNO, 2026-06-21, Portland (50.55 N, 2.44 W), UTC+01:
    // https://aa.usno.navy.mil/calculated/rstt/oneday?date=2026-06-21&dst=false&label=Portland&lat=50.55&lon=-2.44&submit=Get%2BData&tz=1.00&tz_label=false&tz_sign=1
    // Rise 04:58, upper transit 13:12, set 21:26 (published to nearest minute).
    let site = location(50.55, -2.44, chrono_tz::Europe::London);
    let data = calculate_daily(&site, day(2026, 6, 21)).unwrap();
    assert_eq!(data.state, DaylightState::Normal);
    for (instant, reference_minutes) in [
        (data.sunrise.unwrap(), 4 * 60 + 58),
        (data.solar_noon.unwrap(), 13 * 60 + 12),
        (data.sunset.unwrap(), 21 * 60 + 26),
    ] {
        let clock = instant.with_timezone(&site.timezone);
        let seconds = i64::from(clock.hour() * 3600 + clock.minute() * 60 + clock.second());
        assert!(
            (seconds - reference_minutes * 60).abs() <= 120,
            "{clock} differs from USNO reference"
        );
    }
    assert!(data.daylight_seconds > 16 * 3600);
    assert!(data.daylight_seconds < 17 * 3600);
}

#[test]
fn usno_2026_seasons_agree_with_minute_reference() {
    // https://aa.usno.navy.mil/calculated/seasons?dst=false&submit=Get%20Data&tz=0&tz_label=true&tz_sign=1&year=2026
    let reference = [
        (SeasonalEventKind::MarchEquinox, day(2026, 3, 20), 14, 46),
        (SeasonalEventKind::JuneSolstice, day(2026, 6, 21), 8, 24),
        (SeasonalEventKind::SeptemberEquinox, day(2026, 9, 23), 0, 5),
        (
            SeasonalEventKind::DecemberSolstice,
            day(2026, 12, 21),
            20,
            50,
        ),
    ];
    let events = calculate_seasonal_events(2026).unwrap();
    assert_eq!(events.len(), reference.len());
    for (event, (kind, date, hour, minute)) in events.iter().zip(reference) {
        let expected = date.and_hms_opt(hour, minute, 0).unwrap().and_utc();
        assert_eq!(event.kind, kind);
        assert!(
            (event.timestamp - expected).num_seconds().abs() <= 5 * 60,
            "{} differs from USNO: {} vs {}",
            kind.label(),
            event.timestamp,
            expected
        );
    }
}

#[test]
fn leap_day_and_non_leap_centuries_have_correct_annual_axes() {
    let singapore = location(1.35, 103.82, chrono_tz::Asia::Singapore);
    for (year, expected) in [(2024, 366), (2026, 365), (1900, 365), (2000, 366)] {
        let annual = calculate_annual_daylight(&singapore, year).unwrap();
        assert_eq!(annual.len(), expected);
        assert_eq!(annual.last().unwrap().date, day(year, 12, 31));
        assert_eq!(
            annual
                .iter()
                .filter(|point| point.date.month() == 2)
                .count(),
            if expected == 366 { 29 } else { 28 }
        );
    }
    let leap_date = day(2024, 2, 29);
    let model = build_dashboard(&config(1.35, 103.82, singapore.timezone), leap_date).unwrap();
    assert_eq!(model.daily.date, leap_date);
    assert_eq!(model.annual_daylight.len(), 366);
    for theme in [Theme::Light, Theme::Dark] {
        for layout in Layout::ALL {
            validate_svg(&render_dashboard(&model, theme, layout).unwrap(), leap_date).unwrap();
        }
    }
}

#[test]
fn january_first_delta_uses_previous_year_and_december_progress_reaches_end() {
    let site = location(51.5, -0.12, chrono_tz::Europe::London);
    let new_year = calculate_daily(&site, day(2026, 1, 1)).unwrap();
    let previous = calculate_daily(&site, day(2025, 12, 31)).unwrap();
    assert_eq!(
        new_year.daylight_delta_seconds,
        i64::from(new_year.daylight_seconds) - i64::from(previous.daylight_seconds)
    );
    let model = build_dashboard(&config(51.5, -0.12, site.timezone), day(2026, 12, 31)).unwrap();
    assert_eq!(model.day_of_year, 365);
    assert_eq!(model.days_in_year, 365);
    assert_eq!(model.year_progress, 1.0);
    assert!(
        model
            .next_seasonal_event
            .timestamp
            .with_timezone(&site.timezone)
            .date_naive()
            .year()
            == 2027
    );
    assert!(model.days_until_next_event > 0);
}

#[test]
fn tromsø_and_north_pole_distinguish_polar_states_and_transitions() {
    let tromsø = location(69.6492, 18.9553, chrono_tz::Europe::Oslo);
    let summer = calculate_daily(&tromsø, day(2026, 6, 21)).unwrap();
    let winter = calculate_daily(&tromsø, day(2026, 12, 21)).unwrap();
    assert_eq!(summer.state, DaylightState::PolarDay);
    assert_eq!(summer.daylight_seconds, summer.civil_day_seconds);
    assert!(summer.sunrise.is_none() && summer.sunset.is_none());
    assert_eq!(winter.state, DaylightState::PolarNight);
    assert_eq!(winter.daylight_seconds, 0);
    let pole = location(90.0, 0.0, chrono_tz::UTC);
    assert_eq!(
        calculate_daily(&pole, day(2026, 6, 21)).unwrap().state,
        DaylightState::PolarDay
    );
    assert_eq!(
        calculate_daily(&pole, day(2026, 12, 21)).unwrap().state,
        DaylightState::PolarNight
    );
    let transition = (10..=20)
        .map(|march| calculate_daily(&pole, day(2026, 3, march)).unwrap())
        .find(|daily| daily.sunrise.is_some() ^ daily.sunset.is_some())
        .expect("polar equinox should contain a sunrise-only or sunset-only date");
    assert_eq!(transition.state, DaylightState::Transition);
    assert!(
        transition.daylight_seconds > 0
            && transition.daylight_seconds < transition.civil_day_seconds
    );
    assert_eq!(
        transition.daylight_seconds,
        transition
            .daylight_intervals
            .iter()
            .map(|interval| (interval.end - interval.start).num_seconds() as u32)
            .sum::<u32>()
    );
}

#[test]
fn event_on_local_date_is_today_even_when_utc_date_differs() {
    let conf = config(-33.87, 151.21, chrono_tz::Australia::Sydney);
    // 2026 December solstice is Dec 21 in UTC but Dec 22 in Sydney.
    let model = build_dashboard(&conf, day(2026, 12, 22)).unwrap();
    assert_eq!(
        model.next_seasonal_event.kind,
        SeasonalEventKind::DecemberSolstice
    );
    assert_eq!(model.days_until_next_event, 0);
    let svg = render_dashboard(&model, Theme::Light, Layout::Full).unwrap();
    assert!(svg.contains("December solstice today"));
}

#[test]
fn dst_preserves_local_dates_and_changes_civil_duration() {
    for (site, short, long) in [
        (
            location(51.5, -0.12, chrono_tz::Europe::London),
            day(2026, 3, 29),
            day(2026, 10, 25),
        ),
        (
            location(40.71, -74.0, chrono_tz::America::New_York),
            day(2026, 3, 8),
            day(2026, 11, 1),
        ),
    ] {
        for (date, seconds) in [(short, 23 * 3600), (long, 25 * 3600)] {
            let data = calculate_daily(&site, date).unwrap();
            assert_eq!(data.civil_day_seconds, seconds);
            assert_eq!(
                data.start_utc.with_timezone(&site.timezone).date_naive(),
                date
            );
            assert_eq!(
                data.end_utc.with_timezone(&site.timezone).date_naive(),
                date.succ_opt().unwrap()
            );
            assert!(
                data.sunrise
                    .unwrap()
                    .with_timezone(&site.timezone)
                    .date_naive()
                    == date
            );
            assert_eq!(data.daylight_seconds + data.night_seconds, seconds);
        }
    }
}

#[test]
fn southern_hemisphere_and_equator_have_expected_seasonal_contrast() {
    let sydney = location(-33.87, 151.21, chrono_tz::Australia::Sydney);
    let singapore = location(1.35, 103.82, chrono_tz::Asia::Singapore);
    assert!(
        calculate_daily(&sydney, day(2026, 12, 21))
            .unwrap()
            .daylight_seconds
            > calculate_daily(&sydney, day(2026, 6, 21))
                .unwrap()
                .daylight_seconds
                + 4 * 3600
    );
    for month in [3, 6, 9, 12] {
        let seconds = calculate_daily(&singapore, day(2026, month, 21))
            .unwrap()
            .daylight_seconds;
        assert!((11 * 3600..13 * 3600).contains(&seconds));
    }
    let svg = render_dashboard(
        &build_dashboard(&config(-33.87, 151.21, sydney.timezone), day(2026, 6, 21)).unwrap(),
        Theme::Light,
        Layout::Full,
    )
    .unwrap();
    assert!(svg.contains("June solstice: 21 Jun"));
    assert!(svg.contains("winter begins"));
}

#[test]
fn date_line_fractional_offset_and_local_date_follow_location() {
    let kiritimati = location(1.87, -157.4, chrono_tz::Pacific::Kiritimati);
    let data = calculate_daily(&kiritimati, day(2026, 1, 1)).unwrap();
    assert_eq!(data.start_utc.date_naive(), day(2025, 12, 31));
    assert_eq!(
        data.start_utc
            .with_timezone(&kiritimati.timezone)
            .date_naive(),
        data.date
    );
    assert!(data.sunrise.unwrap() >= data.start_utc && data.sunset.unwrap() < data.end_utc);
    let kathmandu = location(27.72, 85.32, chrono_tz::Asia::Kathmandu);
    let sunrise = calculate_daily(&kathmandu, day(2026, 2, 1))
        .unwrap()
        .sunrise
        .unwrap();
    let offset = sunrise
        .with_timezone(&kathmandu.timezone)
        .offset()
        .to_string();
    assert!(
        offset.contains("+0545") || offset.contains("+05:45"),
        "unexpected Nepal offset {offset}"
    );
}

#[test]
fn config_rejects_invalid_inputs_without_silent_defaults() {
    let valid = r#"[location]
name = "Reference"
latitude = 51.5
longitude = -0.12
timezone = "Europe/London"
[dashboard]
title = "Solar Year"
themes = ["light", "dark"]
[output]
directory = "out"
"#;
    for invalid in [
        valid.replace("latitude = 51.5", "latitude = 91.0"),
        valid.replace("latitude = 51.5", "latitude = nan"),
        valid.replace("longitude = -0.12", "longitude = -181.0"),
        valid.replace("longitude = -0.12", "longitude = inf"),
        valid.replace("Europe/London", "Not/A_Timezone"),
        valid.replace("[dashboard]", "unknown = 4\n[dashboard]"),
        valid.replace("[output]", "[output]\nunknown = true"),
        valid.replace("[\"light\", \"dark\"]", "[\"light\", \"light\"]"),
        valid.replace("[\"light\", \"dark\"]", "[]"),
        valid.replace("name = \"Reference\"", "name = \"\""),
    ] {
        assert!(
            Config::from_toml(&invalid).is_err(),
            "accepted invalid config: {invalid}"
        );
    }
}

#[test]
fn svg_is_deterministic_well_formed_and_escapes_user_text_in_both_themes() {
    let mut conf = config(51.5, -0.12, chrono_tz::Europe::London);
    conf.dashboard.title = "Sun & Moon <Sky> \"Now\"".into();
    conf.location.name = "A & B <Coast>".into();
    let date = day(2026, 6, 21);
    let model = build_dashboard(&conf, date).unwrap();
    for layout in Layout::ALL {
        let light = render_dashboard(&model, Theme::Light, layout).unwrap();
        let dark = render_dashboard(&model, Theme::Dark, layout).unwrap();
        assert_eq!(
            light,
            render_dashboard(&model, Theme::Light, layout).unwrap()
        );
        assert_ne!(light, dark);
        for svg in [&light, &dark] {
            validate_svg(svg, date).unwrap();
            assert!(svg.len() <= 150 * 1024);
            let xml = roxmltree::Document::parse(svg).unwrap();
            let all_text = xml
                .descendants()
                .filter_map(|node| node.text())
                .collect::<Vec<_>>()
                .join(" ");
            assert!(all_text.contains("Sun & Moon <Sky>"));
            assert!(all_text.contains("A & B <Coast>"));
            assert!(svg.contains("&amp;") && svg.contains("&lt;"));
        }
    }
}

#[test]
fn cli_daily_is_idempotent_and_rejects_future_and_stale_artifacts() {
    // Drive the daily policy at a fixed date so CI cannot cross UTC midnight.
    let temporary = tempdir().unwrap();
    let config = config_file(temporary.path());
    let today = day(2026, 12, 13);
    let first = cli(&config, &["generate", "--date", &today.to_string()]);
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let output_dir = temporary.path().join("output");
    let paths = [
        output_dir.join("solar-light.svg"),
        output_dir.join("solar-dark.svg"),
        output_dir.join("solar-full-light.svg"),
        output_dir.join("solar-full-dark.svg"),
    ];
    let original: Vec<_> = paths.iter().map(|path| fs::read(path).unwrap()).collect();
    let second = cli(&config, &["generate", "--date", &today.to_string()]);
    assert!(
        second.status.success(),
        "{}",
        String::from_utf8_lossy(&second.stderr)
    );
    assert!(String::from_utf8_lossy(&second.stdout).contains("0 file(s) updated"));
    assert!(daily_is_current(&output_dir, &[Theme::Light, Theme::Dark], today).unwrap());
    for (path, expected) in paths.iter().zip(&original) {
        let current = fs::read(path).unwrap();
        assert_eq!(&current, expected);
    }

    let full = output_dir.join("solar-full-dark.svg");
    assert!(
        fs::read_to_string(&full)
            .unwrap()
            .contains("Daylight in 2026")
    );
    assert!(
        !fs::read_to_string(output_dir.join("solar-dark.svg"))
            .unwrap()
            .contains("Daylight in 2026")
    );
    fs::remove_file(&full).unwrap();
    assert!(!daily_is_current(&output_dir, &[Theme::Light, Theme::Dark], today).unwrap());
    assert!(
        cli(&config, &["generate", "--date", &today.to_string()])
            .status
            .success()
    );
    assert!(daily_is_current(&output_dir, &[Theme::Light, Theme::Dark], today).unwrap());

    let future = today.succ_opt().unwrap().to_string();
    assert!(
        cli(&config, &["generate", "--date", &future])
            .status
            .success()
    );
    assert!(
        daily_is_current(&output_dir, &[Theme::Light, Theme::Dark], today)
            .unwrap_err()
            .to_string()
            .contains("future")
    );

    let stale = (today - chrono::Duration::days(2)).to_string();
    assert!(
        cli(&config, &["generate", "--date", &stale])
            .status
            .success()
    );
    assert!(
        daily_is_current(&output_dir, &[Theme::Light, Theme::Dark], today)
            .unwrap_err()
            .to_string()
            .contains("missed publication")
    );
}

#[test]
fn default_date_uses_location_calendar_not_utc_date() {
    let instant = day(2026, 6, 21).and_hms_opt(20, 0, 0).unwrap().and_utc();
    assert_eq!(instant.date_naive(), day(2026, 6, 21));
    assert_eq!(
        local_dashboard_date(chrono_tz::Pacific::Kiritimati, instant),
        day(2026, 6, 22)
    );
    assert_eq!(
        local_dashboard_date(chrono_tz::America::New_York, instant),
        day(2026, 6, 21)
    );
}

#[test]
fn cli_validate_and_boundary_dates_report_invalid_configuration_or_range() {
    let temporary = tempdir().unwrap();
    let config = config_file(temporary.path());
    assert!(cli(&config, &["validate"]).status.success());
    for date in ["1899-12-31", "2101-01-01", "2026-02-30"] {
        let rejected = cli(&config, &["generate", "--date", date]);
        assert!(!rejected.status.success(), "unexpectedly accepted {date}");
    }
    let conflicting = cli(&config, &["generate", "--date", "2026-06-21", "--daily"]);
    assert!(!conflicting.status.success());
    assert!(String::from_utf8_lossy(&conflicting.stderr).contains("cannot be used with"));
    fs::write(&config, "not = 'a valid config'").unwrap();
    assert!(!cli(&config, &["validate"]).status.success());
}

#[test]
fn cli_write_failure_exits_nonzero_without_publishing_artifacts() {
    let temporary = tempdir().unwrap();
    let config = config_file(temporary.path());
    let obstructed = temporary.path().join("not_a_directory");
    fs::write(&obstructed, "intentionally a file").unwrap();
    let result = cli(
        &config,
        &[
            "generate",
            "--date",
            "2026-06-21",
            "--output-dir",
            obstructed.to_str().unwrap(),
        ],
    );
    assert!(!result.status.success());
    assert!(!String::from_utf8_lossy(&result.stderr).is_empty());
    assert_eq!(fs::read(&obstructed).unwrap(), b"intentionally a file");
    assert!(!temporary.path().join("output").exists());
}
