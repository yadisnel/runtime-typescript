//! How long a build takes, by stage and by module.

use std::fmt;
use std::time::{Duration, Instant};

/// A part of a build.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stage {
    /// The entry points, and the modules that they reach, read and parsed.
    Parsing,
    /// The types of the modules, and what the compiler has against them.
    Types,
    /// The facts of the whole program.
    Analysis,
    /// The IR of each module.
    Lowering,
    /// The calls of `comptime`, from the cache or run.
    Comptime,
    /// The objects, from the cache or compiled.
    Code,
    /// The executable, or finding that it is already made.
    Link,
}

impl fmt::Display for Stage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Parsing => "parsing",
            Self::Types => "types",
            Self::Analysis => "analysis",
            Self::Lowering => "lowering",
            Self::Comptime => "comptime",
            Self::Code => "code",
            Self::Link => "link",
        })
    }
}

/// What a module took.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleTime {
    /// The name of the module; `@program` for the program object.
    pub name: String,
    /// Whether its object came from the cache.
    pub cached: bool,
    /// How long it took to read or to compile.
    pub time: Duration,
}

/// The times of a build.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Timings {
    /// Its stages, in order.
    pub stages: Vec<(Stage, Duration)>,
    /// Its modules, in the order of the program, and the program object.
    pub modules: Vec<ModuleTime>,
}

impl Timings {
    /// Runs a stage and keeps its time.
    pub(crate) fn stage<T>(&mut self, stage: Stage, work: impl FnOnce() -> T) -> T {
        let start = Instant::now();
        let result = work();
        self.stages.push((stage, start.elapsed()));
        result
    }

    /// The modules whose object did not come from the cache.
    pub fn compiled(&self) -> impl Iterator<Item = &str> {
        self.modules.iter().filter(|module| !module.cached).map(|module| &*module.name)
    }
}
