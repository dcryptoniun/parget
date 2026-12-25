//! RAII crash-safety guard ensuring the stock Windows taskbar is always restored.

use crate::types::WinBridgeResult;
use std::sync::Once;
use std::sync::atomic::{AtomicBool, Ordering};

static TASKBAR_HIDDEN: AtomicBool = AtomicBool::new(false);
static PANIC_HOOK_ONCE: Once = Once::new();

/// Returns `true` if Parget currently considers the stock taskbar hidden.
#[must_use]
pub fn is_taskbar_hidden() -> bool {
    TASKBAR_HIDDEN.load(Ordering::SeqCst)
}

/// RAII guard that automatically restores `Shell_TrayWnd` / `Shell_SecondaryTrayWnd`
/// when dropped (normal exit, error unwind, or panic).
pub struct TaskbarGuard {
    restore_fn: fn() -> WinBridgeResult<()>,
    active: bool,
}

impl std::fmt::Debug for TaskbarGuard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TaskbarGuard")
            .field("active", &self.active)
            .finish()
    }
}

impl TaskbarGuard {
    /// Marks the taskbar as hidden and returns an active drop guard.
    #[must_use]
    pub fn engage(restore_fn: fn() -> WinBridgeResult<()>) -> Self {
        TASKBAR_HIDDEN.store(true, Ordering::SeqCst);
        Self {
            restore_fn,
            active: true,
        }
    }

    /// Restores the stock taskbar immediately and disarms the drop guard.
    pub fn restore_now(mut self) -> WinBridgeResult<()> {
        if self.active {
            self.active = false;
            TASKBAR_HIDDEN.store(false, Ordering::SeqCst);
            (self.restore_fn)()?;
        }
        Ok(())
    }
}

impl Drop for TaskbarGuard {
    fn drop(&mut self) {
        if self.active {
            self.active = false;
            TASKBAR_HIDDEN.store(false, Ordering::SeqCst);
            if let Err(err) = (self.restore_fn)() {
                tracing::error!(error = %err, "failed to restore stock taskbar during TaskbarGuard drop");
            }
        }
    }
}

/// Installs a process-wide panic hook that invokes `restore_fn` if the taskbar is hidden.
///
/// Safe to call multiple times; the hook is chained once.
pub fn install_panic_restore_hook(restore_fn: fn() -> WinBridgeResult<()>) {
    PANIC_HOOK_ONCE.call_once(move || {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if TASKBAR_HIDDEN.swap(false, Ordering::SeqCst) {
                let _ = restore_fn();
            }
            prev(info);
        }));
    });
}
