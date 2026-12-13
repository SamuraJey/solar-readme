use std::fmt::Write as _;

use anyhow::Result;
use chrono::{DateTime, Datelike, Utc};
use svg::node::element::{
    Circle, ClipPath, Definitions, Element, Group, Path, Rectangle, Text, Title,
};
use svg::{Document, Node};

use crate::model::{DashboardModel, DaylightState, Layout, SeasonalEventKind, Theme};

const WIDTH: i32 = 520;
const GOLD: &str = "#ffca85";
const SECONDARY: &str = "#c6d5d4";

fn oscillate(mut animation: Element, duration: &str, values: &str) -> Element {
    animation.assign("dur", duration);
    animation.assign("values", values);
    animation.assign("repeatCount", "indefinite");
    animation.assign("calcMode", "spline");
    animation.assign("keyTimes", "0;0.5;1");
    animation.assign("keySplines", "0.42 0 0.58 1;0.42 0 0.58 1");
    animation
}

fn drift(duration: &str, values: &str) -> Element {
    let mut animation = Element::new("animateTransform");
    animation.assign("attributeName", "transform");
    animation.assign("type", "translate");
    oscillate(animation, duration, values)
}

struct Palette {
    sky: &'static str,
    ink: &'static str,
    muted: &'static str,
    sun: &'static str,
    peaks: &'static str,
    hills: &'static str,
    water: &'static str,
    forest: &'static str,
}

impl Palette {
    fn for_theme(theme: Theme) -> Self {
        match theme {
            Theme::Light => Self {
                sky: "#fff3dc",
                ink: "#1c3640",
                muted: "#525c5a",
                sun: "#ef693e",
                peaks: "#e5af79",
                hills: "#788e88",
                water: "#f6cf99",
                forest: "#193b40",
            },
            Theme::Dark => Self {
                sky: "#1c263f",
                ink: "#fff1d8",
                muted: "#c2c7dc",
                sun: "#ffb567",
                peaks: "#9b6475",
                hills: "#514c70",
                water: "#ba7474",
                forest: "#101b2c",
            },
        }
    }
}

/// The illustration is decorative. All times refer to the configured civil date.
pub fn render_dashboard(model: &DashboardModel, theme: Theme, layout: Layout) -> Result<String> {
    let p = Palette::for_theme(theme);
    let height = match layout {
        Layout::Compact => 176,
        Layout::Full => 350,
    };
    let day = &model.daily;
    let local_time = |instant: Option<DateTime<Utc>>| {
        instant.map_or_else(
            || "—".to_owned(),
            |t| {
                t.with_timezone(&model.location.timezone)
                    .format("%H:%M")
                    .to_string()
            },
        )
    };
    let times = [
        ("Sunrise", local_time(day.sunrise)),
        ("Solar noon", local_time(day.solar_noon)),
        ("Sunset", local_time(day.sunset)),
    ];
    let location = clean_text(&model.location.name);
    let title = format!("{} — {location} — {}", clean_text(&model.title), day.date);
    let mut metadata = Element::new("metadata");
    metadata.append(svg::node::Text::new(format!(
        "solar-calendar-date={}",
        day.date
    )));
    let mut desc = Element::new("desc");
    desc.assign("id", "details");
    desc.append(svg::node::Text::new(description(model, &times)));
    let frame = Rectangle::new()
        .set("width", WIDTH)
        .set("height", height)
        .set("rx", 10);
    let mut defs = Definitions::new()
        .add(ClipPath::new().set("id", "frame").add(frame))
        .add(
            ClipPath::new()
                .set("id", "place")
                .add(Rectangle::new().set("width", 274).set("height", 42)),
        );
    let mut artwork = Group::new()
        .set("clip-path", "url(#frame)")
        .add(landscape(&p))
        .add(headline(model, &location, &p))
        .add(almanac(&times, &p));
    if layout == Layout::Full {
        defs.append(chart_fade());
        artwork.append(
            Rectangle::new()
                .set("y", 175)
                .set("width", WIDTH)
                .set("height", height - 175)
                .set("fill", p.forest),
        );
        artwork.append(annual_chart(model, &p));
        artwork.append(season_summary(model));
    }
    Ok(Document::new()
        .set("xmlns", "http://www.w3.org/2000/svg")
        .set("width", WIDTH)
        .set("height", height)
        .set("viewBox", (0, 0, WIDTH, height))
        .set("role", "img")
        .set("aria-labelledby", "title")
        .set("aria-describedby", "details")
        .set("font-family", "Arial, Helvetica, sans-serif")
        .add(Title::new(title).set("id", "title"))
        .add(desc)
        .add(metadata)
        .add(defs)
        .add(artwork)
        .to_string())
}

fn flock(color: &str) -> Group {
    let mut flight = Element::new("animateTransform");
    flight.assign("attributeName", "transform");
    flight.assign("type", "translate");
    flight.assign("values", "252 45;322 27;392 47;462 24;532 38");
    flight.assign("dur", "20s");
    flight.assign("begin", "-3s");
    flight.assign("repeatCount", "indefinite");

    let mut fade = Element::new("animate");
    fade.assign("attributeName", "opacity");
    fade.assign("values", "0;1;1;0");
    fade.assign("keyTimes", "0;0.12;0.83;1");
    fade.assign("dur", "20s");
    fade.assign("begin", "-3s");
    fade.assign("repeatCount", "indefinite");

    let mut still = Group::new()
        .set("class", "still")
        .set("display", "none")
        .set("transform", "translate(294 34)");
    let mut birds = Group::new()
        .set("class", "motion")
        .set("transform", "translate(294 34)")
        .add(flight)
        .add(fade);
    // Keep the body fixed while the wingtips lift, dip twice and glide.
    const UP: &str = "M-11 -5Q-4 -5 0 0Q4 -5 11 -5Q4 -3 0 3Q-4 -3 -11 -5Z";
    const DOWN: &str = "M-11 5Q-5 -2 0 0Q5 -2 11 5Q5 1 0 3Q-5 1 -11 5Z";
    const GLIDE: &str = "M-11 -1Q-5 -2 0 0Q5 -2 11 -1Q4 0 0 3Q-4 0 -11 -1Z";
    let wings = format!("{UP};{DOWN};{UP};{DOWN};{GLIDE};{GLIDE};{UP}");
    for (pose, period, offset) in [
        ("translate(24 0) scale(.85)", "3.2s", "-1s"),
        ("translate(1 -10) scale(.63)", "2.7s", "-1.7s"),
        ("translate(-9 6)", "3.6s", "-.3s"),
    ] {
        let mut flap = Element::new("animate");
        flap.assign("attributeName", "d");
        flap.assign("values", wings.as_str());
        flap.assign("keyTimes", "0;0.1;0.2;0.3;0.42;0.88;1");
        flap.assign("dur", period);
        flap.assign("begin", offset);
        flap.assign("repeatCount", "indefinite");
        let bird = Path::new().set("transform", pose).set("d", UP);
        still.append(bird.clone());
        birds.append(bird.add(flap));
    }
    Group::new().set("fill", color).add(still).add(birds)
}

fn clouds(p: &Palette) -> Group {
    Group::new()
        .add(Path::new()
            .set("fill", p.sun)
            .set("opacity", 0.34)
            .set("d", "M263 58Q275 55 289 55Q300 47 317 53Q328 52 335 56L362 58Z M412 33Q426 31 435 31Q448 23 460 28Q472 26 479 30L503 33Z")
            .add(drift("18s", "-19 0;22 0;-19 0")))
        .add(Path::new()
            .set("fill", p.sky)
            .set("opacity", 0.9)
            .set("d", "M312 56Q332 54 343 54Q352 49 366 54L394 56Z M394 43Q410 42 423 39Q432 37 447 41L464 43Z M323 64H388L373 66H323Z")
            .add(drift("12s", "-16 0;19 0;-16 0")))
}

fn landscape(p: &Palette) -> Group {
    let shape = |color: &str, d: &str| Path::new().set("fill", color).set("d", d);
    let mut style = Element::new("style");
    style.append(svg::node::Text::new(
        "@media (prefers-reduced-motion: reduce) {
            .motion { display: none }
            .still { display: inline }
        }",
    ));
    let mut pulse = Element::new("animate");
    pulse.assign("attributeName", "opacity");
    let halo = Group::new()
        .set("class", "motion")
        .add(oscillate(pulse, "8s", "0.04;0.25;0.04"))
        .set("opacity", 0)
        .set("fill", p.sun)
        .add(
            Circle::new()
                .set("cx", 389)
                .set("cy", 61)
                .set("r", 53)
                .set("opacity", 0.45),
        )
        .add(Circle::new().set("cx", 389).set("cy", 61).set("r", 46));
    let mut scene = Group::new()
        .add(style)
        .add(Rectangle::new().set("width", WIDTH).set("height", 128).set("fill", p.sky))
        .add(halo)
        .add(Circle::new().set("cx", 389).set("cy", 61).set("r", 39).set("fill", p.sun))
        .add(clouds(p).set("class", "motion"))
        .add(shape(p.peaks, "M203 105l48-17 11 1 36-19 9 2 17-9 13 7 12-1 27 12 22-9 8 1 38-23 13 5 18-11 45 12v54H203z"))
        .add(shape(p.hills, "M155 114l53-12 25 1 37-14 16-1 21-8 16 6 13-1 29 10 21 2 29-8 18-10 14-1 31-20 42 13v46H155z"))
        .add(shape(p.water, "M256 100H490v27H256z"))
        .add(shape(p.sun, "M365 100h47l-8 2h-35z M355 109l46-1 10 2h-38z M366 119l28-2 6 2z"))
        .add(Group::new().set("class", "motion")
            .add(shape(p.sun, "M377 104h47l-28 2h-31z M374 113h31l-19 2h-24z")
                .add(drift("6s", "-6 0;6 0;-6 0")))
            .add(shape("#fff3dc", "M375 101h22l-5 1h-17z M365 109h19l-4 1h-16z M382 117h13l-6 1h-10z")
                .add(drift("4.8s", "5 0;-5 0;5 0"))))
        .add(shape(p.forest, "M0 105Q44 103 89 111T196 109L244 98 261 99 290 94 313 98 347 103 303 105 330 108 279 111 327 116 375 123 413 114 453 109 414 105 448 99 470 87 491 86 520 73V176H0z"));

    // A single silhouette, repeated at different depths along the two shores.
    let pine = "M0 0l-3 12 2-1-5 11 4-2-6 12 5-2-7 13 9-3v6h2v-6l9 3-7-13 5 2-6-12 4 2-5-11 2 1z";
    for (x, y, scale) in [
        (246, 85, 0.36),
        (258, 89, 0.28),
        (273, 78, 0.48),
        (284, 84, 0.31),
        (443, 88, 0.4),
        (455, 73, 0.67),
        (467, 78, 0.49),
        (479, 54, 0.91),
        (492, 63, 0.74),
        (507, 24, 1.48),
        (520, 47, 1.12),
    ] {
        scene.append(
            shape(p.forest, pine).set("transform", format!("translate({x} {y}) scale({scale})")),
        );
    }
    scene.add(flock(p.ink))
}

fn headline(model: &DashboardModel, location: &str, p: &Palette) -> Group {
    let day = &model.daily;
    let mut place = String::new();
    let mut width = 0;
    for ch in location.chars() {
        width += match ch {
            'a'..='z' | '0'..='9' => 9,
            ' ' | ',' | '.' => 5,
            _ => 15,
        };
        if width > 232 {
            place.push('…');
            break;
        }
        place.push(ch);
    }
    let minutes = (day.daylight_seconds + 30) / 60;
    let headline = match day.state {
        DaylightState::PolarDay => "Polar day".to_owned(),
        DaylightState::PolarNight => "Polar night".to_owned(),
        _ => format!("{}h {:02}m", minutes / 60, minutes % 60),
    };
    let mut duration =
        label(23, 69, &headline, 38, p.ink).set("font-family", "Georgia, 'Times New Roman', serif");
    if matches!(day.state, DaylightState::Normal | DaylightState::Transition) {
        let mut unit = Element::new("tspan");
        unit.assign("dx", 8);
        unit.assign("font-family", "Arial, Helvetica, sans-serif");
        unit.assign("font-size", 15);
        unit.assign("fill", p.muted);
        unit.append(svg::node::Text::new("daylight"));
        duration.append(unit);
    }
    Group::new()
        .add(
            label(24, 29, &place, 15, p.ink)
                .set("font-weight", 600)
                .set("clip-path", "url(#place)"),
        )
        .add(duration)
        .add(label(
            24,
            92,
            &day.date.format("%a, %-d %b %Y").to_string(),
            14,
            p.muted,
        ))
}

fn almanac(times: &[(&str, String); 3], p: &Palette) -> Group {
    let mut row = Group::new();
    let icons = [
        "M1 18h24M5 18a8 8 0 0 1 16 0M13 7V0m-4 4 4-4 4 4M5 9 2 6m19 3 3-3",
        "M19 11a6 6 0 1 1-12 0 6 6 0 1 1 12 0M13 0v2m0 18v2M2 11h2m18 0h2M5 3l2 2m12 12 2 2M5 19l2-2M19 5l2-2",
        "M1 18h24M5 18a8 8 0 0 1 16 0M13 0v7m-4-4 4 4 4-4M5 9 2 6m19 3 3-3",
    ];
    for ((name, time), (x, icon)) in times.iter().zip([36, 206, 390].into_iter().zip(icons)) {
        row.append(
            Path::new()
                .set("d", icon)
                .set("transform", format!("translate({x} 137)"))
                .set("fill", "none")
                .set("stroke", GOLD)
                .set("stroke-width", 1.6)
                .set("stroke-linecap", "round")
                .set("stroke-linejoin", "round"),
        );
        row.append(label(x + 38, 140, name, 12, SECONDARY));
        row.append(label(x + 38, 161, time, 19, "#fff6e5").set("font-weight", 600));
    }
    row.add(
        Path::new()
            .set("d", "M158 134v25M348 134v25")
            .set("stroke", p.water)
            .set("stroke-opacity", 0.3),
    )
}

fn chart_fade() -> Element {
    let mut gradient = Element::new("linearGradient");
    gradient.assign("id", "daylight");
    gradient.assign("x2", "0%");
    gradient.assign("y2", "100%");
    for (offset, opacity) in [("0%", 0.32), ("100%", 0.02)] {
        let mut stop = Element::new("stop");
        stop.assign("offset", offset);
        stop.assign("stop-color", GOLD);
        stop.assign("stop-opacity", opacity);
        gradient.append(stop);
    }
    gradient
}

fn annual_chart(model: &DashboardModel, p: &Palette) -> Group {
    let day = &model.daily;
    let delta = day.daylight_delta_seconds;
    let seconds = delta.unsigned_abs();
    let change = match delta {
        0 => "Same as yesterday".to_owned(),
        _ => format!(
            "{}{}m {:02}s since yesterday",
            if delta > 0 { "+" } else { "−" },
            seconds / 60,
            seconds % 60
        ),
    };
    let mut chart = Group::new()
        .add(
            Path::new()
                .set("d", "M24 176H496M24 312H496")
                .set("stroke", SECONDARY)
                .set("stroke-opacity", 0.2),
        )
        .add(
            label(
                24,
                199,
                &format!("Daylight in {}", day.date.year()),
                15,
                "#fff6e5",
            )
            .set("font-weight", 600),
        )
        .add(label(496, 199, &change, 13, SECONDARY).set("text-anchor", "end"));

    // Keep an absolute scale across latitudes, including 25-hour civil days.
    let x = |ordinal: u32| 54.0 + 442.0 * f64::from(ordinal) / f64::from(model.days_in_year - 1);
    let y = |seconds: u32| 285.0 - f64::from(seconds) / 1200.0;
    for hour in [6, 12, 18] {
        let row = y(hour * 3600) as i32;
        chart.append(
            label(45, row + 4, &format!("{hour}h"), 11, SECONDARY).set("text-anchor", "end"),
        );
        chart.append(
            Path::new()
                .set("d", format!("M54 {row}H496"))
                .set("stroke", SECONDARY)
                .set("stroke-opacity", 0.16),
        );
    }

    let mut curve = String::with_capacity(model.annual_daylight.len() * 12);
    curve.push('M');
    for point in &model.annual_daylight {
        let date = point.date;
        let column = x(date.ordinal0());
        write!(curve, "{column:.1},{:.1} ", y(point.daylight_seconds)).unwrap();
        if date.day() == 15 {
            chart.append(
                label(
                    column.round() as i32,
                    299,
                    &date.format("%b").to_string(),
                    11,
                    SECONDARY,
                )
                .set("text-anchor", "middle"),
            );
        }
    }
    let today = x(day.date.ordinal0());
    chart
        .add(
            Path::new()
                .set("d", format!("{curve}V285H54Z"))
                .set("fill", "url(#daylight)"),
        )
        .add(
            Path::new()
                .set("d", curve)
                .set("stroke", GOLD)
                .set("stroke-width", 2)
                .set("stroke-linejoin", "round")
                .set("fill", "none"),
        )
        .add(
            Path::new()
                .set("d", format!("M{today:.1} 211V285"))
                .set("stroke", GOLD)
                .set("stroke-dasharray", "3 3")
                .set("stroke-opacity", 0.7),
        )
        .add(
            Circle::new()
                .set("cx", today)
                .set("cy", y(day.daylight_seconds))
                .set("r", 5)
                .set("fill", GOLD)
                .set("stroke", p.forest)
                .set("stroke-width", 2),
        )
}

fn season_summary(model: &DashboardModel) -> Group {
    let event = &model.next_seasonal_event;
    let date = event.timestamp.with_timezone(&model.location.timezone);
    let when = match model.days_until_next_event {
        0 => "today".to_owned(),
        1 => "tomorrow".to_owned(),
        days => format!("in {days} days"),
    };
    let event_label = format!(
        "{} {when}  ·  {}",
        event.kind.label(),
        date.format("%-d %b")
    );
    let minutes = (model.daily.night_seconds + 30) / 60;
    let night = format!("Night  {}h {:02}m", minutes / 60, minutes % 60);
    Group::new()
        .add(
            Path::new()
                .set("d", "M34 324a7 7 0 1 0 5 10 8 8 0 0 1-5-10Z")
                .set("fill", GOLD),
        )
        .add(label(46, 336, &night, 13, "#fff6e5"))
        .add(label(496, 336, &event_label, 13, GOLD).set("text-anchor", "end"))
}

fn label(x: i32, y: i32, content: &str, size: i32, color: &str) -> Text {
    Text::new(content)
        .set("x", x)
        .set("y", y)
        .set("font-size", size)
        .set("fill", color)
}

fn description(model: &DashboardModel, times: &[(&str, String); 3]) -> String {
    let d = &model.daily;
    let tz = model.location.timezone;
    let mut text = format!("Local time ({tz}). ");
    for (name, time) in times {
        write!(text, "{name}: {time}. ").unwrap();
    }
    write!(
        text,
        "Daylight: {}. Night: {}. Change since yesterday: {:+} seconds. Day {} of {}. ",
        duration(d.daylight_seconds),
        duration(d.night_seconds),
        d.daylight_delta_seconds,
        model.day_of_year,
        model.days_in_year
    )
    .unwrap();
    let next = &model.next_seasonal_event;
    write!(
        text,
        "Next: {} ({}). ",
        next.kind.label(),
        next.timestamp.with_timezone(&tz).format("%d %b %Y %H:%M")
    )
    .unwrap();
    if model.days_until_next_event == 0 {
        text.push_str("Today. ");
    }
    for event in &model.seasonal_events {
        write!(
            text,
            "{}: {}",
            event.kind.label(),
            event.timestamp.with_timezone(&tz).format("%d %b %H:%M")
        )
        .unwrap();
        if model.location.latitude.abs() >= 0.000_001 {
            write!(
                text,
                ", {} begins",
                season_name(event.kind, model.location.latitude)
            )
            .unwrap();
        }
        text.push_str(". ");
    }
    text
}

fn season_name(kind: SeasonalEventKind, latitude: f64) -> &'static str {
    match (latitude > 0.0, kind) {
        (true, SeasonalEventKind::MarchEquinox) | (false, SeasonalEventKind::SeptemberEquinox) => {
            "spring"
        }
        (true, SeasonalEventKind::JuneSolstice) | (false, SeasonalEventKind::DecemberSolstice) => {
            "summer"
        }
        (true, SeasonalEventKind::SeptemberEquinox) | (false, SeasonalEventKind::MarchEquinox) => {
            "autumn"
        }
        (true, SeasonalEventKind::DecemberSolstice) | (false, SeasonalEventKind::JuneSolstice) => {
            "winter"
        }
    }
}

fn duration(seconds: u32) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600,
        (seconds / 60) % 60,
        seconds % 60
    )
}

fn clean_text(input: &str) -> String {
    input
        .chars()
        .map(|ch| match ch {
            ch if ch.is_control() || matches!(ch, '\u{FFFE}' | '\u{FFFF}') => ' ',
            ch => ch,
        })
        .collect()
}
