//! Limite du nombre d'encodages simultanés dans un même processus (TUI).

use crate::{CoreError, Ctx};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

/// 0 = sans limite.
static LIMIT: AtomicUsize = AtomicUsize::new(0);
static RUNNING: Mutex<usize> = Mutex::new(0);
static FREED: Condvar = Condvar::new();

/// Nombre maximal d'encodages simultanés (0 = sans limite).
pub fn set_parallel_encodes(n: u32) {
    LIMIT.store(n as usize, Ordering::Relaxed);
    FREED.notify_all();
}

/// Place d'encodage, rendue à la destruction.
#[derive(Debug)]
pub struct EncodeSlot(());

impl Drop for EncodeSlot {
    fn drop(&mut self) {
        let mut n = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
        *n = n.saturating_sub(1);
        FREED.notify_all();
    }
}

impl Ctx<'_> {
    /// Attend une place d'encodage ; annulable.
    pub fn encode_slot(&self) -> Result<EncodeSlot, CoreError> {
        let mut announced = false;
        let mut n = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            let limit = LIMIT.load(Ordering::Relaxed);
            if limit == 0 || *n < limit {
                *n += 1;
                return Ok(EncodeSlot(()));
            }
            if !announced {
                self.progress(
                    0,
                    0,
                    format!("en attente : {limit} encodage(s) déjà en cours"),
                );
                announced = true;
            }
            n = FREED
                .wait_timeout(n, Duration::from_millis(200))
                .unwrap_or_else(|e| e.into_inner())
                .0;
            if self.cancel.is_cancelled() {
                return Err(CoreError::Cancelled);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CancelToken, ProgressEvent, ProgressSink};

    struct Null;
    impl ProgressSink for Null {
        fn update(&self, _: ProgressEvent) {}
    }

    #[test]
    fn limits_and_cancels() {
        set_parallel_encodes(1);
        let cancel = CancelToken::new();
        let ctx = Ctx {
            sink: &Null,
            cancel: &cancel,
        };
        let first = ctx.encode_slot().unwrap();
        let waiter = std::thread::spawn(|| {
            let cancel = CancelToken::new();
            let ctx = Ctx {
                sink: &Null,
                cancel: &cancel,
            };
            ctx.encode_slot().map(|_| ())
        });
        std::thread::sleep(Duration::from_millis(100));
        assert!(!waiter.is_finished(), "la 2e attend");
        drop(first);
        waiter.join().unwrap().unwrap();

        let _held = ctx.encode_slot().unwrap();
        let c2 = CancelToken::new();
        c2.cancel();
        let ctx2 = Ctx {
            sink: &Null,
            cancel: &c2,
        };
        assert!(matches!(ctx2.encode_slot(), Err(CoreError::Cancelled)));
        set_parallel_encodes(0);
    }
}
