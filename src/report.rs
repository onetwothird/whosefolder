//! Prints the results for people.

use std::cmp::Reverse;
use std::fmt::Write;
use std::path::Path;
use std::time::SystemTime;

use crate::catalog::Group;
use crate::scan::{Item, Size, milliseconds};

const BOLD: &str = "\x1b[1m";
const DIM: &str = "\x1b[2m";
const RESET: &str = "\x1b[0m";
const DAY: i64 = 86_400_000;
const MAX_NAME: usize = 30;

/// Group, color, title and explanation, in the order they are shown.
const GROUPS: [(Group, &str, &str, &str); 5] = [
    (
        Group::Leftover,
        "\x1b[1;33m",
        "Possible leftovers",
        "I could not find the program that made these. Check before you delete anything.",
    ),
    (
        Group::Cache,
        "\x1b[1;32m",
        "Usually safe to delete",
        "Caches and histories. Close the program first.",
    ),
    (
        Group::Used,
        "\x1b[1;36m",
        "Settings and data",
        "Keep these while you use the program.",
    ),
    (
        Group::Keep,
        "\x1b[1;31m",
        "Keep",
        "These can hold keys, sign-ins or other things you cannot get back.",
    ),
    (
        Group::Unknown,
        "\x1b[1;35m",
        "Not recognized",
        "Not in the list yet. Look inside before you decide.",
    ),
];

/// Replace control characters, so a file name cannot drive the terminal.
pub fn clean(text: &str) -> String {
    text.chars()
        .map(|letter| match letter {
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => '?',
            _ if letter.is_control() => '?',
            _ => letter,
        })
        .collect()
}

fn shorten(text: &str) -> String {
    if text.chars().count() <= MAX_NAME {
        return text.to_string();
    }
    text.chars()
        .take(MAX_NAME - 3)
        .chain("...".chars())
        .collect()
}

fn plural(count: u64, word: &str) -> String {
    format!("{count} {word}{}", if count == 1 { "" } else { "s" })
}

#[allow(clippy::cast_precision_loss)] // sizes are rounded for people anyway
pub fn size_text(bytes: u64) -> String {
    if bytes < 1000 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1000.0;
    let mut unit = "KB";
    for next in ["MB", "GB", "TB"] {
        if value < 999.5 {
            break;
        }
        value /= 1000.0;
        unit = next;
    }
    if value < 9.95 {
        format!("{value:.1} {unit}")
    } else {
        format!("{value:.0} {unit}")
    }
}

fn age_text(changed: Option<i64>, now: SystemTime) -> String {
    let Some(changed) = changed else {
        return "-".to_string();
    };
    match (milliseconds(now).saturating_sub(changed)) / DAY {
        ..1 => "today".to_string(),
        1 => "1 day".to_string(),
        days @ 2..60 => format!("{days} days"),
        days @ 60..730 => format!("{} months", (days * 10 + 152) / 304),
        days => format!("{} years", days / 365),
    }
}

/// Turn milliseconds since 1970 into a date such as 2026-12-24.
fn date_text(time: i64) -> String {
    // Counts in 400-year steps from 1 March 0000, so leap days come last.
    let days = time.div_euclid(DAY) + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

fn measured(size: Size) -> String {
    let start = if size.complete { "" } else { ">" };
    format!("{start}{}", size_text(size.bytes))
}

pub fn list(items: &[Item], home: &Path, now: SystemTime) -> String {
    let mut out = String::new();
    let sized = items.iter().any(|item| item.size.is_some());
    let total = |items: &[&Item]| size_text(items.iter().map(|item| item.bytes()).sum());
    let mut sorted: Vec<&Item> = items.iter().collect();
    sorted.sort_by_key(|item| (Reverse(item.bytes()), item.name.to_lowercase()));

    let _ = write!(
        out,
        "{BOLD}whosefolder{RESET}{DIM}  {} in {}",
        plural(items.len() as u64, "hidden item"),
        clean(&home.to_string_lossy())
    );
    if sized {
        let _ = write!(out, ", {}", total(&sorted));
    }
    let _ = writeln!(out, "{RESET}\n");

    let names: Vec<String> = sorted
        .iter()
        .map(|item| shorten(&clean(&item.name)))
        .collect();
    let width = names
        .iter()
        .map(|name| name.chars().count())
        .max()
        .unwrap_or(0);
    for (group, color, title, hint) in GROUPS {
        let members: Vec<&Item> = sorted
            .iter()
            .copied()
            .filter(|item| item.group == group)
            .collect();
        if members.is_empty() {
            continue;
        }
        let _ = write!(out, "{color}{title}{RESET}");
        if sized {
            let _ = write!(out, "{DIM}  {}{RESET}", total(&members));
        }
        let _ = writeln!(out, "\n{DIM}{hint}{RESET}");
        for item in members {
            match item.size {
                Some(size) => {
                    let _ = write!(
                        out,
                        "{DIM}{:>9}  {:<10}{RESET}",
                        measured(size),
                        age_text(size.changed, now)
                    );
                }
                None => out.push_str("  "),
            }
            let name = shorten(&clean(&item.name));
            let by = item.identity.by.as_deref();
            let _ = match by {
                Some(by) => writeln!(out, "{name:<width$}  {by}"),
                None => writeln!(out, "{name:<width$}  {DIM}unknown{RESET}"),
            };
        }
        out.push('\n');
    }

    let Some(first) = names.first() else {
        out.push_str("Nothing to show.\n");
        return out;
    };
    if sized {
        let _ = writeln!(
            out,
            "{DIM}The second column is when something inside last changed.{RESET}"
        );
    }
    if items
        .iter()
        .any(|item| item.size.is_some_and(|size| !size.complete))
    {
        let _ = writeln!(
            out,
            "{DIM}> means at least this size: some files could not be read, or time ran out.{RESET}"
        );
    }
    let _ = writeln!(out, "{DIM}For details, run: whosefolder {first}{RESET}");
    out
}

pub fn detail(item: &Item, now: SystemTime) -> String {
    let identity = &item.identity;
    let mut rows: Vec<(&str, String)> = Vec::new();
    if let Some(by) = &identity.by {
        rows.push(("Made by", by.clone()));
    }
    if let Some(holds) = identity.holds {
        rows.push(("Holds", holds.to_string()));
    }
    if let Some(installed) = identity.installed {
        let text = if installed { "found" } else { "not found" };
        rows.push(("Program", format!("{text} on this computer")));
    }
    if let Some(size) = item.size {
        rows.push((
            "Size",
            format!("{} in {}", measured(size), plural(size.files, "file")),
        ));
        let changed = match size.changed {
            None => "no files inside".to_string(),
            Some(time) => {
                let age = age_text(size.changed, now);
                let ago = if age == "today" { "" } else { " ago" };
                format!("{} ({age}{ago})", date_text(time))
            }
        };
        rows.push(("Last change", changed));
    }
    if item.exists == Some(false) {
        rows.push(("Here", "no, you do not have this one".to_string()));
    }
    let advice = identity.kind.map_or(
        "I do not know this one. Look inside before you decide.",
        |kind| kind.advice(),
    );
    rows.push(("Advice", advice.to_string()));

    let mut out = format!("{BOLD}{}{RESET}\n", clean(&item.name));
    for (label, value) in rows {
        let _ = writeln!(out, "  {DIM}{label:<12}{RESET}{value}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};

    #[test]
    fn sizes_are_easy_to_read() {
        let sizes = [0, 999, 1000, 1_540_000, 9_960_000, 999_600, 25_000_000_000];
        let expected = [
            "0 B", "999 B", "1.0 KB", "1.5 MB", "10 MB", "1.0 MB", "25 GB",
        ];
        assert_eq!(sizes.map(size_text), expected);
    }

    #[test]
    fn ages_are_easy_to_read() {
        let age = |days: u64| age_text(Some(0), UNIX_EPOCH + Duration::from_secs(days * 86_400));
        assert_eq!(
            [0, 1, 59, 90, 640, 800].map(age),
            [
                "today",
                "1 day",
                "59 days",
                "3 months",
                "21 months",
                "2 years"
            ]
        );
        assert_eq!(age_text(None, UNIX_EPOCH), "-");
        assert_eq!(age_text(Some(DAY * 9), UNIX_EPOCH), "today"); // a clock that was wrong
    }

    #[test]
    fn dates_are_correct() {
        let days = [0, -1, 11_016, 19_782, 20_811];
        let expected = [
            "1970-01-01",
            "1969-12-31",
            "2000-02-29",
            "2024-02-29",
            "2026-12-24",
        ];
        assert_eq!(days.map(|day| date_text(day * DAY + 5)), expected);
    }

    #[test]
    fn names_cannot_drive_the_terminal() {
        assert_eq!(clean("a\x1b[2Jb\nc\u{202e}"), "a?[2Jb?c?");
        assert_eq!(shorten(&"é".repeat(40)).chars().count(), MAX_NAME);
    }
}
