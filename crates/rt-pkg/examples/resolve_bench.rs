//! The choice of the versions of a graph of 300 packages, whose metadata is in memory. Writes the median of 21 runs, in
//! milliseconds, for `bench/run.sh resolver`.
//!
//! Each package has 10 versions, and each version needs up to 5 packages of a higher number. A third of the versions is of
//! another major version, so the first choice often does not fit and the solver has to go back.

use std::time::Instant;

use rt_pkg::pubgrub::{Provider, solve};
use rt_pkg::range::Requirement;
use rt_pkg::version::Version;

const PACKAGES: u64 = 300;
const VERSIONS: u64 = 10;
/// From this one on, the versions of a package have the major version 2.
const SECOND_MAJOR: u64 = 7;
const NEEDS: u64 = 5;
/// How far a package looks for those that it needs.
const REACH: u64 = 20;
const RUNS: usize = 21;

type Needs = Vec<(String, Requirement)>;

/// The versions of each package, from the highest, with what each one needs.
struct Shelf(Vec<Vec<(Version, Needs)>>);

/// A number that looks random and is the same in each run.
fn mixed(seed: u64) -> u64 {
    let first = (seed ^ (seed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let second = (first ^ (first >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    second ^ (second >> 31)
}

fn version(number: u64) -> Version {
    let text = if number < SECOND_MAJOR { format!("1.{number}.0") } else { format!("2.{number}.0") };
    Version::parse(&text).expect("a version")
}

fn needs(package: u64, number: u64) -> Needs {
    let picked = (0..NEEDS).map(|place| {
        let seed = mixed((package * VERSIONS + number) * NEEDS + place);
        (package + 1 + seed % REACH, seed >> 32)
    });
    let mut out = Needs::new();
    for (other, seed) in picked.filter(|(other, _)| *other < PACKAGES) {
        let name = name(other);
        // Every version fits a requirement of the first major version or both.
        let wanted = if seed % 4 == 0 { format!(">=1.{}.0", seed % 5) } else { format!("^1.{}.0", seed % 5) };
        if out.iter().all(|(known, _)| *known != name) {
            out.push((name, Requirement::parse(&wanted).expect("a requirement")));
        }
    }
    out
}

fn name(package: u64) -> String {
    format!("p{package}")
}

impl Shelf {
    fn new() -> Self {
        let versions = |package| (0..VERSIONS).rev().map(|number| (version(number), needs(package, number))).collect();
        Self((0..PACKAGES).map(versions).collect())
    }

    fn of(&self, package: &str) -> Result<&[(Version, Needs)], String> {
        let number = package.strip_prefix('p').and_then(|number| number.parse::<usize>().ok());
        number.and_then(|number| self.0.get(number)).map(Vec::as_slice).ok_or_else(|| format!("no {package}"))
    }
}

impl Provider for Shelf {
    type Error = String;

    fn versions(&mut self, package: &str) -> Result<Vec<Version>, String> {
        Ok(self.of(package)?.iter().map(|(version, _)| version.clone()).collect())
    }

    fn needs(&mut self, package: &str, version: &Version) -> Result<Needs, String> {
        let found = self.of(package)?.iter().find(|(known, _)| known == version);
        found.map(|(_, needs)| needs.clone()).ok_or_else(|| format!("no {version} of {package}"))
    }
}

fn main() {
    let any = Requirement::parse("*").expect("a requirement");
    // The project asks for all of them, so the graph has the 300.
    let roots: Needs = (0..PACKAGES).map(|package| (name(package), any.clone())).collect();
    let mut shelf = Shelf::new();
    let mut times: Vec<f64> = (0..RUNS)
        .map(|_| {
            let start = Instant::now();
            let chosen = solve(&mut shelf, &roots).unwrap_or_else(|failure| panic!("{failure:?}"));
            let taken = start.elapsed().as_secs_f64() * 1000.0;
            assert_eq!(chosen.len(), roots.len(), "every package has its version");
            taken
        })
        .collect();
    times.sort_by(f64::total_cmp);
    println!("{:.3}", times[RUNS / 2]);
}
