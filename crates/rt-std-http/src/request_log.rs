//! The line of the log that each request leaves (033 FR-010). The server writes it, so that it has also the requests that
//! the program does not see and the bytes that went to the client.

use rt_abi::request_entry::Logged;
use rt_std_log::entry::{Entry, Format, INFO, Levels, OFF, Value};

/// The module of the entries, by which the levels of the project name them.
const MODULE: &str = "rt:http";
const MESSAGE: &str = "request";
/// The names of the fields whose value nobody sees, those of `std/log/config.ts`.
const SECRETS: [&str; 5] = ["password", "token", "authorization", "cookie", "secret"];
/// How a setting says that it is off.
const FALSE: &str = "false";
const MICROS_OF_MILLISECOND: f64 = 1_000.0;

/// Which requests leave a line, and its form.
#[derive(Clone, Debug, PartialEq)]
pub struct RequestLog {
    /// Whether the requests leave one when their program says nothing.
    is_on: bool,
    format: Format,
    /// The least level that is written.
    least: u8,
    hidden: Vec<String>,
    /// The part of the entries of each level that is written.
    sample: [f64; OFF as usize],
}

/// What a request did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finished<'a> {
    /// Its method.
    pub method: &'a str,
    /// The path that its client asked for, without its query.
    pub path: &'a str,
    /// The pattern of its route.
    pub route: Option<&'a str>,
    /// The status of its answer.
    pub status: u16,
    /// The bytes of the body that went to the client.
    pub bytes: u64,
    /// The microseconds from its last byte to the last one of its answer.
    pub taken_micros: u32,
    /// The trace that it belongs to.
    pub trace: &'a str,
    /// When it ended, in microseconds since 1970.
    pub micros: i64,
    /// The number of its core.
    pub core: i32,
}

/// The names of `text`, between commas, in lower case.
fn names(text: &str) -> impl Iterator<Item = String> {
    text.split(',').filter(|name| !name.is_empty()).map(str::to_lowercase)
}

impl Default for RequestLog {
    fn default() -> Self {
        Self::of(|_| None, None)
    }
}

impl RequestLog {
    /// What the keys `log.*` of `rt.toml` set, whose values `text` gives, with the levels `levels` of the environment, which
    /// win over those of the project.
    pub fn of<'t>(text: impl Fn(&str) -> Option<&'t str>, levels: Option<&str>) -> Self {
        let is_development = text("build.mode") == Some("development");
        let format = text("log.format").or(is_development.then_some("pretty")).unwrap_or_default();
        let levels = levels.filter(|levels| !levels.is_empty()).or(text("log.level"));
        let hidden = SECRETS.map(str::to_owned).into_iter().chain(names(text("log.redact").unwrap_or_default()));
        Self {
            is_on: text("log.requests") != Some(FALSE),
            format: Format::named(format),
            least: levels.and_then(Levels::read).unwrap_or_default().least_of(MODULE),
            hidden: hidden.collect(),
            sample: [1.0; OFF as usize],
        }
    }

    /// Takes what `configureLog` changes: lines `name=value`, with the names of its options. It has checked the values.
    pub fn change(&mut self, options: &str) {
        for (name, value) in options.lines().filter_map(|line| line.split_once('=')) {
            match name {
                "format" => self.format = Format::named(value),
                "level" => self.least = Levels::read(value).unwrap_or_default().least_of(MODULE),
                "redact" => self.hidden = names(value).collect(),
                "sample" => {
                    for (own, given) in self.sample.iter_mut().zip(value.split(',')) {
                        *own = given.parse().unwrap_or(1.0);
                    }
                }
                _ => {}
            }
        }
    }

    /// The level of the line of a request whose program says `logged`; none without a line. `chance` gives a number from 0
    /// to 1.
    pub fn level(&self, logged: Logged, chance: impl FnOnce() -> f64) -> Option<u8> {
        let level = match logged {
            Logged::Usual => self.is_on.then_some(INFO)?,
            Logged::At(level) => level,
            Logged::Never => return None,
        };
        let share = self.sample.get(usize::from(level)).copied()?;
        (level >= self.least && (share >= 1.0 || chance() < share)).then_some(level)
    }

    /// The line of `finished` at `level`, with its end. The path goes only without a route: it may have what is of one
    /// person, and the pattern has not.
    #[must_use]
    pub fn line(&self, level: u8, finished: &Finished<'_>) -> String {
        let &Finished { method, path, route, status, bytes, taken_micros, trace, micros, core } = finished;
        let place = route.map_or(("path", Value::Text(path)), |route| ("route", Value::Text(route)));
        let fields = [
            ("method", Value::Text(method)),
            place,
            ("status", Value::Whole(status.into())),
            ("duration_ms", Value::Decimal(f64::from(taken_micros) / MICROS_OF_MILLISECOND)),
            ("bytes", Value::Whole(bytes)),
        ];
        Entry { micros, level, message: MESSAGE, module: MODULE, core, trace, fields: &fields }
            .line(self.format, &self.hidden)
    }
}

/// Whether `text` has the levels of the log, as `RT_LOG` does.
#[must_use]
pub fn are_levels(text: &str) -> bool {
    Levels::read(text).is_some()
}

/// The path of the target of a request, without its query. A whole URL has it after its host (RFC 9112, section 3.2.2).
#[must_use]
pub fn path_of(target: &str) -> &str {
    let path = target.split(['?', '#']).next().unwrap_or_default();
    match path.split_once("://") {
        Some((_, rest)) if !path.starts_with('/') => rest.find('/').map_or("/", |at| &rest[at..]),
        _ => path,
    }
}
