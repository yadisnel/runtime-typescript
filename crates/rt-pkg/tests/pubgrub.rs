//! The choice of the versions: that it fits, that it is the highest, and what it says when there is none (059 FR-002).

use std::collections::BTreeMap;

use rt_pkg::pubgrub::{Conflict, Failure, Provider, solve};
use rt_pkg::range::Requirement;
use rt_pkg::version::Version;

/// The packages of a test: for each version, what it needs.
#[derive(Default)]
struct Shelf(BTreeMap<String, BTreeMap<Version, Vec<(String, Requirement)>>>);

fn needs(text: &str) -> Vec<(String, Requirement)> {
    let one = |need: &str| {
        let (name, requirement) = need.trim().split_once(' ').expect("a name and a requirement");
        (name.to_owned(), Requirement::parse(requirement).expect(requirement))
    };
    text.split(',').filter(|need| !need.trim().is_empty()).map(one).collect()
}

impl Shelf {
    /// `a 1.0.0: b ^1, c *` on each line.
    fn of(text: &str) -> Self {
        let mut shelf = Self::default();
        for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
            let (package, wanted) = line.split_once(':').expect("a colon");
            let (name, version) = package.split_once(' ').expect("a version");
            let version = Version::parse(version).expect(version);
            shelf.0.entry(name.to_owned()).or_default().insert(version, needs(wanted));
        }
        shelf
    }
}

impl Provider for Shelf {
    type Error = String;

    fn versions(&mut self, package: &str) -> Result<Vec<Version>, String> {
        let all = self.0.get(package).ok_or_else(|| format!("no {package}"))?;
        Ok(all.keys().rev().cloned().collect())
    }

    fn needs(&mut self, package: &str, version: &Version) -> Result<Vec<(String, Requirement)>, String> {
        Ok(self.0[package][version].clone())
    }
}

fn solved(shelf: &str, roots: &str) -> Result<String, Failure<String>> {
    let chosen = solve(&mut Shelf::of(shelf), &needs(roots))?;
    Ok(chosen.iter().map(|(name, version)| format!("{name} {version}")).collect::<Vec<_>>().join(", "))
}

fn conflict(shelf: &str, roots: &str) -> Conflict {
    match solved(shelf, roots) {
        Err(Failure::Conflict(conflict)) => conflict,
        other => panic!("{other:?}"),
    }
}

/// The chains of a conflict, as `a → x ^1`.
fn chains(conflict: &Conflict) -> Vec<String> {
    let one = |(path, text): &(Vec<String>, String)| format!("{} → {} {text}", path.join(" → "), conflict.package);
    conflict.chains.iter().map(one).collect()
}

// The five examples of the documentation of the algorithm.

#[test]
fn without_conflicts() {
    let shelf = "foo 1.0.0: bar ^1.0.0\nbar 1.0.0:\nbar 2.0.0:";
    assert_eq!(solved(shelf, "foo ^1.0.0").expect("a choice"), "bar 1.0.0, foo 1.0.0");
}

#[test]
fn a_conflict_avoided_when_choosing() {
    let shelf = "foo 1.0.0:\nfoo 1.1.0: bar ^2.0.0\nbar 1.0.0:\nbar 1.1.0:\nbar 2.0.0:";
    assert_eq!(solved(shelf, "foo ^1.0.0, bar ^1.0.0").expect("a choice"), "bar 1.1.0, foo 1.0.0");
}

#[test]
fn a_conflict_resolved_by_going_back() {
    let shelf = "foo 1.0.0:\nfoo 2.0.0: bar ^1.0.0\nbar 1.0.0: foo ^1.0.0";
    assert_eq!(solved(shelf, "foo >=1.0.0").expect("a choice"), "foo 1.0.0");
}

#[test]
fn a_conflict_with_a_satisfier_in_part() {
    let shelf = "foo 1.0.0:\nfoo 1.1.0: left ^1.0.0, right ^1.0.0\nleft 1.0.0: shared >=1.0.0\n\
                 right 1.0.0: shared <2.0.0\nshared 2.0.0:\nshared 1.0.0: target ^1.0.0\ntarget 2.0.0:\ntarget 1.0.0:";
    assert_eq!(solved(shelf, "foo ^1.0.0, target ^2.0.0").expect("a choice"), "foo 1.0.0, target 2.0.0");
}

#[test]
fn a_linear_error() {
    let found =
        conflict("foo 1.0.0: bar ^2.0.0\nbar 2.0.0: baz ^3.0.0\nbaz 1.0.0:\nbaz 3.0.0:", "foo ^1.0.0, baz ^1.0.0");
    assert_eq!(chains(&found), [" → baz ^1.0.0", "foo → bar → baz ^3.0.0"]);
}

// covers 059/FR-002, 059/FR-003
#[test]
fn two_majors_of_a_package_name_both_chains() {
    let shelf = "a 1.0.0: x ^1\nb 1.0.0: x ^2\nx 1.0.0:\nx 2.0.0:";
    let found = conflict(shelf, "a ^1, b ^1");
    assert_eq!(chains(&found), ["a → x ^1", "b → x ^2"]);
}

#[test]
fn versions_of_a_package_with_the_same_problem_count_once() {
    let shelf = "a 1.0.0: x ^1\na 1.1.0: x ^1\na 1.2.0: x ^1\nx 1.0.0:\nx 2.0.0:";
    assert_eq!(chains(&conflict(shelf, "a ^1, x ^2")), [" → x ^2", "a → x ^1"]);
}

#[test]
fn a_requirement_without_versions_names_the_package() {
    let found = conflict("a 1.0.0: b ^3\nb 1.0.0:", "a *");
    assert_eq!((found.package.as_str(), chains(&found)), ("b", vec!["a → b ^3".to_owned()]));
}

#[test]
fn packages_that_need_each_other_and_themselves() {
    assert_eq!(solved("a 1.0.0: b ^1, a ^1\nb 1.0.0: a ^1", "a *").expect("a choice"), "a 1.0.0, b 1.0.0");
    assert!(matches!(solved("a 1.0.0: a ^2", "a *"), Err(Failure::Conflict(_))));
}

#[test]
fn a_package_that_cannot_be_read_ends_the_search() {
    assert!(matches!(solved("a 1.0.0: b *", "a *"), Err(Failure::Provider(why)) if why == "no b"));
    assert_eq!(solved("", "").expect("nothing to choose"), "");
}

/// Numbers that look random and are the same in every run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % sides
    }
}

const PACKAGES: u64 = 5;
const VERSIONS: u64 = 3;

fn random(dice: &mut Dice) -> (String, String) {
    let need = |dice: &mut Dice| {
        let (package, version) = (dice.roll(PACKAGES), dice.roll(VERSIONS) + 1);
        let form = ["^", ">=", "<=", "="][usize::try_from(dice.roll(4)).expect("small")];
        format!("p{package} {form}{version}.0.0")
    };
    let needs = |dice: &mut Dice| (0..dice.roll(3)).map(|_| need(dice)).collect::<Vec<_>>().join(", ");
    let versions = (0..PACKAGES).flat_map(|p| (1..=VERSIONS).map(move |v| (p, v)));
    let shelf: Vec<String> = versions.map(|(p, version)| format!("p{p} {version}.0.0: {}", needs(dice))).collect();
    (shelf.join("\n"), format!("{}, {}", need(dice), need(dice)))
}

/// Whether a choice, a version or none for each package, has everything that it needs.
fn holds(shelf: &Shelf, roots: &[(String, Requirement)], chosen: &BTreeMap<String, Version>) -> bool {
    let fits =
        |(name, requirement): &(String, Requirement)| chosen.get(name).is_some_and(|v| requirement.range.contains(v));
    roots.iter().all(fits) && chosen.iter().all(|(name, version)| shelf.0[name][version].iter().all(fits))
}

/// Whether any choice holds, looking at all of them.
fn exists(shelf: &Shelf, roots: &[(String, Requirement)]) -> bool {
    let options = VERSIONS + 1;
    (0..options.pow(u32::try_from(PACKAGES).expect("small"))).any(|code| {
        let mut rest = code;
        let chosen = (0..PACKAGES).filter_map(|package| {
            let version = rest % options;
            rest /= options;
            (version > 0).then(|| (format!("p{package}"), Version::new([version, 0, 0])))
        });
        holds(shelf, roots, &chosen.collect())
    })
}

#[test]
fn it_finds_a_choice_exactly_when_there_is_one() {
    let mut dice = Dice(7);
    let mut found = [0; 2];
    for _ in 0..600 {
        let (shelf, roots) = random(&mut dice);
        let (mut all, wanted) = (Shelf::of(&shelf), needs(&roots));
        let there_is = exists(&all, &wanted);
        found[usize::from(there_is)] += 1;
        match solve(&mut all, &wanted) {
            Ok(chosen) => assert!(holds(&all, &wanted, &chosen), "{chosen:?} for {roots} in\n{shelf}"),
            Err(Failure::Conflict(conflict)) => {
                assert!(!there_is, "{conflict:?} for {roots} in\n{shelf}");
                assert!(!conflict.chains.is_empty(), "{conflict:?} for {roots} in\n{shelf}");
            }
            Err(Failure::Provider(why)) => panic!("{why}"),
        }
    }
    assert!(found.iter().all(|count| *count > 50), "{found:?}");
}
