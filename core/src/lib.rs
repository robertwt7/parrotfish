//! Everything Parrotfish does, without a window.

pub mod awake;
pub mod cues;
pub mod engines;
pub mod languages;
pub mod listen;
pub mod media;
pub mod models;
pub mod srt;
pub mod store;
pub mod text;
pub mod translate;
pub mod voice;
pub mod work;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// What went wrong, in words for the person at the computer.
pub type Result<T> = std::result::Result<T, String>;

/// What is returned when somebody pressed Stop. It isn't shown as an error.
pub const STOPPED: &str = "stopped";

/// Lets one thread tell another to stop.
#[derive(Clone, Default)]
pub struct Stop(Arc<AtomicBool>);

impl Stop {
    pub fn now(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
    pub fn asked(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
    pub fn check(&self) -> Result<()> {
        if self.asked() { Err(STOPPED.into()) } else { Ok(()) }
    }
}
