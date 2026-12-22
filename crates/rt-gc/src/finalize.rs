//! Finalizers (FR-011): functions that release the native resource of an object when a collection finds the object
//! dead. The object and what it points to stay in memory until its finalizer ran; the next collection frees them.

use std::ptr::NonNull;

use crate::mark::Marker;
use crate::object::header;
use crate::space::Space;

/// Releases what a dead object holds.
pub type Finalizer = fn(NonNull<u8>);

/// The finalizers of a core.
#[derive(Debug, Default)]
pub(crate) struct Finalizers {
    waiting: Vec<(NonNull<u8>, Finalizer)>,
    /// Those of dead objects, to run, last first.
    ready: Vec<(NonNull<u8>, Finalizer)>,
    /// Whether they are running: a finalizer that collects does not run the others inside itself.
    pub(crate) running: bool,
}

impl Finalizers {
    pub(crate) fn add(&mut self, object: NonNull<u8>, finalizer: Finalizer) {
        self.waiting.push((object, finalizer));
    }

    /// At the end of a mark: the finalizers of the objects it did not reach become ready, and those objects are marked
    /// so that their memory is still there when they run.
    pub(crate) fn find_dead(&mut self, marker: &mut Marker, space: &Space) {
        let all = std::mem::take(&mut self.waiting);
        // Which ones are dead is decided before any of them is marked: one may be reachable from another.
        // SAFETY: an object with a finalizer is not freed before the finalizer ran.
        let (live, dead): (Vec<_>, Vec<_>) =
            all.into_iter().partition(|(object, _)| marker.is_live(unsafe { header(*object) }));
        self.waiting = live;
        for (object, _) in &dead {
            marker.mark(space, *object);
        }
        self.ready.splice(0..0, dead.into_iter().rev());
    }

    /// The objects whose finalizers are ready and did not run.
    pub(crate) fn ready(&self) -> impl Iterator<Item = NonNull<u8>> {
        self.ready.iter().map(|(object, _)| *object)
    }

    /// The next finalizer to run, in the order they were registered.
    pub(crate) fn next(&mut self) -> Option<(NonNull<u8>, Finalizer)> {
        self.ready.pop()
    }
}
