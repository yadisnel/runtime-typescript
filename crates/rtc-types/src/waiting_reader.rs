//! The types that wait where they are written, for the passes after the checker (007 FR-001). A generic body with one
//! gives it type arguments only when it is instantiated, and what it stands for then is read again in the text of the
//! program, so the types keep the checker that can read it.

use std::fmt;
use std::sync::Arc;

use crate::binder::Checker;
use crate::intern::{Interner, TypeId, well_known};

/// The checker of a program, without its types.
#[derive(Clone)]
pub(crate) struct Reader(Arc<Checker>);

impl fmt::Debug for Reader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Reader")
    }
}

impl Reader {
    /// What reads the types of `checker` that wait; nothing for a program without them.
    pub(crate) fn of(mut checker: Checker) -> Option<Self> {
        if !checker.has_waiting_places() {
            return None;
        }
        // Linking gives other names to types that it compared.
        checker.relations.forget();
        // A module keeps its scope while another one is read, and the current one needs a scope to keep.
        checker.enter_module(checker.file);
        Some(Self(Arc::new(checker)))
    }
}

impl Interner {
    /// What the type that waits under `name` stands for with the types `args` of its names, which are known.
    pub(crate) fn read_place(&mut self, name: &str, args: &[TypeId]) -> Option<TypeId> {
        let mut reader = self.reader.take()?;
        // A copy of these types gives other types the same ids, so it needs a checker of its own.
        let checker = Arc::make_mut(&mut reader.0);
        std::mem::swap(&mut checker.types, self);
        let ty = checker.read_again(name, args);
        std::mem::swap(&mut checker.types, self);
        self.reader = Some(reader);
        (ty != well_known::ERROR).then_some(ty)
    }
}
