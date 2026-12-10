//! `SystemReadings` on Windows: the local time with `GetLocalTime`.
//! Elsewhere Plinth reads nothing (`NoReadings`), and every value shows as
//! not read.

use plinth_domain::LocalTime;

/// The local time of the fields of a `SYSTEMTIME`, as Windows fills them,
/// if each is in its range: a month from 1 to 12, a day from 1 to 31, an
/// hour under 24 and a minute and a second under 60.
pub fn local_time_of(
    year: u16,
    month: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
) -> Option<LocalTime> {
    let within = |value: u16, range: std::ops::RangeInclusive<u8>| {
        u8::try_from(value)
            .ok()
            .filter(|value| range.contains(value))
    };
    Some(LocalTime {
        year,
        month: within(month, 1..=12)?,
        day: within(day, 1..=31)?,
        hour: within(hour, 0..=23)?,
        minute: within(minute, 0..=59)?,
        second: within(second, 0..=59)?,
    })
}

#[cfg(target_os = "windows")]
pub use windows_readings::WindowsReadings;

#[cfg(target_os = "windows")]
mod windows_readings {
    use plinth_application::{ReadError, SystemReadings};
    use plinth_domain::LocalTime;
    use windows::Win32::System::SystemInformation::GetLocalTime;

    use super::local_time_of;

    /// Reads the system Plinth runs on, on Windows.
    #[derive(Debug, Default)]
    pub struct WindowsReadings;

    impl WindowsReadings {
        pub fn new() -> Self {
            Self
        }
    }

    impl SystemReadings for WindowsReadings {
        fn local_time(&self) -> Result<LocalTime, ReadError> {
            // SAFETY: `GetLocalTime` only writes the `SYSTEMTIME` it
            // returns, which the call owns until it gives it back.
            let now = unsafe { GetLocalTime() };
            local_time_of(
                now.wYear,
                now.wMonth,
                now.wDay,
                now.wHour,
                now.wMinute,
                now.wSecond,
            )
            .ok_or_else(|| ReadError("Windows gave a local time out of range".into()))
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn the_local_time_is_read() {
            let now = WindowsReadings::new().local_time().unwrap();
            assert!(now.year >= 2026, "{now:?}");
            assert!((1..=12).contains(&now.month), "{now:?}");
            assert!((1..=31).contains(&now.day), "{now:?}");
            assert!(
                now.hour < 24 && now.minute < 60 && now.second < 60,
                "{now:?}"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_system_time_in_range_is_a_local_time() {
        assert_eq!(
            local_time_of(2026, 12, 10, 13, 5, 9),
            Some(LocalTime {
                year: 2026,
                month: 12,
                day: 10,
                hour: 13,
                minute: 5,
                second: 9,
            })
        );
        assert!(local_time_of(2026, 1, 1, 0, 0, 0).is_some());
        assert!(local_time_of(2026, 12, 31, 23, 59, 59).is_some());
    }

    #[test]
    fn a_system_time_out_of_range_is_none() {
        for (month, day, hour, minute, second) in [
            (0, 10, 13, 5, 9),
            (13, 10, 13, 5, 9),
            (12, 0, 13, 5, 9),
            (12, 32, 13, 5, 9),
            (12, 10, 24, 5, 9),
            (12, 10, 13, 60, 9),
            (12, 10, 13, 5, 60),
            (300, 10, 13, 5, 9),
        ] {
            assert_eq!(
                local_time_of(2026, month, day, hour, minute, second),
                None,
                "{month} {day} {hour} {minute} {second}"
            );
        }
    }
}
