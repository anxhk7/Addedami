//! Only waiting work is cancellable. Decoding and network I/O run outside the lock.
use super::Ticket;
use std::sync::{Arc, Condvar, Mutex};

pub(super) struct Queue<T> {
    state: Arc<State<T>>,
    capacity: usize,
}

struct State<T> {
    waiting: Mutex<Option<Vec<(Ticket, T)>>>,
    ready: Condvar,
}

impl<T: Send + 'static> Queue<T> {
    pub fn new(capacity: usize) -> Self {
        Self {
            state: Arc::new(State {
                waiting: Mutex::new(Some(Vec::with_capacity(capacity))),
                ready: Condvar::new(),
            }),
            capacity,
        }
    }

    pub fn worker(&self) -> impl Iterator<Item = (Ticket, T)> + Send + 'static {
        let state = self.state.clone();
        std::iter::from_fn(move || {
            let waiting = state.waiting.lock().unwrap();
            let mut waiting = state
                .ready
                .wait_while(waiting, |jobs| jobs.as_ref().is_some_and(Vec::is_empty))
                .unwrap();
            waiting.as_mut().map(|jobs| jobs.remove(0))
        })
    }

    pub fn push(&self, ticket: Ticket, make: impl FnOnce() -> T) -> bool {
        let mut waiting = self.state.waiting.lock().unwrap();
        let jobs = waiting.as_mut().unwrap();
        if jobs.len() == self.capacity {
            return false;
        }
        jobs.push((ticket, make()));
        self.state.ready.notify_one();
        true
    }

    pub fn prune(&self, mut keep: impl FnMut(Ticket) -> bool, mut cancel: impl FnMut(Ticket, T)) {
        let mut waiting = self.state.waiting.lock().unwrap();
        let jobs = waiting.as_mut().unwrap();
        for (ticket, job) in jobs.extract_if(.., |(ticket, _)| !keep(*ticket)) {
            cancel(ticket, job);
        }
    }
}

impl<T> Drop for Queue<T> {
    fn drop(&mut self) {
        *self.state.waiting.lock().unwrap() = None;
        self.state.ready.notify_all();
    }
}
