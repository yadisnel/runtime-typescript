//! The requests that a server gets before their body, although it does not pass its limit: those whose body goes somewhere
//! else as it comes.

use std::fmt;
use std::rc::Rc;

use crate::http1::Request;

/// Chooses among the requests, which it sees without their body.
type Choice = dyn Fn(&Request) -> bool;

/// Which requests come before their body; none by default.
#[derive(Clone, Default)]
pub struct Early(Option<Rc<Choice>>);

impl Early {
    /// The requests that `is_one` takes.
    pub fn new(is_one: impl Fn(&Request) -> bool + 'static) -> Early {
        Early(Some(Rc::new(is_one)))
    }

    /// Whether `request` is one of them.
    pub(crate) fn has(&self, request: &Request) -> bool {
        self.0.as_ref().is_some_and(|is_one| is_one(request))
    }
}

impl fmt::Debug for Early {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Early").field("is_set", &self.0.is_some()).finish()
    }
}
