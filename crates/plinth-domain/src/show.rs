//! What a button shows: a value Plinth reads itself, from its closed
//! catalogue of sources, written into the button's label where it says
//! `{value}`.
//!
//! A reading only chooses what a button shows; it never fires anything.

use std::collections::BTreeMap;
use std::time::Duration;

use crate::action::Action;
use crate::error::InvalidCode;
use crate::image::ImageRef;
use crate::language::{FaceEntry, LanguageTag};
use crate::theme::{ThemeOverrides, Tone};

/// What a button shows: its source, how often it is read again, and the
/// faces the reading chooses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Show {
    pub source: Source,
    /// How often the source is read again, in milliseconds, as the template
    /// writes it: `None` takes the source's own (see [`Show::every`]).
    pub every_ms: Option<u32>,
    /// The faces of the button, in the order the template writes them: the
    /// first whose condition the reading meets is the one it shows. Empty
    /// for a button that is always as it is written.
    pub faces: Vec<Face>,
    /// What it writes between the units and the tenths of a number: the one
    /// of the language the button is shown in, `.` until it is in one (see
    /// `Template::writing_numbers_in`).
    pub decimal_mark: char,
}

/// One face of a button: its condition and what it changes while the
/// reading meets it. What it does not say is the button's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Face {
    pub condition: Condition,
    /// The label instead of the button's, `{value}` and all.
    pub label: Option<String>,
    /// The sublabel instead of the button's, `{value}` and all. Not
    /// translated: over the button's in any language.
    pub sublabel: Option<String>,
    /// The icon instead of the button's.
    pub icon: Option<ImageRef>,
    /// The image instead of the button's.
    pub image: Option<ImageRef>,
    /// The colours over the button's own, token by token.
    pub style: ThemeOverrides,
    /// The colour function instead of the button's, under the face's
    /// `style`; `None` keeps the button's.
    pub tone: Option<Tone>,
    /// What a tap fires instead of the button's own tap; only keys.
    pub tap: Option<Action>,
    /// What it says in each language it declares, over its own `label` and
    /// `sublabel`.
    pub languages: BTreeMap<LanguageTag, FaceEntry>,
}

/// When a face is the one shown, from a closed set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Condition {
    /// The state of a button that switches with each tap: `on` or `off`.
    Value(bool),
    /// A reading greater than this: a percent, or whole GB.
    Above(u32),
    /// A reading less than this: a percent, or whole GB.
    Below(u32),
}

impl Condition {
    /// Whether `reading` meets the condition: never with no reading or
    /// one that could not be read. A share compares as it is; GB compare
    /// with their decimal, so `Above(24)` takes 24.1 and not 24.0. `Value`
    /// takes the state of a toggle that is the same.
    pub fn met_by(&self, reading: Option<&Reading>) -> bool {
        if let (Condition::Value(on), Some(Reading::Toggle(state))) = (self, reading) {
            return on == state;
        }
        // The reading and the number, both in tenths for GB.
        let (read, limit) = match (self, reading) {
            (Condition::Above(n) | Condition::Below(n), Some(Reading::Percent(p))) => {
                (u64::from(*p), u64::from(*n))
            }
            (Condition::Above(n) | Condition::Below(n), Some(Reading::Gigabytes { tenths })) => {
                (u64::from(*tenths), u64::from(*n) * 10)
            }
            _ => return false,
        };
        match self {
            Condition::Above(_) => read > limit,
            Condition::Below(_) => read < limit,
            Condition::Value(_) => false,
        }
    }

    /// How a template writes this kind of condition: `value` or `when`.
    pub fn written(&self) -> &'static str {
        match self {
            Condition::Value(_) => "value",
            Condition::Above(_) | Condition::Below(_) => "when",
        }
    }
}

/// Where the value a button shows comes from, from Plinth's closed
/// catalogue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// The state of the button itself, `on` or `off`, which switches with
    /// each tap it sends. It is not read: it starts `off` with each
    /// template loaded.
    SelfToggle,
    /// The local time of the system, written as its format says.
    Clock(ClockFormat),
    /// The load of the whole CPU since it was last read, in percent.
    SystemCpu,
    /// The memory in use, in percent or in GB as its unit says.
    SystemMemory(MemoryUnit),
}

/// How `system.memory` writes the memory in use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MemoryUnit {
    /// In percent of the whole memory, 0 to 100.
    #[default]
    Percent,
    /// In GB in use, with one decimal (1 GB = 1024³ bytes).
    Gb,
}

impl Source {
    /// How a template writes the source.
    pub fn name(&self) -> &'static str {
        match self {
            Source::SelfToggle => "self.toggle",
            Source::Clock(_) => "clock",
            Source::SystemCpu => "system.cpu",
            Source::SystemMemory(_) => "system.memory",
        }
    }

    /// Whether a face of this source may take `condition`: `when` for
    /// the CPU and the memory, `value` for `self.toggle`; the clock shows
    /// text and takes no faces at all.
    pub fn takes(&self, condition: &Condition) -> bool {
        match condition {
            Condition::Above(_) | Condition::Below(_) => {
                matches!(self, Source::SystemCpu | Source::SystemMemory(_))
            }
            Condition::Value(_) => matches!(self, Source::SelfToggle),
        }
    }

    /// How often the source is read again when the template does not say:
    /// never for `self.toggle`, which changes on a tap.
    fn default_every(&self) -> Option<Duration> {
        match self {
            Source::SelfToggle => None,
            Source::Clock(_) => Some(Duration::from_millis(1000)),
            Source::SystemCpu | Source::SystemMemory(_) => Some(Duration::from_millis(2000)),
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
    /// A share, 0 to 100: the CPU load or the memory in use.
    Percent(u8),
    /// The memory in use, in tenths of a GB.
    Gigabytes { tenths: u32 },
    /// The state of a button that switches with each tap: `on` (`true`)
    /// or `off`.
    Toggle(bool),
}

/// The memory of the system: how much there is, and how much is free.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryUse {
    pub total_bytes: u64,
    pub available_bytes: u64,
}

/// The bytes of a GB, as Windows counts the memory: 1024³.
const BYTES_PER_GB: u64 = 1024 * 1024 * 1024;

impl MemoryUse {
    /// The bytes in use: what is not available, none if more is available
    /// than there is.
    fn used_bytes(&self) -> u64 {
        self.total_bytes.saturating_sub(self.available_bytes)
    }

    /// The share of the memory in use, 0 to 100, rounded to the nearest
    /// with a half up; 0 with no memory at all.
    pub fn percent(&self) -> u8 {
        let share = rounded_ratio(u128::from(self.used_bytes()) * 100, self.total_bytes.into());
        u8::try_from(share.min(100)).unwrap_or(100)
    }

    /// The memory in use in tenths of a GB (1024³ bytes), rounded to the
    /// nearest with a half up.
    pub fn used_tenths_of_gb(&self) -> u32 {
        tenths_of_gb(self.used_bytes())
    }

    /// The memory there is, in the same way.
    pub fn total_tenths_of_gb(&self) -> u32 {
        tenths_of_gb(self.total_bytes)
    }
}

/// `bytes` in tenths of a GB, rounded to the nearest with a half up.
fn tenths_of_gb(bytes: u64) -> u32 {
    let tenths = rounded_ratio(u128::from(bytes) * 10, BYTES_PER_GB.into());
    u32::try_from(tenths).unwrap_or(u32::MAX)
}

/// `numerator / denominator` rounded to the nearest with a half up; 0 for a
/// denominator of 0.
fn rounded_ratio(numerator: u128, denominator: u128) -> u128 {
    if denominator == 0 {
        return 0;
    }
    (numerator * 2 + denominator) / (denominator * 2)
}

/// A number given in tenths, with one decimal after `decimal_mark`.
pub(crate) fn write_tenths(tenths: u32, decimal_mark: char) -> String {
    format!("{}{decimal_mark}{}", tenths / 10, tenths % 10)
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

/// The state of a toggle not switched yet.
const OFF: &Reading = &Reading::Toggle(false);

impl Show {
    /// `reading` as the source has it: a toggle with no state yet is off.
    fn as_read<'a>(&self, reading: Option<&'a Reading>) -> Option<&'a Reading> {
        match (&self.source, reading) {
            (Source::SelfToggle, None) => Some(OFF),
            _ => reading,
        }
    }

    /// The value the button shows for `reading`: the time in its format for
    /// the clock, the percent for the CPU and the memory, or the GB in use
    /// with one decimal, `on` or `off` for a toggle (`off` until it is
    /// switched), and [`NO_VALUE`] for a value not read yet, that could not
    /// be read, or of another source.
    pub fn text(&self, reading: Option<&Reading>) -> String {
        match (&self.source, self.as_read(reading)) {
            (Source::SelfToggle, Some(Reading::Toggle(on))) => {
                if *on { "on" } else { "off" }.to_string()
            }
            (Source::Clock(format), Some(Reading::Time(time))) => format.write(time),
            (
                Source::SystemCpu | Source::SystemMemory(MemoryUnit::Percent),
                Some(Reading::Percent(percent)),
            ) => percent.to_string(),
            (Source::SystemMemory(MemoryUnit::Gb), Some(Reading::Gigabytes { tenths })) => {
                write_tenths(*tenths, self.decimal_mark)
            }
            _ => NO_VALUE.to_string(),
        }
    }

    /// Which of the button's faces `reading` chooses, counting from 0: the
    /// first whose condition it meets ([`Condition::met_by`]), a toggle
    /// not switched yet counting as `off`. `None`, when it meets none,
    /// keeps the button as it is written.
    pub fn face_for(&self, reading: Option<&Reading>) -> Option<usize> {
        let reading = self.as_read(reading);
        self.faces
            .iter()
            .position(|face| face.condition.met_by(reading))
    }

    /// How often the source is read again: its `every_ms`, or the
    /// source's own, 1000 ms for the clock and 2000 ms for the CPU and the
    /// memory. `None` for `self.toggle`: it is never read, it changes on a
    /// tap.
    pub fn every(&self) -> Option<Duration> {
        let own = self.source.default_every()?;
        Some(
            self.every_ms
                .map_or(own, |ms| Duration::from_millis(u64::from(ms))),
        )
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
            faces: Vec::new(),
            decimal_mark: '.',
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

    const GIB: u64 = 1024 * 1024 * 1024;

    fn system(source: Source) -> Show {
        Show {
            source,
            every_ms: None,
            faces: Vec::new(),
            decimal_mark: '.',
        }
    }

    #[test]
    fn the_memory_in_use_is_a_percent_and_gigabytes() {
        let memory = MemoryUse {
            total_bytes: 32 * GIB,
            available_bytes: 8 * GIB,
        };
        assert_eq!(memory.percent(), 75);
        assert_eq!(memory.used_tenths_of_gb(), 240);
        let percent = system(Source::SystemMemory(MemoryUnit::Percent));
        let gb = system(Source::SystemMemory(MemoryUnit::Gb));
        assert_eq!(
            percent.text(Some(&Reading::Percent(memory.percent()))),
            "75"
        );
        assert_eq!(
            gb.text(Some(&Reading::Gigabytes {
                tenths: memory.used_tenths_of_gb()
            })),
            "24.0"
        );
        let third = MemoryUse {
            total_bytes: 3,
            available_bytes: 2,
        };
        assert_eq!(third.percent(), 33);
    }

    #[test]
    fn the_memory_in_use_rounds_half_up() {
        // 1 of 200 bytes is 0.5 %: 1. 199 of 200 is 99.5 %: 100.
        let of_200 = |used: u64| MemoryUse {
            total_bytes: 200,
            available_bytes: 200 - used,
        };
        assert_eq!(of_200(1).percent(), 1);
        assert_eq!(of_200(199).percent(), 100);
        assert_eq!(of_200(0).percent(), 0);
        assert_eq!(of_200(200).percent(), 100);
        // Just under a half rounds down: 0.49 %.
        let under = MemoryUse {
            total_bytes: 10_000,
            available_bytes: 10_000 - 49,
        };
        assert_eq!(under.percent(), 0);
        // Half a tenth of a GB in use (0.05 GB, the first whole byte at or
        // above it) is 0.1; a byte less is 0.0.
        let gb = |used: u64| MemoryUse {
            total_bytes: 32 * GIB,
            available_bytes: 32 * GIB - used,
        };
        let half_a_tenth = GIB.div_ceil(20);
        assert_eq!(gb(half_a_tenth).used_tenths_of_gb(), 1);
        assert_eq!(gb(half_a_tenth - 1).used_tenths_of_gb(), 0);
        assert_eq!(gb(7 * GIB + GIB / 2).used_tenths_of_gb(), 75);
        // More free than there is counts as none in use; no memory, 0 %.
        let odd = MemoryUse {
            total_bytes: 10,
            available_bytes: 11,
        };
        assert_eq!((odd.percent(), odd.used_tenths_of_gb()), (0, 0));
        let none = MemoryUse {
            total_bytes: 0,
            available_bytes: 0,
        };
        assert_eq!(none.percent(), 0);
    }

    #[test]
    fn the_cpu_and_the_memory_show_their_reading() {
        let cpu = system(Source::SystemCpu);
        assert_eq!(cpu.text(Some(&Reading::Percent(17))), "17");
        assert_eq!(cpu.text(Some(&Reading::Percent(100))), "100");
        assert_eq!(cpu.text(None), "\u{2013}");
        assert_eq!(cpu.text(Some(&Reading::Unavailable)), "\u{2013}");
        let gb = system(Source::SystemMemory(MemoryUnit::Gb));
        assert_eq!(gb.text(Some(&Reading::Gigabytes { tenths: 7 })), "0.7");
        assert_eq!(gb.text(Some(&Reading::Gigabytes { tenths: 311 })), "31.1");
        assert_eq!(gb.text(None), "\u{2013}");
        // A reading of another kind is not the source's: a dash.
        assert_eq!(gb.text(Some(&Reading::Percent(75))), "\u{2013}");
        assert_eq!(
            cpu.text(Some(&Reading::Gigabytes { tenths: 240 })),
            "\u{2013}"
        );
        assert_eq!(clock(None).text(Some(&Reading::Percent(17))), "\u{2013}");
    }

    #[test]
    fn the_cpu_and_the_memory_are_read_every_two_seconds() {
        let two = Some(Duration::from_millis(2000));
        assert_eq!(system(Source::SystemCpu).every(), two);
        assert_eq!(
            system(Source::SystemMemory(MemoryUnit::Percent)).every(),
            two
        );
        assert_eq!(system(Source::SystemMemory(MemoryUnit::Gb)).every(), two);
        let own = Show {
            source: Source::SystemCpu,
            every_ms: Some(500),
            faces: Vec::new(),
            decimal_mark: '.',
        };
        assert_eq!(own.every(), Some(Duration::from_millis(500)));
        assert_eq!(MemoryUnit::default(), MemoryUnit::Percent);
    }

    /// A face with `condition` that changes nothing else.
    fn face(condition: Condition) -> Face {
        Face {
            condition,
            label: None,
            sublabel: None,
            icon: None,
            image: None,
            style: ThemeOverrides::default(),
            tone: None,
            tap: None,
            languages: BTreeMap::new(),
        }
    }

    fn with_faces(source: Source, conditions: &[Condition]) -> Show {
        Show {
            faces: conditions.iter().copied().map(face).collect(),
            ..system(source)
        }
    }

    #[test]
    fn the_first_face_the_reading_meets_is_chosen() {
        let cpu = with_faces(
            Source::SystemCpu,
            &[Condition::Above(80), Condition::Above(50)],
        );
        let at = |percent: u8| cpu.face_for(Some(&Reading::Percent(percent)));
        assert_eq!(at(81), Some(0));
        assert_eq!(at(60), Some(1));
        assert_eq!(at(51), Some(1));
        assert_eq!(at(50), None);
        assert_eq!(cpu.face_for(Some(&Reading::Unavailable)), None);
        assert_eq!(cpu.face_for(None), None);

        let below = with_faces(Source::SystemCpu, &[Condition::Below(30)]);
        assert_eq!(below.face_for(Some(&Reading::Percent(29))), Some(0));
        assert_eq!(below.face_for(Some(&Reading::Percent(30))), None);
        assert_eq!(below.face_for(None), None);

        let gb = with_faces(
            Source::SystemMemory(MemoryUnit::Gb),
            &[Condition::Above(24), Condition::Below(2)],
        );
        let tenths = |tenths: u32| gb.face_for(Some(&Reading::Gigabytes { tenths }));
        assert_eq!(tenths(241), Some(0));
        assert_eq!(tenths(240), None);
        assert_eq!(tenths(19), Some(1));
        assert_eq!(tenths(20), None);
        // A button without faces is always as it is written.
        assert_eq!(clock(None).face_for(Some(&Reading::Time(at_time()))), None);
    }

    fn at_time() -> LocalTime {
        at(13, 5, 9)
    }

    #[test]
    fn a_condition_fits_its_source() {
        for (source, name) in [
            (Source::Clock(ClockFormat::default()), "clock"),
            (Source::SystemCpu, "system.cpu"),
            (Source::SystemMemory(MemoryUnit::Gb), "system.memory"),
        ] {
            assert_eq!(source.name(), name);
        }
        let when = Condition::Above(80);
        let value = Condition::Value(true);
        assert_eq!((when.written(), value.written()), ("when", "value"));
        assert!(Source::SystemCpu.takes(&when));
        assert!(Source::SystemCpu.takes(&Condition::Below(2)));
        assert!(Source::SystemMemory(MemoryUnit::Percent).takes(&when));
        assert!(!Source::SystemCpu.takes(&value));
        assert!(!Source::SystemMemory(MemoryUnit::Gb).takes(&value));
        assert!(!Source::Clock(ClockFormat::default()).takes(&when));
        // A value meets no `when` that has no number to compare.
        assert!(!when.met_by(Some(&Reading::Time(at_time()))));
        // `self.toggle` takes `value`, and only it.
        assert_eq!(Source::SelfToggle.name(), "self.toggle");
        assert!(Source::SelfToggle.takes(&value));
        assert!(Source::SelfToggle.takes(&Condition::Value(false)));
        assert!(!Source::SelfToggle.takes(&when));
        assert!(!Source::SelfToggle.takes(&Condition::Below(2)));
        assert!(!Source::Clock(ClockFormat::default()).takes(&value));
    }

    #[test]
    fn a_toggle_is_off_until_it_is_switched() {
        let toggle = with_faces(
            Source::SelfToggle,
            &[Condition::Value(true), Condition::Value(false)],
        );
        // Not switched yet, it is off: the `off` face from the start.
        assert_eq!(toggle.face_for(None), Some(1));
        assert_eq!(toggle.text(None), "off");
        assert_eq!(toggle.face_for(Some(&Reading::Toggle(true))), Some(0));
        assert_eq!(toggle.text(Some(&Reading::Toggle(true))), "on");
        assert_eq!(toggle.face_for(Some(&Reading::Toggle(false))), Some(1));
        assert_eq!(toggle.text(Some(&Reading::Toggle(false))), "off");
        // Only an `on` face: none while it is off.
        let on_only = with_faces(Source::SelfToggle, &[Condition::Value(true)]);
        assert_eq!(on_only.face_for(None), None);
        assert_eq!(on_only.face_for(Some(&Reading::Toggle(true))), Some(0));
        // A reading of another kind is not a toggle's.
        assert_eq!(on_only.face_for(Some(&Reading::Percent(90))), None);
        // It is never read again: it changes on a tap.
        assert_eq!(toggle.every(), None);
        // A state is no number: it meets no `when`, and a share meets no
        // `value`.
        assert!(!Condition::Above(0).met_by(Some(&Reading::Toggle(true))));
        assert!(!Condition::Value(true).met_by(Some(&Reading::Percent(90))));
        // The CPU not read meets no `value`, as no `when`.
        let cpu = with_faces(Source::SystemCpu, &[Condition::Value(false)]);
        assert_eq!(cpu.face_for(None), None);
    }
}
