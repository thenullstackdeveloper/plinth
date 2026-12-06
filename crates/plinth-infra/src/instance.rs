//! Being the only Plinth running for this user: two `SingleInstance`
//! adapters. On Windows [`NamedMutexInstance`] holds a named mutex of the
//! user's session; elsewhere [`LockFileInstance`] holds a lock on a file in
//! Plinth's config folder. Either is let go when its lock is dropped, and by
//! the system when the process ends.

use std::fs::{File, OpenOptions, TryLockError};
use std::path::PathBuf;

use plinth_application::{InstanceError, InstanceLock, SingleInstance};

#[cfg(target_os = "windows")]
pub use windows_mutex::{NamedMutexInstance, PLINTH_MUTEX};

/// Claims the instance with an exclusive lock on a file. Plinth uses it on
/// macOS and Linux.
pub struct LockFileInstance {
    path: PathBuf,
}

impl LockFileInstance {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// Default location: `dirs::config_dir()/plinth/plinth.lock`.
    pub fn at_default_location() -> Result<Self, InstanceError> {
        let dir = dirs::config_dir()
            .ok_or_else(|| InstanceError("could not determine the config directory".into()))?;
        Ok(Self::new(dir.join("plinth").join("plinth.lock")))
    }
}

/// The open lock file: closing it, when the lock is dropped, lets it go.
struct LockFileLock {
    _file: File,
}

impl InstanceLock for LockFileLock {}

impl SingleInstance for LockFileInstance {
    fn claim(&self) -> Result<Option<Box<dyn InstanceLock>>, InstanceError> {
        let failed = |e: std::io::Error| InstanceError(e.to_string());
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(failed)?;
        }
        let file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(&self.path)
            .map_err(failed)?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Box::new(LockFileLock { _file: file }))),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(e)) => Err(failed(e)),
        }
    }
}

#[cfg(target_os = "windows")]
mod windows_mutex {
    use plinth_application::{InstanceError, InstanceLock, SingleInstance};
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
    use windows::Win32::System::Threading::CreateMutexW;

    /// The mutex of the Plinth running. `Local\` keeps it to the user's
    /// session: another Windows session can have its own Plinth.
    pub const PLINTH_MUTEX: &str = "Local\\Plinth.SingleInstance";

    /// Claims the instance with a named mutex: the first to create it is
    /// the only one.
    pub struct NamedMutexInstance {
        /// The name in UTF-16, ending in a zero.
        name: Vec<u16>,
    }

    impl NamedMutexInstance {
        pub fn new(name: &str) -> Self {
            Self {
                name: name.encode_utf16().chain(std::iter::once(0)).collect(),
            }
        }
    }

    /// The mutex handle, kept as an integer so the lock is `Send + Sync`.
    struct NamedMutexLock {
        handle: isize,
    }

    impl InstanceLock for NamedMutexLock {}

    impl Drop for NamedMutexLock {
        fn drop(&mut self) {
            let _ = unsafe { CloseHandle(HANDLE(self.handle as *mut _)) };
        }
    }

    impl SingleInstance for NamedMutexInstance {
        fn claim(&self) -> Result<Option<Box<dyn InstanceLock>>, InstanceError> {
            // `name` ends in a zero and lives through the call.
            let handle = unsafe { CreateMutexW(None, false, PCWSTR(self.name.as_ptr())) }
                .map_err(|e| InstanceError(e.to_string()))?;
            // Read at once, before another call can change the thread's last
            // error: a mutex that already existed is still opened.
            let already = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
            if already {
                let _ = unsafe { CloseHandle(handle) };
                return Ok(None);
            }
            Ok(Some(Box::new(NamedMutexLock {
                handle: handle.0 as isize,
            })))
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// A mutex of its own for `test`, so as not to meet a Plinth running.
        fn instance_for(test: &str) -> NamedMutexInstance {
            NamedMutexInstance::new(&format!("Local\\Plinth.Test.{test}.{}", std::process::id()))
        }

        #[test]
        fn a_second_claim_finds_the_first() {
            let first = instance_for("second-claim").claim();
            assert!(matches!(first, Ok(Some(_))), "the first claim");

            let second = instance_for("second-claim").claim();
            assert!(matches!(second, Ok(None)), "the second claim");
            drop(first);
        }

        #[test]
        fn dropping_the_lock_frees_the_instance() {
            let first = instance_for("drop").claim();
            assert!(matches!(first, Ok(Some(_))), "the first claim");
            drop(first);

            let second = instance_for("drop").claim();
            assert!(matches!(second, Ok(Some(_))), "the claim after the drop");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Claim = Result<Option<Box<dyn InstanceLock>>, InstanceError>;

    /// What a claim gave, for a failed assertion.
    fn shown(claim: &Claim) -> String {
        match claim {
            Ok(Some(_)) => "Ok(Some(lock))".into(),
            Ok(None) => "Ok(None)".into(),
            Err(e) => format!("Err({e})"),
        }
    }

    /// An empty folder of its own for `test`.
    fn folder_for(test: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("plinth-instance-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_second_claim_finds_the_first() {
        let dir = folder_for("second-claim");
        let path = dir.join("plinth.lock");

        let first = LockFileInstance::new(path.clone()).claim();
        assert!(matches!(first, Ok(Some(_))), "{}", shown(&first));
        let second = LockFileInstance::new(path).claim();
        assert!(matches!(second, Ok(None)), "{}", shown(&second));

        drop((first, second));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dropping_the_lock_frees_the_instance() {
        let dir = folder_for("drop");
        let path = dir.join("plinth.lock");

        let first = LockFileInstance::new(path.clone()).claim();
        assert!(matches!(first, Ok(Some(_))), "{}", shown(&first));
        drop(first);
        let second = LockFileInstance::new(path).claim();
        assert!(matches!(second, Ok(Some(_))), "{}", shown(&second));

        drop(second);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_lock_file_folder_is_created() {
        let dir = folder_for("folder");
        let path = dir.join("plinth").join("plinth.lock");

        let claim = LockFileInstance::new(path.clone()).claim();
        assert!(matches!(claim, Ok(Some(_))), "{}", shown(&claim));
        assert!(path.is_file(), "{}", path.display());

        drop(claim);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
