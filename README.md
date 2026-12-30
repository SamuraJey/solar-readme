# Solar Calendar

An offline Rust CLI that generates two layouts for each configured theme.

**Full · 520 × 350** — daily sun times, annual daylight curve, change since yesterday, night length and the next solstice or equinox.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="./assets/solar-full-dark.svg">
  <img width="520" alt="Solar calendar and annual daylight in Rome" src="./assets/solar-full-light.svg">
</picture>

**Compact · 520 × 176** — daylight duration, sunrise, solar noon and sunset.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="./assets/solar-dark.svg">
  <img width="520" alt="Daylight and local sun times in Rome" src="./assets/solar-light.svg">
</picture>

## Add to a GitHub profile

Set your location in `config.toml`, generate the images and publish `assets/` in a public repository. Replace `OWNER/REPOSITORY/main` with your repository and branch. Use the snippet below for **Compact**. For **Full**, change both filenames to `solar-full-dark.svg` and `solar-full-light.svg`.

```html
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/OWNER/REPOSITORY/main/assets/solar-dark.svg">
  <img width="520" alt="Local daylight, sunrise, solar noon and sunset" src="https://raw.githubusercontent.com/OWNER/REPOSITORY/main/assets/solar-light.svg">
</picture>
```

Times are local. A dash means the event does not occur on that date. The gold dot marks the selected date on the daylight curve, calculated for every local day of the year. The landscape is illustrative, not a live sun position. The SVG title uses `dashboard.title`; its description includes exact daylight and night durations and seasonal events.

The landscape changes with each local date. Spring blossoms give way to summer greenery, autumn leaves and snowy peaks. Colors and sunlight blend gradually around the local equinoxes and solstices, with reversed seasons in the Southern Hemisphere and less contrast near the equator. These are seasonal illustrations, not weather observations.

The birds, clouds, reflections and falling petals, leaves or snow use native SVG animation (SMIL), without scripts or CSS keyframes. A reduced-motion media query hides the animated layers in viewers that honor it. [GitHub does not officially support SVG animation](https://docs.github.com/en/repositories/working-with-files/using-files/working-with-non-code-files#viewing-images), so both layouts also work as still images.

## Local setup

Install a current stable Rust toolchain (Rust 1.91 or newer), then:

```sh
cargo run --locked -- validate
cargo run --locked -- generate --date 2026-06-21 --output-dir ./preview
cargo run --locked -- generate                 # current date in configured timezone
cargo run --locked -- generate --daily         # one publication per local date
```

To reproduce from the locked dependency set without network access after the first installation, use `cargo --offline run --locked -- generate --date 2026-06-21 --output-dir ./preview`. Choose `--config path/to/config.toml` on either subcommand. An output directory in a configuration file is relative to that file; the CLI `--output-dir` is relative to the working directory. `--date` and `--daily` are mutually exclusive. Supported dashboard years: 1900–2100.

Edit `config.toml` to set `location.name`, `latitude` (−90…90), `longitude` (−180…180), and an explicit IANA `timezone`; set the dashboard `title`, one or both `themes` (`light`, `dark`), and an output `directory`. Config files reject unknown fields and invalid coordinates/zones. To create a local preview without changing published assets, use `--output-dir ./preview`; this directory is ignored by Git only if you place it outside the repository or add it to your own ignore list.

## Method

All instants are computed and stored in UTC; labels and civil-day boundaries use the configured IANA timezone. `solunatus` 0.8.1 provides NOAA/Meeus solar positions and seasonal events. Daylight is the total time the geometric solar center is above −0.833° during the **local** calendar day. Five-minute samples are refined near crossings and extrema to account for short polar transitions.

A civil day can be 23 or 25 hours across a clock change. Night is civil-day length minus daylight; change is compared to the preceding *calendar* date. Season names follow the hemisphere; at the equator only event names are used. The next event uses its local calendar date, not an elapsed 24-hour count.

The horizon assumes sea level and a clear, flat horizon. Variable refraction, terrain, weather, and observer elevation affect actual sightings; high latitudes are especially sensitive. The NOAA calculator describes theoretical sunrise/sunset accuracy of roughly a minute below 72° latitude and up to ten minutes above it; this is **not** a blanket accuracy guarantee for this application. The seasonal model uses an approximate time-scale conversion beyond the library's last known leap-second entry (June 2027), so long-range UTC predictions have additional uncertainty. Validation includes offline 2026 USNO season instants at minute resolution; full geographic/long-range accuracy requires more independent reference data. See [NOAA calculation details](https://gml.noaa.gov/grad/solcalc/calcdetails.html) and [USNO Earth's seasons table](https://aa.usno.navy.mil/data/Earth_Seasons).

## Publishing (optional; not required for local use)

Keep both themes in `config.toml` for publication. Allow `GITHUB_TOKEN` write access and workflow pushes to the default branch; review any branch protection policy. The scheduled/manual updater runs `generate --daily` on the default branch, checks that all four SVGs have the same date and stages only those files. It makes one automated commit per local dashboard date, even if the SVGs are unchanged. Repeat runs skip that date unless the SVGs differ, in which case the workflow fails rather than committing twice. It never force-pushes or changes commit dates.

Commit authorship is configured for the repository, never taken from whoever starts or re-runs the workflow:

- **User (default):** set the Actions variables `COMMIT_NAME` and `COMMIT_EMAIL` to the name and an email associated with the account you want credited. Leave `COMMIT_MODE` unset or set it to `user`. A GitHub noreply address copied from that account's email settings also works. Both scheduled and manually started runs use this same identity, even if someone else presses Run.
- **Bot:** set the Actions variable `COMMIT_MODE` to `bot`. Commits use `github-actions[bot]` and its GitHub.com noreply address; `COMMIT_NAME` and `COMMIT_EMAIL` are not needed. These commits do not count toward the configured user's Contributions.

Running the Rust CLI locally does not create a Git commit: a subsequent manual commit uses that person's local Git author identity.

Schedule attempts run hourly; GitHub may delay or drop them or deactivate a schedule for an inactive public repository. The dashboard uses the date in the configured timezone (Europe/Rome by default), and the next successful run updates it even if earlier dates were missed. Missed dates are not backfilled. GitHub decides contribution attribution; a linked author email and a standalone repository/default-branch commit are necessary but do not guarantee a particular calendar square. [Contribution criteria](https://docs.github.com/en/account-and-profile/reference/profile-contributions-reference#contribution-criteria-for-commits), [noreply address formats](https://docs.github.com/en/account-and-profile/reference/email-addresses-reference#your-noreply-email-address).

## Local quality checks

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
cargo run --locked --release -- validate
```

The SVGs are deterministic for a fixed configuration, date, version, and lockfile. Generation validates all SVGs in memory, stages changed files inside the destination directory, then atomically replaces each changed file. A failed invocation does not publish a Git commit; cross-file replacement is not a filesystem-wide transaction. No program code performs Git operations.

Licensed under MIT; see [LICENSE](LICENSE).
