//! Whether this Plinth starts: only one runs per user. A second one ends at
//! once and says nothing, before any window or tray icon exists, so there
//! are never two panels sending keys.

#[cfg(not(target_os = "windows"))]
use plinth_application::InstanceError;
use plinth_application::{InstanceLock, SingleInstance};
use plinth_infra::data_dir::DataDir;

/// What [`startup`] decided.
pub enum Startup {
    /// Plinth runs, holding the lock while it lives; `None` when the check
    /// failed.
    Run(Option<Box<dyn InstanceLock>>),
    /// Another Plinth holds the instance: this one ends.
    AlreadyRunning,
}

/// Claims the instance. If it cannot be checked, Plinth runs: a failure of
/// the check must not leave the user without a panel.
pub fn startup(instance: &dyn SingleInstance) -> Startup {
    match instance.claim() {
        Ok(Some(lock)) => Startup::Run(Some(lock)),
        Ok(None) => Startup::AlreadyRunning,
        Err(e) => {
            eprintln!("plinth: could not check for another Plinth: {e}");
            Startup::Run(None)
        }
    }
}

/// The single instance check of the running platform, one for each data
/// folder: a named mutex on Windows, a lock file in the folder elsewhere.
#[cfg(target_os = "windows")]
pub fn platform_single_instance(data: Option<&DataDir>) -> Box<dyn SingleInstance> {
    use plinth_infra::data_dir::PLINTH_MUTEX;
    use plinth_infra::instance::NamedMutexInstance;
    let name = data.map_or_else(|| PLINTH_MUTEX.into(), DataDir::mutex_name);
    Box::new(NamedMutexInstance::new(&name))
}

#[cfg(not(target_os = "windows"))]
pub fn platform_single_instance(data: Option<&DataDir>) -> Box<dyn SingleInstance> {
    match data {
        Some(data) => Box::new(plinth_infra::instance::LockFileInstance::in_dir(data)),
        None => Box::new(UncheckedInstance(InstanceError(
            crate::NO_CONFIG_DIR.into(),
        ))),
    }
}

/// Stands in when the lock file has no place: every claim fails with why,
/// and [`startup`] lets Plinth run.
#[cfg(not(target_os = "windows"))]
struct UncheckedInstance(InstanceError);

#[cfg(not(target_os = "windows"))]
impl SingleInstance for UncheckedInstance {
    fn claim(&self) -> Result<Option<Box<dyn InstanceLock>>, InstanceError> {
        Err(InstanceError(self.0 .0.clone()))
    }
}

#[cfg(test)]
mod tests {
    use plinth_application::InstanceError;

    use super::*;

    struct FakeLock;

    impl InstanceLock for FakeLock {}

    enum Answer {
        First,
        Taken,
        Fails,
    }

    /// A `SingleInstance` that always gives the same answer.
    struct FakeInstance(Answer);

    impl SingleInstance for FakeInstance {
        fn claim(&self) -> Result<Option<Box<dyn InstanceLock>>, InstanceError> {
            match self.0 {
                Answer::First => Ok(Some(Box::new(FakeLock))),
                Answer::Taken => Ok(None),
                Answer::Fails => Err(InstanceError("broken".into())),
            }
        }
    }

    #[test]
    fn the_first_plinth_runs_holding_the_lock() {
        let decided = startup(&FakeInstance(Answer::First));
        assert!(matches!(decided, Startup::Run(Some(_))));
    }

    #[test]
    fn a_second_plinth_does_not_run() {
        let decided = startup(&FakeInstance(Answer::Taken));
        assert!(matches!(decided, Startup::AlreadyRunning));
    }

    #[test]
    fn plinth_runs_when_the_check_fails() {
        let decided = startup(&FakeInstance(Answer::Fails));
        assert!(matches!(decided, Startup::Run(None)));
    }
}
