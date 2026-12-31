//! Starts the programs that do the heavy work, and makes sure none stays behind.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use serde::{Deserialize, Serialize};

use crate::Result;

/// The folder with `listen`, `llama-server`, `ffmpeg` and `ffprobe`, and the model that finds speech.
#[derive(Debug, Clone)]
pub struct Engines {
    pub folder: PathBuf,
}

impl Engines {
    pub fn path(&self, name: &str) -> PathBuf {
        self.folder.join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
    }

    pub fn speech_model(&self) -> PathBuf {
        self.folder.join("silero.bin")
    }

    pub fn command(&self, name: &str) -> Command {
        let mut command = Command::new(self.path(name));
        command.current_dir(&self.folder).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        quiet(&mut command);
        // The programs for a Mac's graphics are compiled for macOS 13, which doesn't know this kind
        // of number. Without this, ggml would ask for them on newer Macs, and stop.
        #[cfg(target_os = "macos")]
        command.env("GGML_METAL_BF16_DISABLE", "1");
        command
    }
}

/// Without a black window for every program.
fn quiet(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
        command.creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS);
    }
    #[cfg(not(windows))]
    let _ = command;
}

/// A program that ends when this is dropped, or when Parrotfish itself is gone.
pub struct Running(pub Child);

impl Running {
    pub fn start(command: &mut Command) -> Result<Running> {
        let name =
            Path::new(command.get_program()).file_stem().unwrap_or(OsStr::new("?")).to_string_lossy().into_owned();
        let child = command.spawn().map_err(|e| format!("{name} could not start: {e}"))?;
        #[cfg(windows)]
        tie(&child);
        Ok(Running(child))
    }

    pub fn end(&mut self) {
        // Closing this is what ends a program that is guarded, see `guarded` in translate.rs.
        drop(self.0.stdin.take());
        let _ = self.0.kill();
        let _ = self.0.wait();
    }

    pub fn ended(&mut self) -> bool {
        !matches!(self.0.try_wait(), Ok(None))
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.end();
    }
}

/// Windows ends everything in a job when its last handle closes, and ours closes with us.
#[cfg(windows)]
fn tie(child: &Child) {
    use std::os::windows::io::AsRawHandle;
    use std::sync::OnceLock;
    use windows_sys::Win32::System::JobObjects::*;

    static JOB: OnceLock<usize> = OnceLock::new();
    let job = *JOB.get_or_init(|| unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        );
        job as usize
    });
    unsafe { AssignProcessToJobObject(job as _, child.as_raw_handle() as _) };
}

/// A graphics card, as the engines see it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Card {
    pub id: usize,
    /// What the engines call it, such as Vulkan0.
    pub key: String,
    pub name: String,
    /// It uses the memory of the computer, like the graphics inside a processor or a Mac.
    pub shared: bool,
    pub total: u64,
    pub free: u64,
}

impl Engines {
    /// The best graphics card, or none.
    pub fn card(&self) -> Option<Card> {
        #[derive(Deserialize)]
        struct Answer {
            devices: Vec<Card>,
        }
        let out = self.command("listen").arg("devices").output().ok()?;
        let line = String::from_utf8_lossy(&out.stdout).lines().last()?.to_string();
        let answer: Answer = serde_json::from_str(&line).ok()?;
        answer.devices.into_iter().max_by_key(|c| (!c.shared, c.total))
    }
}
