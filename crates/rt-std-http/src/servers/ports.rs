//! What the cores agree on: the port that the system chose for a server, which is the same for all of them. Each core
//! starts the same servers in the same order, so the number of a server is its name.

use std::collections::BTreeMap;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// The ports, by the numbers of the servers.
#[derive(Debug, Default)]
pub(crate) struct Ports {
    known: Mutex<BTreeMap<i64, u16>>,
    has_changed: Condvar,
}

impl Ports {
    pub(crate) const fn new() -> Self {
        Self { known: Mutex::new(BTreeMap::new()), has_changed: Condvar::new() }
    }

    fn known(&self) -> MutexGuard<'_, BTreeMap<i64, u16>> {
        // The map is whole after any panic: nothing between its changes can fail.
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The port of the server `number`, once some core has it, or nothing after `limit`.
    pub(crate) fn wait(&self, number: i64, limit: Duration) -> Option<u16> {
        let waited = self.has_changed.wait_timeout_while(self.known(), limit, |known| !known.contains_key(&number));
        waited.unwrap_or_else(PoisonError::into_inner).0.get(&number).copied()
    }

    /// Says that a core has the server `number` at `port`. Gives the port of the first core that said one.
    pub(crate) fn agree(&self, number: i64, port: u16) -> u16 {
        let agreed = *self.known().entry(number).or_insert(port);
        self.has_changed.notify_all();
        agreed
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::thread;
    use std::time::Duration;

    use super::Ports;

    #[test]
    fn the_cores_take_the_port_of_the_first_one() {
        let ports = Arc::new(Ports::new());
        let other = Arc::clone(&ports);
        let waits = thread::spawn(move || other.wait(1, Duration::from_mins(1)));
        assert_eq!(ports.agree(1, 4000), 4000);
        assert_eq!(waits.join().expect("a core"), Some(4000));
        assert_eq!(ports.agree(1, 5000), 4000, "a core that did not wait takes the same");
        assert_eq!(ports.agree(2, 5000), 5000, "each server has its own");
    }

    #[test]
    fn a_core_does_not_wait_for_ever() {
        assert_eq!(Ports::new().wait(1, Duration::from_millis(1)), None);
    }
}
