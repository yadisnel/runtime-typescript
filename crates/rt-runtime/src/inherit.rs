//! The listening descriptors a process inherits (from a predecessor's handover or from socket activation) and the ones
//! it would hand over. Inherited descriptors wait here, by listener name and in the order they
//! arrived, until [`listen`](crate::listen) on core `k` takes the `k`-th one; the last core closes the ones no core
//! took. Each listener a core opens is registered here with a duplicate of its descriptor, for a successor.

use std::collections::{BTreeMap, HashMap};
use std::os::fd::{AsFd, OwnedFd};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use crate::handover::Entry;

/// The inherited descriptors of one listener, by the core that will take them.
struct Waiting {
    address: std::net::SocketAddr,
    fds: Vec<Option<OwnedFd>>,
}

static POOL: Mutex<Option<HashMap<String, Waiting>>> = Mutex::new(None);
/// The listeners of this process, by a number that [`register`] gives.
static REGISTERED: Mutex<BTreeMap<u64, (Entry, OwnedFd)>> = Mutex::new(BTreeMap::new());

/// Adds inherited descriptors, each with its listener's name and address, in the order they arrived.
pub(crate) fn offer(descriptors: Vec<(Entry, OwnedFd)>) {
    let mut pool = POOL.lock().unwrap_or_else(PoisonError::into_inner);
    let pool = pool.get_or_insert_with(HashMap::new);
    for (entry, fd) in descriptors {
        pool.entry(entry.name)
            .or_insert_with(|| Waiting { address: entry.address, fds: Vec::new() })
            .fds
            .push(Some(fd));
    }
}

/// The descriptor of listener `name` for core `core`, if one was inherited for it, with the address it was inherited on.
pub(crate) fn take(name: &str, core: u32) -> Option<(std::net::SocketAddr, OwnedFd)> {
    let mut pool = POOL.lock().unwrap_or_else(PoisonError::into_inner);
    let waiting = pool.as_mut()?.get_mut(name)?;
    let fd = waiting.fds.get_mut(core as usize)?.take()?;
    Some((waiting.address, fd))
}

/// Closes the descriptors of listener `name` that no core took, so that no socket of its group waits for connections
/// nobody accepts; returns how many it closed.
pub(crate) fn close_rest(name: &str) -> usize {
    let mut pool = POOL.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(waiting) = pool.as_mut().and_then(|p| p.remove(name)) else {
        return 0;
    };
    waiting.fds.into_iter().flatten().count()
}

/// Closes every descriptor that no core took, also those of the listeners that this process does not open.
pub(crate) fn close_all() {
    POOL.lock().unwrap_or_else(PoisonError::into_inner).take();
}

/// Registers a listener of this process for a successor, with a duplicate of its descriptor. Gives the number with which
/// [`forget`] takes it away.
///
/// # Errors
///
/// The error of duplicating the descriptor.
pub(crate) fn register(entry: Entry, fd: impl AsFd) -> std::io::Result<u64> {
    // No other listener has it later, so closing one twice never takes away another.
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let duplicate = fd.as_fd().try_clone_to_owned()?;
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    REGISTERED.lock().unwrap_or_else(PoisonError::into_inner).insert(number, (entry, duplicate));
    Ok(number)
}

/// Takes away a listener that the program closed: its socket would go on in the kernel, and to a successor.
pub(crate) fn forget(number: u64) {
    REGISTERED.lock().unwrap_or_else(PoisonError::into_inner).remove(&number);
}

/// The registered listeners, each with a new duplicate of its descriptor, in the order the cores opened them.
///
/// # Errors
///
/// The error of duplicating a descriptor.
pub(crate) fn registered() -> std::io::Result<Vec<(Entry, OwnedFd)>> {
    let registered = REGISTERED.lock().unwrap_or_else(PoisonError::into_inner);
    registered.values().map(|(entry, fd)| Ok((entry.clone(), fd.try_clone()?))).collect()
}

#[cfg(test)]
mod tests {
    use super::{close_all, close_rest, forget, offer, register, registered, take};
    use crate::handover::Entry;
    use std::os::fd::{AsRawFd, OwnedFd};

    fn fd() -> OwnedFd {
        OwnedFd::from(std::fs::File::open("/dev/null").expect("/dev/null"))
    }

    fn entry(name: &str) -> Entry {
        Entry { name: name.into(), address: "127.0.0.1:8080".parse().expect("address") }
    }

    #[test]
    fn each_core_takes_its_descriptor_and_the_rest_are_closed() {
        offer(vec![(entry("pool-http"), fd()), (entry("pool-http"), fd()), (entry("pool-http"), fd())]);
        assert!(take("pool-http", 0).is_some());
        assert!(take("pool-http", 0).is_none(), "a descriptor is taken once");
        assert!(take("pool-http", 1).is_some());
        assert!(take("pool-http", 7).is_none(), "no descriptor for a core past the inherited ones");
        assert!(take("pool-admin", 0).is_none(), "no listener of that name");
        assert_eq!(close_rest("pool-http"), 1);
        assert_eq!(close_rest("pool-http"), 0);
        assert!(take("pool-http", 2).is_none());
        offer(vec![(entry("pool-old"), fd())]);
        close_all();
        assert!(take("pool-old", 0).is_none(), "the listeners that nobody opens are closed");
    }

    #[test]
    fn registered_listeners_come_back_as_new_duplicates() {
        let original = fd();
        register(entry("registry-http"), &original).expect("register");
        let first = registered().expect("registered");
        let second = registered().expect("registered");
        let mine: Vec<_> = first.iter().filter(|(e, _)| e.name == "registry-http").collect();
        assert_eq!(mine.len(), 1);
        let theirs: Vec<_> = second.iter().filter(|(e, _)| e.name == "registry-http").collect();
        assert_ne!(mine[0].1.as_raw_fd(), theirs[0].1.as_raw_fd());
        assert_ne!(mine[0].1.as_raw_fd(), original.as_raw_fd());
    }

    #[test]
    fn a_listener_that_is_closed_goes_to_nobody() {
        let number = register(entry("registry-closed"), fd()).expect("register");
        let has_it = || registered().expect("registered").iter().any(|(e, _)| e.name == "registry-closed");
        assert!(has_it());
        forget(number);
        assert!(!has_it());
        assert_ne!(register(entry("registry-other"), fd()).expect("register"), number, "it may be closed again");
    }
}
