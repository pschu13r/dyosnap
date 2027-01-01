//! The local date and time, from the C library: it knows the time zone and daylight saving
//! from TZ or /etc/localtime, as `date` does.

/// A point in local time, down to the millisecond.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Local {
    year: i32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
    millis: u32,
}

impl Local {
    pub fn now() -> Self {
        let d = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        Self::at(d.as_secs() as libc::time_t, d.subsec_millis())
    }

    /// The local time for a Unix time (seconds) plus milliseconds.
    fn at(secs: libc::time_t, millis: u32) -> Self {
        // SAFETY: `tm` is plain data that localtime_r fills in; both pointers are valid for
        // the call, and localtime_r (unlike localtime) keeps no shared buffer.
        let tm = unsafe {
            let mut tm: libc::tm = std::mem::zeroed();
            libc::localtime_r(&secs, &mut tm);
            tm
        };
        Self {
            year: tm.tm_year + 1900,
            month: (tm.tm_mon + 1) as u32,
            day: tm.tm_mday as u32,
            hour: tm.tm_hour as u32,
            minute: tm.tm_min as u32,
            second: tm.tm_sec as u32,
            millis,
        }
    }

    /// One part of the time, named by its strftime letter: Y (4-digit year), y (2-digit year),
    /// m, d, H, M, S. None for any other letter.
    pub fn field(&self, letter: char) -> Option<String> {
        Some(match letter {
            'Y' => format!("{:04}", self.year),
            'y' => format!("{:02}", self.year.rem_euclid(100)),
            'm' => format!("{:02}", self.month),
            'd' => format!("{:02}", self.day),
            'H' => format!("{:02}", self.hour),
            'M' => format!("{:02}", self.minute),
            'S' => format!("{:02}", self.second),
            _ => return None,
        })
    }

    /// "2026-11-16 11-41-59": the date and the time with the given separator.
    pub fn stamp(&self, time_sep: char) -> String {
        format!(
            "{:04}-{:02}-{:02} {:02}{time_sep}{:02}{time_sep}{:02}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }

    /// "2026-11-16 11:41:59.042", for the log.
    pub fn stamp_millis(&self) -> String {
        format!("{}.{:03}", self.stamp(':'), self.millis)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(year: i32) -> Local {
        Local {
            year,
            month: 1,
            day: 5,
            hour: 9,
            minute: 3,
            second: 7,
            millis: 42,
        }
    }

    #[test]
    fn formats_fields() {
        let t = t(2026);
        assert_eq!(t.stamp('-'), "2026-01-05 09-03-07");
        assert_eq!(t.stamp_millis(), "2026-01-05 09:03:07.042");
        let all: Vec<_> = "YymdHMS".chars().map(|c| t.field(c).unwrap()).collect();
        assert_eq!(all, ["2026", "26", "01", "05", "09", "03", "07"]);
        assert_eq!(t.field('T'), None);
        assert_eq!(self::t(2005).field('y').as_deref(), Some("05"));
        assert_eq!(self::t(2100).field('y').as_deref(), Some("00"));
        assert_eq!(self::t(999).field('Y').as_deref(), Some("0999"));
    }

    #[test]
    fn epoch_is_within_a_day_of_1970() {
        // Whatever the zone, 86400 s after the epoch is 1 to 3 Jan 1970.
        let t = Local::at(86_400, 0);
        assert_eq!((t.year, t.month), (1970, 1));
        assert!((1..=3).contains(&t.day));
    }

    #[test]
    fn the_year_changes_in_every_zone() {
        // 2026-12-30 00:00 UTC and 2027-01-02 00:00 UTC: whatever the zone (UTC-12 to
        // UTC+14), the first is still in 2026 and the second already in 2027.
        assert_eq!(Local::at(1_798_588_800, 0).year, 2026);
        assert_eq!(Local::at(1_798_848_000, 0).year, 2027);
    }

    #[test]
    fn now_is_plausible() {
        let t = Local::now();
        assert!(t.year >= 2026 && (1..=12).contains(&t.month) && (1..=31).contains(&t.day));
        assert!(t.hour < 24 && t.minute < 60 && t.second < 62 && t.millis < 1000);
    }
}
