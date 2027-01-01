//! What the check of the library leaves, kept in the memory of a process that checks a program many times. The check of a
//! program goes on from there when its library is the same, and the result is that of a whole check: it is the same walk,
//! stopped after the library and gone on with.

use std::collections::BTreeSet;
use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use crate::binder::Checker;
use crate::ir::Program;
use crate::modules::ModuleInfo;

/// What the last check left once the modules of the library were checked.
#[derive(Default)]
pub struct Library {
    kept: Mutex<Option<State>>,
    uses: AtomicUsize,
}

/// What the strict rules said of the modules of a library.
#[derive(Debug)]
pub(crate) struct Ruled {
    /// Which modules of the program are those of the library, and the one of the declarations of the environment.
    is_in: Vec<bool>,
    /// The classes of the library that those of the last program where it broke no rule extend: some rules ask whether a
    /// class has any that extends it, and nothing else of the modules that the library does not import.
    right_with: Mutex<Option<BTreeSet<usize>>>,
}

impl Ruled {
    /// Whether the file `file` is of the library.
    pub(crate) fn has(&self, file: usize) -> bool {
        self.is_in.get(file).is_some_and(|is_in| *is_in)
    }

    /// Whether the library breaks no rule in `program`, as far as it is known.
    pub(crate) fn is_right_in(&self, program: &Program) -> bool {
        let right_with = self.right_with.lock().unwrap_or_else(PoisonError::into_inner);
        right_with.as_ref().is_some_and(|classes| *classes == self.extended(program))
    }

    /// Notes that the library breaks no rule in `program`.
    pub(crate) fn set_right_in(&self, program: &Program) {
        *self.right_with.lock().unwrap_or_else(PoisonError::into_inner) = Some(self.extended(program));
    }

    /// The classes of the library that other classes of `program` extend.
    fn extended(&self, program: &Program) -> BTreeSet<usize> {
        let own = program.classes.iter().filter(|class| !self.has(class.file));
        own.filter_map(|class| class.base).filter(|base| self.has(program.classes[*base].file)).collect()
    }
}

struct State {
    checker: Checker,
    /// The modules of the library, in the groups and the order that they were checked in.
    groups: Vec<Vec<usize>>,
    ruled: Arc<Ruled>,
}

impl fmt::Debug for Library {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Library").finish_non_exhaustive()
    }
}

impl Library {
    /// How many checks have gone on from what another one left.
    #[must_use]
    pub fn uses(&self) -> usize {
        self.uses.load(Ordering::Relaxed)
    }

    /// Leaves `checker`, which has checked nothing yet, as it is after the modules of `groups`. Nothing, and `checker` as
    /// it was, when what is kept is of other modules.
    pub(crate) fn leaves(&self, checker: &mut Checker, groups: &[Vec<usize>]) -> Option<Arc<Ruled>> {
        let kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let state = kept.as_ref().filter(|state| state.is_of(checker, groups))?;
        let new = std::mem::replace(checker, state.checker.clone());
        checker.links = new.links;
        for ((module, new), is_in) in checker.modules.iter_mut().zip(new.modules).zip(&state.ruled.is_in) {
            if !is_in {
                *module = new;
            }
        }
        self.uses.fetch_add(1, Ordering::Relaxed);
        Some(Arc::clone(&state.ruled))
    }

    /// Keeps `checker`, which has checked the modules of `groups` and no other one.
    pub(crate) fn keep(&self, checker: &mut Checker, groups: Vec<Vec<usize>>) -> Option<Arc<Ruled>> {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        // The one that was there goes first, so there are never two.
        *kept = None;
        let mut is_in = vec![false; checker.modules.len()];
        groups.iter().flatten().chain(&checker.declared.environment).for_each(|index| is_in[*index] = true);
        let is_untouched = |(module, is_in): (&ModuleInfo, &bool)| *is_in || is_new(module);
        if checker.links.reports_missing() || !checker.modules.iter().zip(&is_in).all(is_untouched) {
            return None;
        }
        checker.types.freeze();
        let ruled = Arc::new(Ruled { is_in, right_with: Mutex::default() });
        *kept = Some(State { checker: checker.clone(), groups, ruled: Arc::clone(&ruled) });
        Some(ruled)
    }
}

impl State {
    /// Whether the check of the modules of `groups` from `checker` would leave this state. What a check of the library may
    /// look at is the text and the links of its modules, the declarations of the environment and the names of all the
    /// modules.
    fn is_of(&self, checker: &Checker, groups: &[Vec<usize>]) -> bool {
        let (old, new) = (&self.checker, checker);
        let has_same = |(index, is_in): (usize, &bool)| {
            let (before, now) = (&old.modules[index], &new.modules[index]);
            let is_same_text = || before.text == now.text && old.links.of_file(index) == new.links.of_file(index);
            before.name == now.name && (!is_in || is_same_text())
        };
        self.groups == groups
            && !new.links.reports_missing()
            && old.modules.len() == new.modules.len()
            && old.declared.errors == new.declared.errors
            && old.declared.environment == new.declared.environment
            && self.ruled.is_in.iter().enumerate().all(has_same)
    }
}

/// Whether nothing has been hoisted or bound in `module`.
fn is_new(module: &ModuleInfo) -> bool {
    let ModuleInfo { scope, exports, star, type_star, imports, needed, namespaces, local_names, .. } = module;
    let has_exports = !(exports.is_empty() && star.is_empty() && type_star.is_empty() && namespaces.is_empty());
    scope.is_none() && !has_exports && imports.is_empty() && needed.is_empty() && local_names.is_empty()
}
