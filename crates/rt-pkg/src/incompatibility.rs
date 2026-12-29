//! What cannot hold at once in the choice of the versions, and where it comes from.

use std::collections::BTreeMap;

use crate::range::Range;

/// A package, by its number in the solver.
pub(crate) type PackageId = usize;

/// What is said of the version of a package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Term {
    /// The package is chosen, with a version of the set.
    In(Range),
    /// The package is not chosen, or its version is not of the set.
    Out(Range),
}

impl Term {
    /// The opposite.
    pub(crate) fn not(&self) -> Self {
        match self {
            Self::In(range) => Self::Out(range.clone()),
            Self::Out(range) => Self::In(range.clone()),
        }
    }

    /// Both at once.
    pub(crate) fn and(&self, other: &Self) -> Self {
        match (self, other) {
            (Self::In(a), Self::In(b)) => Self::In(a.and(b)),
            (Self::In(a), Self::Out(b)) | (Self::Out(b), Self::In(a)) => Self::In(a.and(&b.not())),
            (Self::Out(a), Self::Out(b)) => Self::Out(a.or(b)),
        }
    }

    /// Either of the two.
    fn or(&self, other: &Self) -> Self {
        self.not().and(&other.not()).not()
    }

    /// What says nothing: it holds whatever is chosen.
    pub(crate) fn anything() -> Self {
        Self::Out(Range::default())
    }

    /// Whether it cannot hold.
    pub(crate) fn is_impossible(&self) -> bool {
        matches!(self, Self::In(range) if range.is_empty())
    }

    /// Whether `other` holds always that this one does.
    pub(crate) fn implies(&self, other: &Self) -> bool {
        self.and(other) == *self
    }
}

/// What an incompatibility that comes from no other says.
#[derive(Clone, Debug)]
pub(crate) enum Leaf {
    /// A package needs another.
    Need {
        /// The one that needs it.
        from: PackageId,
        /// The one it needs.
        to: PackageId,
        /// The requirement, as it is written.
        text: String,
    },
    /// No version of the package is in the set.
    NoVersion {
        /// The package.
        package: PackageId,
    },
}

/// Where an incompatibility comes from.
#[derive(Clone, Debug)]
pub(crate) enum Cause {
    /// From the packages.
    Leaf(Leaf),
    /// From two others.
    Both(usize, usize),
}

/// Terms that cannot hold at once.
#[derive(Clone, Debug)]
pub(crate) struct Incompatibility {
    pub(crate) terms: BTreeMap<PackageId, Term>,
    pub(crate) cause: Cause,
}

impl Incompatibility {
    /// The terms that follow from this one and `other`, whatever is said of `package`.
    pub(crate) fn with(&self, other: &Self, package: PackageId) -> BTreeMap<PackageId, Term> {
        let mut terms = self.terms.clone();
        for (id, term) in &other.terms {
            let joined = match terms.get(id) {
                Some(mine) if *id == package => mine.or(term),
                Some(mine) => mine.and(term),
                None if *id == package => Term::anything(),
                None => term.clone(),
            };
            terms.insert(*id, joined);
        }
        terms.retain(|_, term| *term != Term::anything());
        terms
    }
}
