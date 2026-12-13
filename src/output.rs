use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use chrono::NaiveDate;
use tempfile::NamedTempFile;

use crate::model::{Layout, Theme};

const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";

fn file_path(dir: &Path, theme: Theme, layout: Layout) -> PathBuf {
    let prefix = match layout {
        Layout::Compact => "solar",
        Layout::Full => "solar-full",
    };
    dir.join(format!("{prefix}-{}.svg", theme.slug()))
}

pub fn validate_svg(content: &str, date: NaiveDate) -> Result<()> {
    let document = roxmltree::Document::parse(content).context("malformed SVG XML")?;
    let root = document.root_element();
    ensure!(
        root.tag_name().name() == "svg" && root.tag_name().namespace() == Some(SVG_NAMESPACE),
        "output is not an SVG document"
    );
    let expected = format!("solar-calendar-date={date}");
    let metadata = root
        .children()
        .find(|node| node.has_tag_name((SVG_NAMESPACE, "metadata")))
        .and_then(|node| node.text());
    ensure!(
        metadata == Some(expected.as_str()),
        "SVG has incorrect date metadata"
    );
    Ok(())
}

fn existing_date(content: &str) -> Option<NaiveDate> {
    let document = roxmltree::Document::parse(content).ok()?;
    let root = document.root_element();
    if root.tag_name().name() != "svg" || root.tag_name().namespace() != Some(SVG_NAMESPACE) {
        return None;
    }
    let value = root
        .children()
        .find(|node| node.has_tag_name((SVG_NAMESPACE, "metadata")))?
        .text()?
        .strip_prefix("solar-calendar-date=")?;
    let date = NaiveDate::parse_from_str(value, "%Y-%m-%d").ok()?;
    validate_svg(content, date).ok()?;
    Some(date)
}

/// Skip only when all configured artifacts are valid and carry today's local date.
/// A gap in the publication dates is reported instead of silently filling it.
pub fn daily_is_current(dir: &Path, themes: &[Theme], today: NaiveDate) -> Result<bool> {
    let mut all_current = true;
    for path in themes
        .iter()
        .flat_map(|&theme| Layout::ALL.map(|layout| file_path(dir, theme, layout)))
    {
        let existing = match fs::read_to_string(&path) {
            Ok(contents) => contents,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                all_current = false;
                continue;
            }
            Err(error) => return Err(error).with_context(|| format!("reading {}", path.display())),
        };
        match existing_date(&existing) {
            Some(date) if date > today => {
                bail!(
                    "{} has a dashboard date in the future: {date}",
                    path.display()
                );
            }
            Some(date) if date < today.pred_opt().unwrap_or(today) => {
                bail!(
                    "{} is dated {date}; missed publication date(s) before {today}; run a dated generate explicitly to recover",
                    path.display()
                );
            }
            Some(date) if date == today => {}
            _ => all_current = false,
        }
    }
    Ok(all_current)
}

/// Validate every SVG and stage every changed file before replacing any destination.
/// The caller publishes the files only if the whole operation succeeds.
pub fn write_dashboards(
    dir: &Path,
    date: NaiveDate,
    dashboards: &[(Theme, Layout, String)],
) -> Result<usize> {
    ensure!(!dashboards.is_empty(), "no themes to write");
    for (_, _, svg) in dashboards {
        validate_svg(svg, date)?;
    }
    fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let mut staged: Vec<(NamedTempFile, PathBuf)> = Vec::new();
    for (theme, layout, svg) in dashboards {
        let path = file_path(dir, *theme, *layout);
        match fs::read(&path) {
            Ok(previous) if previous == svg.as_bytes() => continue,
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error).with_context(|| format!("reading {}", path.display())),
        }
        let mut temporary = NamedTempFile::new_in(dir)
            .with_context(|| format!("staging SVG in {}", dir.display()))?;
        temporary
            .write_all(svg.as_bytes())
            .and_then(|_| temporary.flush())
            .and_then(|_| temporary.as_file().sync_all())
            .with_context(|| format!("staging {}", path.display()))?;
        staged.push((temporary, path));
    }
    let changed = staged.len();
    for (temporary, path) in staged {
        temporary
            .persist(&path)
            .with_context(|| format!("publishing {}", path.display()))?;
    }
    Ok(changed)
}
