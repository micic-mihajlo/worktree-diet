//! How sizes, ages and names read.

const DAY_MS: i64 = 86_400_000;
const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];

/// The unit and precision a size is shown in: three significant figures, 512 MB, 4.98 GB, 14.2 GB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    pub unit: &'static str,
    divisor: f64,
    digits: usize,
}

impl Scale {
    pub fn of(bytes: u64) -> Self {
        let bytes = bytes as f64;
        let mut index = 0;
        while index < UNITS.len() - 1 {
            // 1023.6 KB rounds to "1024 KB", so it moves on to 1 MB too.
            let value = bytes / 1024f64.powi(index as i32);
            let shown = 10f64.powi(digits(index, value) as i32);
            if (value * shown).round() / shown < 1024.0 {
                break;
            }
            index += 1;
        }
        let divisor = 1024f64.powi(index as i32);
        Self { unit: UNITS[index], divisor, digits: digits(index, bytes / divisor) }
    }

    /// `bytes` in this unit with every digit kept, so a number that counts up keeps its shape.
    pub fn fixed(self, bytes: u64) -> String {
        format!("{:.*}", self.digits, bytes as f64 / self.divisor)
    }

    /// `bytes` in this unit without trailing zeros.
    pub fn trimmed(self, bytes: u64) -> String {
        let text = self.fixed(bytes);
        if self.digits == 0 { text } else { text.trim_end_matches('0').trim_end_matches('.').to_owned() }
    }
}

fn digits(unit: usize, value: f64) -> usize {
    match value {
        _ if unit == 0 => 0,
        100.0.. => 0,
        10.0.. => 1,
        _ => 2,
    }
}

pub fn bytes(bytes: u64) -> String {
    let scale = Scale::of(bytes);
    format!("{} {}", scale.trimmed(bytes), scale.unit)
}

pub fn days_since(time: i64, now: i64) -> i64 {
    (now - time).max(0) / DAY_MS
}

pub fn age(time: Option<i64>, now: i64) -> String {
    let Some(time) = time else { return "Unknown".to_owned() };
    let days = days_since(time, now);
    let nearest = |unit: i64| (days as f64 / unit as f64).round() as i64;
    match days {
        0 => "Today".to_owned(),
        1 => "Yesterday".to_owned(),
        2..14 => format!("{days} days ago"),
        14..60 => format!("{} weeks ago", nearest(7)),
        60..365 => format!("{} months ago", nearest(30)),
        _ => format!("{} ago", plural(nearest(365) as usize, "year")),
    }
}

pub fn plural(count: usize, noun: &str) -> String {
    format!("{count} {noun}{}", if count == 1 { "" } else { "s" })
}

pub fn base_name(path: &str) -> &str {
    path.trim_end_matches('/').rsplit('/').next().filter(|name| !name.is_empty()).unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * MB;

    #[test]
    fn sizes_use_three_significant_figures() {
        for (size, shown) in [
            (0.0, "0 B"),
            (1023.0, "1023 B"),
            (1536.0, "1.5 KB"),
            (512.0 * MB, "512 MB"),
            (100.0 * MB, "100 MB"),
            (4.98 * GB, "4.98 GB"),
            (14.24 * GB, "14.2 GB"),
            (3000.0 * 1024.0 * GB, "3000 TB"),
        ] {
            assert_eq!(bytes(size as u64), shown);
        }
    }

    #[test]
    fn sizes_roll_over_instead_of_showing_1024() {
        assert_eq!(bytes((MB - 1.0) as u64), "1 MB");
        assert_eq!(bytes((GB - 300.0 * 1024.0) as u64), "1 GB");
    }

    #[test]
    fn ages_use_the_largest_sensible_unit() {
        let now = 1_800_000_000_000;
        assert_eq!(age(None, now), "Unknown");
        assert_eq!(age(Some(now + DAY_MS), now), "Today");
        for (days, shown) in [
            (0, "Today"),
            (1, "Yesterday"),
            (13, "13 days ago"),
            (14, "2 weeks ago"),
            (59, "8 weeks ago"),
            (60, "2 months ago"),
            (364, "12 months ago"),
            (365, "1 year ago"),
            (800, "2 years ago"),
        ] {
            assert_eq!(age(Some(now - days * DAY_MS), now), shown);
        }
    }

    #[test]
    fn base_names_ignore_trailing_slashes() {
        assert_eq!(base_name("/work/app/"), "app");
        assert_eq!(base_name("/"), "/");
    }
}
