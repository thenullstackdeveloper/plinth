//! What a button shows: a value Plinth reads itself, from its closed
//! catalogue of sources, written into the button's label where it says
//! `{value}`.
//!
//! A reading only chooses what a button shows; it never fires anything.

use std::time::Duration;

use crate::error::InvalidCode;

/// What a button shows: its source and how often it is read again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Show {
    pub source: Source,
    /// How often the source is read again, in milliseconds, as the template
    /// writes it: `None` takes the source's own (see [`Show::every`]).
    pub every_ms: Option<u32>,
}

/// Where the value a button shows comes from, from Plinth's closed
/// catalogue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// The local time of the system, written as its format says.
    Clock(ClockFormat),
}

impl Source {
    /// How often the source is read again when the template does not say.
    fn default_every(&self) -> Duration {
        match self {
            Source::Clock(_) => Duration::from_millis(1000),
        }
    }
}

/// A reading of a source, as the host keeps it for each button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reading {
    /// The source could not be read.
    Unavailable,
    /// The local time.
    Time(LocalTime),
}

/// The local time of the system, as its calendar and its clock show it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

/// What a value that was not read, or could not be, shows: an en dash.
pub const NO_VALUE: &str = "\u{2013}";

impl Show {
    /// The value the button shows for `reading`: the time in its format for
    /// the clock, and [`NO_VALUE`] for a value not read yet or that could
    /// not be read.
    pub fn text(&self, reading: Option<&Reading>) -> String {
        match (&self.source, reading) {
            (Source::Clock(format), Some(Reading::Time(time))) => format.write(time),
            (Source::Clock(_), Some(Reading::Unavailable) | None) => NO_VALUE.to_string(),
        }
    }

    /// Which of the button's faces `reading` chooses, counting from 0:
    /// `None` keeps the button as it is written. A button has no faces yet.
    pub fn face_for(&self, _reading: Option<&Reading>) -> Option<usize> {
        None
    }

    /// How often the source is read again: its `every_ms`, or the
    /// source's own, 1000 ms for the clock.
    pub fn every(&self) -> Option<Duration> {
        Some(self.every_ms.map_or_else(
            || self.source.default_every(),
            |ms| Duration::from_millis(u64::from(ms)),
        ))
    }
}

/// One part of a clock format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ClockPart {
    /// `HH`: the hour, 00 to 23.
    Hour,
    /// `mm`: the minute.
    Minute,
    /// `ss`: the second.
    Second,
    /// `dd`: the day of the month.
    Day,
    /// `MM`: the month, 01 to 12.
    Month,
    /// `yyyy`: the year, in four digits.
    Year,
    /// One of `:`, `/`, `-`, `.` or a space, written as it is.
    Separator(char),
}

/// How the clock writes the time: `HH`, `mm`, `ss`, `dd`, `MM` and `yyyy`,
/// with `:`, `/`, `-`, `.` or a space between them. No names of days or
/// months: they depend on the language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockFormat(Vec<ClockPart>);

/// The parts of a clock format, as they are written, longest first.
const CLOCK_PARTS: [(&str, ClockPart); 6] = [
    ("yyyy", ClockPart::Year),
    ("HH", ClockPart::Hour),
    ("mm", ClockPart::Minute),
    ("ss", ClockPart::Second),
    ("dd", ClockPart::Day),
    ("MM", ClockPart::Month),
];

impl ClockFormat {
    /// `raw` as a clock format, if it is written only with its parts and
    /// separators and is not empty; else `InvalidCode::BadClockFormat`.
    pub fn parse(raw: &str) -> Result<ClockFormat, InvalidCode> {
        let bad = || InvalidCode::BadClockFormat(raw.to_string());
        let mut parts = Vec::new();
        let mut rest = raw;
        while !rest.is_empty() {
            if let Some((written, part)) = CLOCK_PARTS
                .iter()
                .find(|(written, _)| rest.starts_with(written))
            {
                parts.push(*part);
                rest = &rest[written.len()..];
                continue;
            }
            let separator = rest.chars().next().ok_or_else(bad)?;
            if !matches!(separator, ':' | '/' | '-' | '.' | ' ') {
                return Err(bad());
            }
            parts.push(ClockPart::Separator(separator));
            rest = &rest[separator.len_utf8()..];
        }
        if parts.is_empty() {
            return Err(bad());
        }
        Ok(ClockFormat(parts))
    }

    /// `time` written in this format.
    pub fn write(&self, time: &LocalTime) -> String {
        self.0
            .iter()
            .map(|part| match part {
                ClockPart::Hour => format!("{:02}", time.hour),
                ClockPart::Minute => format!("{:02}", time.minute),
                ClockPart::Second => format!("{:02}", time.second),
                ClockPart::Day => format!("{:02}", time.day),
                ClockPart::Month => format!("{:02}", time.month),
                ClockPart::Year => format!("{:04}", time.year),
                ClockPart::Separator(c) => c.to_string(),
            })
            .collect()
    }
}

/// `HH:mm`, what a clock without `format` shows.
impl Default for ClockFormat {
    fn default() -> Self {
        Self(vec![
            ClockPart::Hour,
            ClockPart::Separator(':'),
            ClockPart::Minute,
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(hour: u8, minute: u8, second: u8) -> LocalTime {
        LocalTime {
            year: 2026,
            month: 12,
            day: 10,
            hour,
            minute,
            second,
        }
    }

    fn written(format: &str, time: LocalTime) -> String {
        ClockFormat::parse(format).unwrap().write(&time)
    }

    #[test]
    fn a_clock_format_writes_the_time() {
        assert_eq!(written("HH:mm", at(13, 5, 9)), "13:05");
        assert_eq!(written("dd/MM/yyyy", at(13, 5, 9)), "10/12/2026");
        assert_eq!(written("HH:mm:ss", at(13, 5, 9)), "13:05:09");
        assert_eq!(written("yyyy-MM-dd HH.mm", at(7, 0, 0)), "2026-12-10 07.00");
        let early = LocalTime {
            year: 987,
            month: 1,
            day: 2,
            ..at(0, 0, 0)
        };
        assert_eq!(written("dd.MM.yyyy", early), "02.01.0987");
        assert_eq!(ClockFormat::default().write(&at(9, 30, 0)), "09:30");
        assert_eq!(ClockFormat::parse("HH:mm"), Ok(ClockFormat::default()));
    }

    #[test]
    fn a_bad_clock_format_is_refused() {
        for raw in [
            "hh:mm",
            "HH:mm %",
            "",
            "H:mm",
            "HH_mm",
            "HHmmy",
            "HH:mm\u{2013}",
        ] {
            assert_eq!(
                ClockFormat::parse(raw),
                Err(InvalidCode::BadClockFormat(raw.to_string())),
                "{raw:?}"
            );
        }
        assert_eq!(
            InvalidCode::BadClockFormat("hh:mm".into()).to_string(),
            "has the clock format `hh:mm`; it is written with HH, mm, ss, dd, MM, yyyy and `:`, `/`, `-`, `.` or a space"
        );
    }

    fn clock(every_ms: Option<u32>) -> Show {
        Show {
            source: Source::Clock(ClockFormat::default()),
            every_ms,
        }
    }

    #[test]
    fn a_value_not_read_shows_a_dash() {
        let show = clock(None);
        assert_eq!(show.text(None), "\u{2013}");
        assert_eq!(show.text(Some(&Reading::Unavailable)), "\u{2013}");
        assert_eq!(show.text(Some(&Reading::Time(at(13, 5, 9)))), "13:05");
    }

    #[test]
    fn a_source_is_read_again_every_its_time() {
        assert_eq!(clock(None).every(), Some(Duration::from_millis(1000)));
        assert_eq!(clock(Some(1500)).every(), Some(Duration::from_millis(1500)));
    }

    #[test]
    fn a_button_has_no_faces_yet() {
        let show = clock(None);
        assert_eq!(show.face_for(None), None);
        assert_eq!(show.face_for(Some(&Reading::Time(at(13, 5, 9)))), None);
    }
}
