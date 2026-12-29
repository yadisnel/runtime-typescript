//! The versions chosen so far and what follows from them, in the order in which it was found.

use std::collections::BTreeMap;

use crate::incompatibility::{Incompatibility, PackageId, Term};
use crate::range::Range;
use crate::version::Version;

/// Something found of a package.
#[derive(Clone, Debug)]
struct Assignment {
    package: PackageId,
    term: Term,
    /// How many versions had been chosen, this one included.
    level: usize,
    /// The incompatibility it follows from; none for a version that was chosen.
    cause: Option<usize>,
}

/// What is known of the terms of an incompatibility.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Relation {
    /// All hold.
    Satisfied,
    /// All hold but that of a package, of which nothing is known for sure.
    Almost(PackageId),
    /// One cannot hold, or several are not known.
    Undecided,
}

/// The assignment that makes an incompatibility hold.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Satisfier {
    pub(crate) package: PackageId,
    pub(crate) level: usize,
    pub(crate) cause: Option<usize>,
    /// The level at which the rest of the incompatibility held already.
    pub(crate) previous: usize,
}

/// The solution as far as it is known.
#[derive(Debug, Default)]
pub(crate) struct Partial {
    assignments: Vec<Assignment>,
    /// What all the assignments of a package say together.
    terms: BTreeMap<PackageId, Term>,
    chosen: BTreeMap<PackageId, Version>,
}

impl Partial {
    fn push(&mut self, assignment: Assignment) {
        let known = self.terms.get(&assignment.package).cloned().unwrap_or_else(Term::anything);
        self.terms.insert(assignment.package, known.and(&assignment.term));
        self.assignments.push(assignment);
    }

    /// Chooses a version.
    pub(crate) fn decide(&mut self, package: PackageId, version: Version) {
        let term = Term::In(Range::exactly(&version));
        self.chosen.insert(package, version);
        self.push(Assignment { package, term, level: self.chosen.len(), cause: None });
    }

    /// Adds what follows from an incompatibility.
    pub(crate) fn derive(&mut self, package: PackageId, term: Term, cause: usize) {
        self.push(Assignment { package, term, level: self.chosen.len(), cause: Some(cause) });
    }

    /// The versions chosen.
    pub(crate) fn decisions(&self) -> impl Iterator<Item = (PackageId, &Version)> {
        self.chosen.iter().map(|(package, version)| (*package, version))
    }

    /// The packages that are needed and have no version yet, with those they may have.
    pub(crate) fn undecided(&self) -> Vec<(PackageId, Range)> {
        let open = self.terms.iter().filter(|(package, _)| !self.chosen.contains_key(package));
        open.filter_map(|(package, term)| match term {
            Term::In(range) => Some((*package, range.clone())),
            Term::Out(_) => None,
        })
        .collect()
    }

    /// Whether a term holds.
    pub(crate) fn satisfies(&self, package: PackageId, term: &Term) -> bool {
        self.terms.get(&package).is_some_and(|known| known.implies(term))
    }

    /// What is known of an incompatibility.
    pub(crate) fn relation(&self, incompatibility: &Incompatibility) -> Relation {
        let mut open = None;
        for (package, term) in &incompatibility.terms {
            if self.satisfies(*package, term) {
                continue;
            }
            let is_impossible = self.terms.get(package).is_some_and(|known| known.and(term).is_impossible());
            if is_impossible || open.is_some() {
                return Relation::Undecided;
            }
            open = Some(*package);
        }
        open.map_or(Relation::Satisfied, Relation::Almost)
    }

    /// The first assignment with which a term holds, when `known` is known before all of them.
    fn first(&self, package: PackageId, term: &Term, known: Term) -> Option<usize> {
        let mut known = known;
        for (place, assignment) in self.assignments.iter().enumerate().filter(|(_, a)| a.package == package) {
            known = known.and(&assignment.term);
            if known.implies(term) {
                return Some(place);
            }
        }
        None
    }

    /// The first assignment with which an incompatibility that holds does so.
    pub(crate) fn satisfier(&self, incompatibility: &Incompatibility) -> Satisfier {
        let places: BTreeMap<PackageId, usize> = incompatibility
            .terms
            .iter()
            .filter_map(|(package, term)| Some((*package, self.first(*package, term, Term::anything())?)))
            .collect();
        let last = places.values().copied().max().unwrap_or(0);
        let Assignment { package, term, level, cause } = &self.assignments[last];
        // What held before it: the other terms, and what it needed of its own package.
        let others = places.iter().filter(|(id, _)| *id != package).map(|(_, place)| *place);
        let wanted = &incompatibility.terms[package];
        let own = if term.implies(wanted) { None } else { self.first(*package, wanted, term.clone()) };
        let previous = others.chain(own).map(|place| self.assignments[place].level).max().unwrap_or(1);
        Satisfier { package: *package, level: *level, cause: *cause, previous }
    }

    /// Forgets what came after a level.
    pub(crate) fn back_to(&mut self, level: usize) {
        let mut kept = std::mem::take(&mut self.assignments);
        kept.retain(|assignment| assignment.level <= level);
        let chosen = std::mem::take(&mut self.chosen);
        self.terms.clear();
        for assignment in kept {
            if let Some(version) = chosen.get(&assignment.package).filter(|_| assignment.cause.is_none()) {
                self.chosen.insert(assignment.package, version.clone());
            }
            self.push(assignment);
        }
    }
}
