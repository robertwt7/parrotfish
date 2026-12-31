//! Keeps the computer from going to sleep in the middle of a film. The screen may go off.

/// For as long as this exists. It belongs to the thread that made it.
pub struct Awake {
    #[cfg(target_os = "macos")]
    _caffeinate: Option<crate::engines::Running>,
}

impl Awake {
    #[cfg(windows)]
    #[allow(clippy::new_without_default)]
    pub fn new() -> Awake {
        use windows_sys::Win32::System::Power::{ES_CONTINUOUS, ES_SYSTEM_REQUIRED, SetThreadExecutionState};
        unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED) };
        Awake {}
    }

    #[cfg(target_os = "macos")]
    #[allow(clippy::new_without_default)]
    pub fn new() -> Awake {
        let mut command = std::process::Command::new("/usr/bin/caffeinate");
        // It also ends by itself when Parrotfish is gone.
        command.args(["-i", "-w", &std::process::id().to_string()]);
        Awake { _caffeinate: crate::engines::Running::start(&mut command).ok() }
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    #[allow(clippy::new_without_default)]
    pub fn new() -> Awake {
        Awake {}
    }
}

#[cfg(windows)]
impl Drop for Awake {
    fn drop(&mut self) {
        use windows_sys::Win32::System::Power::{ES_CONTINUOUS, SetThreadExecutionState};
        unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
    }
}
