//! Changes to app state that arrive from other threads: a network reply, a
//! sync pass, a timer. Work runs wherever the app likes; the change itself
//! runs on the UI thread, and the host draws the result.
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::{collections::VecDeque, sync::mpsc::TrySendError};

/// Maximum queued state changes. Producers must coalesce progress or retry
/// required completions off the UI thread when this limit is reached.
pub const UPDATE_QUEUE_CAPACITY: usize = 256;
const UPDATES_PER_TURN: usize = 64;

type Change<C> = Box<dyn FnOnce(&mut C) + Send>;
/// Called from any thread when the first change of a batch is queued; the
/// host then asks the application to apply them on its UI thread.
pub(crate) type Wake = Arc<dyn Fn() + Send + Sync>;

pub(crate) struct Inbox<C> {
    changes: Mutex<VecDeque<Change<C>>>,
    wake: Mutex<Option<Wake>>,
    /// A wake is outstanding: later changes join its batch.
    pending: AtomicBool,
    /// The application is gone; changes are dropped.
    closed: AtomicBool,
}

/// Sends changes to the app's state from any thread. Clone it freely and
/// move it into background work. Each change runs once, on the UI thread, in
/// the order sent, and the page is drawn after each batch.
///
/// ```rust,ignore
/// let updates = app.updater();
/// std::thread::spawn(move || {
///     let reply = fetch();
///     updates.update(move |s: &mut State| s.reply = Some(reply));
/// });
/// ```
pub struct Updater<C> {
    inbox: Arc<Inbox<C>>,
}
impl<C> Clone for Updater<C> {
    fn clone(&self) -> Self {
        Self {
            inbox: self.inbox.clone(),
        }
    }
}
impl<C> std::fmt::Debug for Updater<C> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Updater")
            .field("open", &self.is_open())
            .finish()
    }
}
impl<C> Updater<C> {
    /// Queue a change without waiting for capacity. Returns false, dropping
    /// it, when the queue is full or the app has closed. For required results,
    /// use [`Self::try_update`] to retain ownership and retry on a worker.
    pub fn update(&self, change: impl FnOnce(&mut C) + Send + 'static) -> bool {
        self.try_update(change).is_ok()
    }
    /// Nonblocking backpressure with ownership-preserving errors. A full
    /// queue returns `TrySendError::Full(change)`; shutdown returns
    /// `TrySendError::Disconnected(change)`. Never retry in a UI-thread loop.
    pub fn try_update<F>(&self, change: F) -> Result<(), TrySendError<F>>
    where
        F: FnOnce(&mut C) + Send + 'static,
    {
        match self.inbox.changes.lock() {
            Ok(mut changes) => {
                if self.inbox.closed.load(Ordering::Acquire) {
                    return Err(TrySendError::Disconnected(change));
                }
                if changes.len() >= UPDATE_QUEUE_CAPACITY {
                    return Err(TrySendError::Full(change));
                }
                changes.push_back(Box::new(change));
            }
            Err(_) => return Err(TrySendError::Disconnected(change)),
        }
        if !self.inbox.pending.swap(true, Ordering::AcqRel) {
            let wake = self.inbox.wake.lock().ok().and_then(|w| w.clone());
            if let Some(wake) = wake {
                wake();
            }
        }
        Ok(())
    }
    /// Whether the app is still running to receive changes.
    pub fn is_open(&self) -> bool {
        !self.inbox.closed.load(Ordering::Acquire)
    }
}

impl<C> Inbox<C> {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self {
            changes: Mutex::new(VecDeque::new()),
            wake: Mutex::new(None),
            pending: AtomicBool::new(false),
            closed: AtomicBool::new(false),
        })
    }
    pub(crate) fn updater(self: &Arc<Self>) -> Updater<C> {
        Updater {
            inbox: self.clone(),
        }
    }
    /// Install the host's wake. Changes queued before it are woken now.
    pub(crate) fn set_wake(&self, wake: Option<Wake>) {
        let previous = self
            .wake
            .lock()
            .ok()
            .and_then(|mut slot| std::mem::replace(&mut *slot, wake.clone()));
        drop(previous);
        let waiting = self.changes.lock().map(|c| !c.is_empty()).unwrap_or(false);
        if waiting {
            self.pending.store(true, Ordering::Release);
            if let Some(wake) = wake {
                wake();
            }
        }
    }
    /// Take a bounded FIFO batch and wake another turn if work remains.
    pub(crate) fn take(&self) -> Vec<Change<C>> {
        let (batch, remaining) = match self.changes.lock() {
            Ok(mut changes) => {
                let count = changes.len().min(UPDATES_PER_TURN);
                let batch = changes.drain(..count).collect();
                let remaining = !changes.is_empty();
                // Serialize this with enqueue so no producer loses its wake.
                self.pending.store(remaining, Ordering::Release);
                (batch, remaining)
            }
            Err(_) => return Vec::new(),
        };
        if remaining {
            let wake = self.wake.lock().ok().and_then(|w| w.clone());
            if let Some(wake) = wake {
                wake();
            }
        }
        batch
    }
    pub(crate) fn has_changes(&self) -> bool {
        self.changes.lock().map(|c| !c.is_empty()).unwrap_or(false)
    }
    pub(crate) fn close(&self) {
        self.closed.store(true, Ordering::Release);
        let wake = self.wake.lock().ok().and_then(|mut wake| wake.take());
        drop(wake);
        // Captures can own senders and arbitrary Drop hooks. Drop them after
        // releasing the queue lock, not while a reentrant sender needs it.
        let changes = self.changes.lock().map(|mut c| std::mem::take(&mut *c));
        drop(changes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shutdown_drops_captured_senders_outside_internal_locks() {
        struct ReentrantDrop(Updater<()>);
        impl Drop for ReentrantDrop {
            fn drop(&mut self) {
                assert!(self.0.inbox.changes.try_lock().is_ok());
                assert!(self.0.inbox.wake.try_lock().is_ok());
                assert!(!self.0.update(|_| {}));
            }
        }
        let inbox = Inbox::new();
        let updates = inbox.updater();
        let queued = ReentrantDrop(updates.clone());
        assert!(updates.update(move |_| drop(queued)));
        let captured = ReentrantDrop(updates.clone());
        inbox.set_wake(Some(Arc::new(move || {
            let _ = &captured;
        })));
        inbox.close();
        assert!(!inbox.has_changes());
    }

    #[test]
    fn a_full_queue_is_nonblocking_and_returns_the_change_for_retry() {
        let inbox = Inbox::new();
        let updates = inbox.updater();
        for i in 0..UPDATE_QUEUE_CAPACITY {
            assert!(updates.update(move |state: &mut Vec<usize>| state.push(i)));
        }
        let change = match updates.try_update(|s: &mut Vec<usize>| s.push(999)) {
            Err(TrySendError::Full(change)) => change,
            _ => panic!("full queue must preserve the completion"),
        };
        let wakes = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter = wakes.clone();
        inbox.set_wake(Some(Arc::new(move || {
            counter.fetch_add(1, Ordering::Relaxed);
        })));
        let mut state = Vec::new();
        for c in inbox.take() {
            c(&mut state);
        }
        assert_eq!(state, (0..UPDATES_PER_TURN).collect::<Vec<_>>());
        assert!(inbox.has_changes());
        assert!(wakes.load(Ordering::Relaxed) >= 2);
        assert!(updates.try_update(change).is_ok());
        while inbox.has_changes() {
            for c in inbox.take() {
                c(&mut state);
            }
        }
        assert_eq!(state.len(), UPDATE_QUEUE_CAPACITY + 1);
        assert_eq!(state.last(), Some(&999));
        inbox.close();
        assert!(matches!(
            updates.try_update(|_: &mut Vec<usize>| {}),
            Err(TrySendError::Disconnected(_))
        ));
        assert!(!updates.update(|_: &mut Vec<usize>| {}));
    }
}
