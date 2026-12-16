//! Cooperative work limit. One guard covers the whole native request,
//! including generation of all requested outputs before the commit.
use crate::{Result, err};
use std::cell::Cell;
#[cfg(not(target_arch = "wasm32"))]
use std::time::{Duration, Instant};
thread_local! {
    static LEFT:Cell<u64>=const{Cell::new(u64::MAX)};
    #[cfg(not(target_arch="wasm32"))]static UNTIL:Cell<Option<Instant>>=const{Cell::new(None)};
}
pub struct Guard {
    prev: u64,
    #[cfg(not(target_arch = "wasm32"))]
    old: Option<Instant>,
}
impl Guard {
    pub fn request() -> Self {
        Self {
            prev: LEFT.replace(40_000_000),
            #[cfg(not(target_arch = "wasm32"))]
            old: UNTIL.replace(Some(Instant::now() + Duration::from_secs(30))),
        }
    }
}
impl Drop for Guard {
    fn drop(&mut self) {
        LEFT.set(self.prev);
        #[cfg(not(target_arch = "wasm32"))]
        UNTIL.set(self.old)
    }
}
pub fn spend(work: usize) -> Result<()> {
    #[cfg(not(target_arch = "wasm32"))]
    if UNTIL.get().is_some_and(|end| Instant::now() >= end) {
        return err("TIMEOUT", "Лимит вычислений 30 с");
    }
    let Some(left) = LEFT.get().checked_sub(work as u64) else {
        return err(
            "LIMIT",
            "Превышен бюджет операций. Упростите виды или разделите проект",
        );
    };
    LEFT.set(left);
    Ok(())
}
