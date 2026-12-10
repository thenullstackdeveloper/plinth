//! `SystemReadings` on Windows: the local time with `GetLocalTime`, the CPU
//! load with `GetSystemTimes` and the memory with `GlobalMemoryStatusEx`.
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

/// The time the CPU has spent idle, in the kernel (idle included, as
/// `GetSystemTimes` counts it) and in user mode since the system started,
/// in any one unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuTimes {
    pub idle: u64,
    pub kernel: u64,
    pub user: u64,
}

/// The load of the CPU between two samples, 0 to 100: the share of the
/// time measured, kernel and user, that was not idle, rounded to the
/// nearest with a half up. `None` if no time was measured between them.
pub fn cpu_load_between(previous: CpuTimes, next: CpuTimes) -> Option<u8> {
    let idle = u128::from(next.idle.saturating_sub(previous.idle));
    let total = u128::from(next.kernel.saturating_sub(previous.kernel))
        + u128::from(next.user.saturating_sub(previous.user));
    if total == 0 {
        return None;
    }
    let busy = total.saturating_sub(idle);
    let load = (busy * 200 + total) / (total * 2);
    Some(u8::try_from(load.min(100)).unwrap_or(100))
}

#[cfg(target_os = "windows")]
pub use windows_readings::WindowsReadings;

#[cfg(target_os = "windows")]
mod windows_readings {
    use std::sync::Mutex;

    use plinth_application::{ReadError, SystemReadings};
    use plinth_domain::{LocalTime, MemoryUse};
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::SystemInformation::{
        GetLocalTime, GlobalMemoryStatusEx, MEMORYSTATUSEX,
    };
    use windows::Win32::System::Threading::GetSystemTimes;

    use super::{cpu_load_between, local_time_of, CpuTimes};

    /// Reads the system Plinth runs on, on Windows. Keeps the last sample
    /// of the CPU times, so each `cpu_load` measures since the one before.
    #[derive(Debug)]
    pub struct WindowsReadings {
        last_cpu: Mutex<Option<CpuTimes>>,
    }

    impl WindowsReadings {
        /// Takes a first sample of the CPU times, so the first `cpu_load`
        /// measures from now.
        pub fn new() -> Self {
            Self {
                last_cpu: Mutex::new(cpu_times().ok()),
            }
        }
    }

    impl Default for WindowsReadings {
        fn default() -> Self {
            Self::new()
        }
    }

    /// A `FILETIME` as one number of 100 ns.
    fn ticks(time: FILETIME) -> u64 {
        (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)
    }

    /// The CPU times of the whole system now.
    fn cpu_times() -> Result<CpuTimes, ReadError> {
        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        // SAFETY: the three pointers are to `FILETIME`s this frame owns,
        // which `GetSystemTimes` only writes.
        unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }
            .map_err(|e| ReadError(format!("GetSystemTimes failed: {e}")))?;
        Ok(CpuTimes {
            idle: ticks(idle),
            kernel: ticks(kernel),
            user: ticks(user),
        })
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

        fn cpu_load(&self) -> Result<Option<u8>, ReadError> {
            let next = cpu_times()?;
            let mut last = self
                .last_cpu
                .lock()
                .map_err(|_| ReadError("the last CPU sample was poisoned".into()))?;
            let load = last.and_then(|previous| cpu_load_between(previous, next));
            *last = Some(next);
            Ok(load)
        }

        fn memory(&self) -> Result<MemoryUse, ReadError> {
            let mut status = MEMORYSTATUSEX {
                dwLength: u32::try_from(std::mem::size_of::<MEMORYSTATUSEX>())
                    .map_err(|_| ReadError("MEMORYSTATUSEX does not fit its length".into()))?,
                ..Default::default()
            };
            // SAFETY: `status` is a `MEMORYSTATUSEX` this frame owns, with
            // its `dwLength` set as the call asks; it only writes it.
            unsafe { GlobalMemoryStatusEx(&mut status) }
                .map_err(|e| ReadError(format!("GlobalMemoryStatusEx failed: {e}")))?;
            Ok(MemoryUse {
                total_bytes: status.ullTotalPhys,
                available_bytes: status.ullAvailPhys,
            })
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

        #[test]
        fn the_cpu_load_is_read_since_the_sample_before() {
            let readings = WindowsReadings::new();
            std::thread::sleep(std::time::Duration::from_millis(200));
            let load = readings.cpu_load().unwrap();
            assert!(matches!(load, Some(0..=100)), "{load:?}");
        }

        #[test]
        fn the_memory_is_read() {
            let memory = WindowsReadings::new().memory().unwrap();
            assert!(memory.total_bytes > 0, "{memory:?}");
            assert!(memory.available_bytes <= memory.total_bytes, "{memory:?}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn times(idle: u64, kernel: u64, user: u64) -> CpuTimes {
        CpuTimes { idle, kernel, user }
    }

    #[test]
    fn the_cpu_load_is_the_share_not_idle() {
        let start = times(1_000, 5_000, 3_000);
        // 50 idle of 200: 75 %.
        assert_eq!(
            cpu_load_between(start, times(1_050, 5_100, 3_100)),
            Some(75)
        );
        // All idle, none idle.
        assert_eq!(cpu_load_between(start, times(1_100, 5_100, 3_000)), Some(0));
        assert_eq!(
            cpu_load_between(start, times(1_000, 5_100, 3_100)),
            Some(100)
        );
    }

    #[test]
    fn the_cpu_load_rounds_half_up() {
        let start = times(0, 0, 0);
        // 175 idle of 200: 12.5 %, 13. 1751 of 2000: 12.45 %, 12.
        assert_eq!(cpu_load_between(start, times(175, 100, 100)), Some(13));
        assert_eq!(
            cpu_load_between(start, times(1_751, 1_000, 1_000)),
            Some(12)
        );
        // 1 idle of 200: 99.5 %, 100.
        assert_eq!(cpu_load_between(start, times(1, 100, 100)), Some(100));
    }

    #[test]
    fn no_time_measured_is_no_load() {
        let start = times(1_000, 5_000, 3_000);
        assert_eq!(cpu_load_between(start, start), None);
        // Counters that went back measure no time either.
        assert_eq!(cpu_load_between(start, times(900, 4_000, 2_000)), None);
    }

    #[test]
    fn more_idle_than_measured_is_no_load() {
        let start = times(1_000, 5_000, 3_000);
        assert_eq!(cpu_load_between(start, times(1_500, 5_100, 3_100)), Some(0));
    }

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
