//! What the project sets for its program when it runs (012 `contracts/program-object.md`), which the executable carries.

use std::fmt;
use std::str::FromStr;
use std::time::Duration;

use rt_abi::lifecycle::{DRAIN, Migrations};
use rt_gc::GcParams;

use crate::Builder;

/// The settings of a program: lines `key=value`, by the keys of `rt.toml`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings(pub &'static str);

/// The hundredths of a number written with decimals or without, whose third decimal and those after it do not count.
fn hundredths(number: &str) -> Option<u32> {
    let (whole, decimals) = number.split_once('.').unwrap_or((number, ""));
    let decimals: String = decimals.chars().chain("00".chars()).take(2).collect();
    whole.parse::<u32>().ok()?.checked_mul(100)?.checked_add(decimals.parse().ok()?)
}

impl Settings {
    /// The value of `key`, when the project sets it.
    #[must_use]
    pub fn text(self, key: &str) -> Option<&'static str> {
        self.0.lines().find_map(|line| line.split_once('=').filter(|(own, _)| *own == key)).map(|(_, value)| value)
    }

    /// The same as a number, an address or a switch.
    #[must_use]
    pub fn value<T: FromStr>(self, key: &str) -> Option<T> {
        self.text(key)?.parse().ok()
    }

    /// The same as a time, which is in microseconds.
    #[must_use]
    pub fn time(self, key: &str) -> Option<Duration> {
        self.value(key).map(Duration::from_micros)
    }

    /// `shutdown.drain`: how long the requests have to end when the process does, and then its hooks.
    #[must_use]
    pub fn drain(self) -> Duration {
        self.time("shutdown.drain").unwrap_or(DRAIN)
    }

    /// Whether a server runs the migrations of its database before it listens (054 FR-002, 041 FR-009).
    #[must_use]
    pub fn migrations(self) -> Migrations {
        match self.value("database.migrate") {
            Some(true) => Migrations::Always,
            None if self.text("build.mode") == Some("development") => Migrations::IfAny,
            _ => Migrations::Never,
        }
    }

    /// `builder` with the tables `server` and `blocking`.
    #[must_use]
    pub fn runtime(self, mut builder: Builder) -> Builder {
        builder.request.cores = self.value("server.cores").unwrap_or(builder.request.cores);
        builder.request.pin = self.value("server.pin").or(builder.request.pin);
        builder.request.memory_per_core = self.value("server.memory_per_core").or(builder.request.memory_per_core);
        builder.task_quota = self.time("server.task_quota").or(builder.task_quota);
        builder.stall_threshold = self.time("server.stall_threshold").or(builder.stall_threshold);
        builder.blocking_threads = self.value("blocking.threads").or(builder.blocking_threads);
        builder.blocking_queue = self.value("blocking.queue").or(builder.blocking_queue);
        builder
    }

    /// The parameters of the heaps: the usual ones with the table `gc`.
    ///
    /// # Errors
    ///
    /// A value that the heap does not take.
    pub fn heap(self) -> Result<GcParams, WrongSetting> {
        let usual = GcParams::default();
        let growth = self.text("gc.heap_growth").and_then(hundredths);
        let params = GcParams {
            heap_growth_percent: growth.unwrap_or(usual.heap_growth_percent),
            min_threshold: self.value("gc.min_threshold").unwrap_or(usual.min_threshold),
            slice: self.time("gc.slice").unwrap_or(usual.slice),
            arena_block: self.value("gc.arena_block").unwrap_or(usual.arena_block),
            ..usual
        };
        params.problem().map_or(Ok(params), |problem| Err(WrongSetting(problem)))
    }
}

/// A setting that cannot be: what is wrong with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WrongSetting(pub String);

impl fmt::Display for WrongSetting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for WrongSetting {}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use rt_abi::lifecycle::Migrations;
    use rt_gc::GcParams;

    use super::{Settings, WrongSetting, hundredths};
    use crate::Builder;

    #[test]
    fn a_program_without_settings_has_the_usual_ones() {
        let none = Settings::default();
        assert_eq!((none.text("server.port"), none.value::<u16>("server.port")), (None, None));
        assert_eq!(none.heap(), Ok(GcParams::default()));
        assert_eq!(format!("{:?}", none.runtime(Builder::default())), format!("{:?}", Builder::default()));
    }

    #[test]
    fn a_development_build_runs_the_migrations_that_there_are() {
        for (text, migrations) in [
            ("", Migrations::Never),
            ("database.migrate=true\n", Migrations::Always),
            ("build.mode=development\n", Migrations::IfAny),
            ("database.migrate=false\nbuild.mode=development\n", Migrations::Never),
        ] {
            assert_eq!(Settings(text).migrations(), migrations, "{text}");
        }
    }

    #[test]
    fn the_settings_reach_the_runtime() {
        let set = Settings(
            "server.cores=2\nserver.pin=false\nserver.memory_per_core=1048576\nserver.task_quota=500\n\
             server.stall_threshold=25000\nblocking.queue=8\n",
        );
        let builder = set.runtime(Builder::default());
        assert_eq!((builder.request.cores, builder.request.pin), (2, Some(false)));
        assert_eq!(builder.request.memory_per_core, Some(1 << 20));
        assert_eq!(builder.task_quota, Some(Duration::from_micros(500)));
        assert_eq!(builder.stall_threshold, Some(Duration::from_millis(25)));
        assert_eq!((builder.blocking_threads, builder.blocking_queue), (None, Some(8)));
    }

    #[test]
    fn the_settings_reach_the_heap() {
        let set = Settings("gc.heap_growth=1.5\ngc.min_threshold=4096\ngc.slice=250\ngc.arena_block=32768\n");
        let heap = set.heap().expect("a heap takes them");
        assert_eq!((heap.heap_growth_percent, heap.min_threshold), (150, 4096));
        assert_eq!((heap.slice, heap.arena_block), (Duration::from_micros(250), 32 << 10));
        for wrong in ["gc.arena_block=100\n", "gc.heap_growth=0.001\n"] {
            let WrongSetting(problem) = Settings(wrong).heap().expect_err("no heap takes it");
            assert!(problem.starts_with("gc."), "{problem}");
        }
    }

    #[test]
    fn the_growth_is_read_in_hundredths() {
        assert_eq!(["2", "0.75", "1.2", "1.239"].map(hundredths), [Some(200), Some(75), Some(120), Some(123)]);
        assert_eq!(["", "x", "99999999999", "42949673"].map(hundredths), [None; 4]);
    }
}
