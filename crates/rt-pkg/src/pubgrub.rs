//! The choice of the versions (059 FR-002): `PubGrub`, by Natalie Weizenbaum, as the documentation of Dart's pub
//! describes it. It gives a version of each package that fits every requirement, or why there is none.

use std::collections::{BTreeMap, BTreeSet};

use crate::incompatibility::{Cause, Incompatibility, Leaf, PackageId, Term};
use crate::partial::{Partial, Relation};
use crate::range::{Range, Requirement};
use crate::version::Version;

/// Where the versions and their dependencies come from.
pub trait Provider {
    /// Why a package cannot be read.
    type Error;

    /// The versions of a package, the one to try first before the others.
    ///
    /// # Errors
    ///
    /// When they cannot be read. A package that does not exist is an error too.
    fn versions(&mut self, package: &str) -> Result<Vec<Version>, Self::Error>;

    /// What a version needs.
    ///
    /// # Errors
    ///
    /// When it cannot be read.
    fn needs(&mut self, package: &str, version: &Version) -> Result<Vec<(String, Requirement)>, Self::Error>;
}

/// Why there is no solution.
#[derive(Debug)]
pub enum Failure<E> {
    /// The provider could not read a package.
    Provider(E),
    /// No choice of versions fits: the requirements that cannot be met at once.
    Conflict(Conflict),
}

/// Requirements that cannot be met at once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    /// The package without a version.
    pub package: String,
    /// Who asks for it and for which versions: the packages from the project down, without the project, and the
    /// requirement.
    pub chains: Vec<(Vec<String>, String)>,
}

/// The package that stands for the project.
const ROOT: PackageId = 0;

struct Solver<'a, P> {
    provider: &'a mut P,
    names: Vec<String>,
    ids: BTreeMap<String, PackageId>,
    versions: BTreeMap<PackageId, Vec<Version>>,
    all: Vec<Incompatibility>,
    /// The incompatibilities that name each package.
    of: Vec<Vec<usize>>,
    partial: Partial,
}

/// Chooses a version of every package that `roots` needs, by the name of the package.
///
/// # Errors
///
/// When a package cannot be read, or nothing fits.
pub fn solve<P: Provider>(
    provider: &mut P,
    roots: &[(String, Requirement)],
) -> Result<BTreeMap<String, Version>, Failure<P::Error>> {
    let mut solver = Solver {
        provider,
        names: vec![String::new()],
        ids: BTreeMap::new(),
        versions: BTreeMap::new(),
        all: Vec::new(),
        of: vec![Vec::new()],
        partial: Partial::default(),
    };
    let version = Version::new([0; 3]);
    solver.needs(ROOT, &version, roots.to_vec());
    solver.partial.decide(ROOT, version);
    let mut next = Some(ROOT);
    while let Some(package) = next {
        solver.propagate(package).map_err(Failure::Conflict)?;
        next = solver.choose().map_err(Failure::Provider)?;
    }
    let chosen = solver.partial.decisions().filter(|(package, _)| *package != ROOT);
    Ok(chosen.map(|(package, version)| (solver.names[package].clone(), version.clone())).collect())
}

impl<P: Provider> Solver<'_, P> {
    fn id(&mut self, name: &str) -> PackageId {
        if let Some(id) = self.ids.get(name) {
            return *id;
        }
        self.names.push(name.to_owned());
        self.of.push(Vec::new());
        self.ids.insert(name.to_owned(), self.names.len() - 1);
        self.names.len() - 1
    }

    fn add(&mut self, incompatibility: Incompatibility) -> usize {
        let index = self.all.len();
        for package in incompatibility.terms.keys() {
            self.of[*package].push(index);
        }
        self.all.push(incompatibility);
        index
    }

    /// Adds what a version needs, and says whether one of its requirements cannot be met with what is chosen.
    fn needs(&mut self, package: PackageId, version: &Version, needs: Vec<(String, Requirement)>) -> bool {
        let mut is_refused = false;
        for (name, requirement) in needs {
            let to = self.id(&name);
            let this = Term::In(Range::exactly(version));
            let leaf = Leaf::Need { from: package, to, text: requirement.text };
            let terms = if to == package {
                // A package that needs itself takes its own version or none.
                if requirement.range.contains(version) {
                    continue;
                }
                BTreeMap::from([(package, this)])
            } else {
                BTreeMap::from([(package, this), (to, Term::Out(requirement.range))])
            };
            is_refused |= terms.iter().all(|(id, term)| *id == package || self.partial.satisfies(*id, term));
            self.add(Incompatibility { terms, cause: Cause::Leaf(leaf) });
        }
        is_refused
    }

    /// Draws what follows from the terms of `package`, and from what that gives.
    fn propagate(&mut self, package: PackageId) -> Result<(), Conflict> {
        let mut changed = BTreeSet::from([package]);
        while let Some(package) = changed.pop_first() {
            // The newest say more than those they come from.
            for index in self.of[package].clone().into_iter().rev() {
                match self.partial.relation(&self.all[index]) {
                    Relation::Undecided => {}
                    Relation::Almost(other) => {
                        let term = self.all[index].terms[&other].not();
                        self.partial.derive(other, term, index);
                        changed.insert(other);
                    }
                    Relation::Satisfied => {
                        let index = self.resolve(index)?;
                        // After going back, one term of the cause is left to satisfy, and its opposite follows.
                        changed.clear();
                        if let Relation::Almost(other) = self.partial.relation(&self.all[index]) {
                            let term = self.all[index].terms[&other].not();
                            self.partial.derive(other, term, index);
                            changed.insert(other);
                        }
                        break;
                    }
                }
            }
        }
        Ok(())
    }

    /// Finds the cause of a conflict and goes back to before it.
    fn resolve(&mut self, mut index: usize) -> Result<usize, Conflict> {
        loop {
            let terms = &self.all[index].terms;
            if terms.is_empty() || (terms.len() == 1 && terms.contains_key(&ROOT)) {
                return Err(self.conflict(index));
            }
            let found = self.partial.satisfier(&self.all[index]);
            let Some(cause) = found.cause.filter(|_| found.previous == found.level) else {
                self.partial.back_to(found.previous);
                return Ok(index);
            };
            let terms = self.all[index].with(&self.all[cause], found.package);
            index = self.add(Incompatibility { terms, cause: Cause::Both(index, cause) });
        }
    }

    /// Chooses the version of the package with the fewest that fit; gives the package, or nothing at the end.
    fn choose(&mut self) -> Result<Option<PackageId>, P::Error> {
        let mut best: Option<(usize, PackageId, Range)> = None;
        for (package, range) in self.partial.undecided() {
            if !self.versions.contains_key(&package) {
                let versions = self.provider.versions(&self.names[package])?;
                self.versions.insert(package, versions);
            }
            let count = self.versions[&package].iter().filter(|version| range.contains(version)).count();
            if best.as_ref().is_none_or(|(least, ..)| count < *least) {
                best = Some((count, package, range));
            }
        }
        let Some((_, package, range)) = best else { return Ok(None) };
        let Some(version) = self.versions[&package].iter().find(|version| range.contains(version)).cloned() else {
            let terms = BTreeMap::from([(package, Term::In(range))]);
            self.add(Incompatibility { terms, cause: Cause::Leaf(Leaf::NoVersion { package }) });
            return Ok(Some(package));
        };
        let needs = self.provider.needs(&self.names[package], &version)?;
        if !self.needs(package, &version, needs) {
            self.partial.decide(package, version);
        }
        Ok(Some(package))
    }

    /// The requirements behind a conflict.
    fn conflict(&self, index: usize) -> Conflict {
        let (mut pending, mut seen) = (vec![index], BTreeSet::new());
        let mut needs: BTreeSet<(PackageId, PackageId, &str)> = BTreeSet::new();
        let mut empty = Vec::new();
        while let Some(index) = pending.pop() {
            if !seen.insert(index) {
                continue;
            }
            match &self.all[index].cause {
                Cause::Both(a, b) => pending.extend([*a, *b]),
                Cause::Leaf(Leaf::NoVersion { package }) => empty.push(*package),
                Cause::Leaf(Leaf::Need { from, to, text }) => {
                    needs.insert((*from, *to, text));
                }
            }
        }
        // The package that the most different requirements ask for is the one that they do not agree on.
        let asked = |package: PackageId| {
            needs.iter().filter(|need| need.1 == package).map(|need| need.2).collect::<BTreeSet<_>>().len()
        };
        // Of the packages without a version left, the one that has none for some requirement on its own.
        let has_none = |package: &PackageId| {
            let texts = needs.iter().filter(|need| need.1 == *package).map(|need| need.2);
            texts.filter_map(Requirement::parse).any(|one| {
                self.versions.get(package).is_some_and(|all| !all.iter().any(|version| one.range.contains(version)))
            })
        };
        let empty = empty.iter().copied().find(has_none).or(empty.last().copied());
        let most = needs.iter().map(|need| need.1).max_by_key(|package| (asked(*package), usize::MAX - package));
        let package = most.filter(|package| asked(*package) > 1).or(empty).or(most).unwrap_or(ROOT);
        let of = |need: &&(PackageId, PackageId, &str)| need.1 == package;
        let chains = needs.iter().filter(of).map(|need| (self.chain(&needs, need.0), need.2.to_owned())).collect();
        Conflict { package: self.names[package].clone(), chains }
    }

    /// The packages from the project to one, through the requirements of a conflict.
    fn chain(&self, needs: &BTreeSet<(PackageId, PackageId, &str)>, to: PackageId) -> Vec<String> {
        let mut paths = BTreeMap::from([(ROOT, Vec::new())]);
        let mut pending = std::collections::VecDeque::from([ROOT]);
        while let Some(from) = pending.pop_front() {
            for need in needs.iter().filter(|need| need.0 == from) {
                if !paths.contains_key(&need.1) {
                    let path: Vec<PackageId> = paths[&from].iter().copied().chain([need.1]).collect();
                    paths.insert(need.1, path);
                    pending.push_back(need.1);
                }
            }
        }
        let path = paths.remove(&to).unwrap_or_else(|| vec![to]);
        path.into_iter().map(|package| self.names[package].clone()).collect()
    }
}
