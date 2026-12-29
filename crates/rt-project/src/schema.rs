//! The keys of `rt.toml` and what each one takes (040 `contracts/manifest-schema.md`).

use core::net::{IpAddr, Ipv4Addr};

pub use rt_pkg::name::{NAME_RULE, is_name};
use rt_pkg::version::Version;
use rt_toml::tree::Value;

use crate::routing;

/// What a key takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Any text.
    Text,
    /// The name of a package: `[a-z][a-z0-9-]*`, with its scope or without one.
    Name,
    /// A version: `1.2.3`, with `-pre` or `+build`.
    Version,
    /// `true` or `false`.
    Switch,
    /// A number above 0, with decimals or without.
    Factor,
    /// A whole number between two limits.
    Number(i64, i64),
    /// An address of the machine: `"0.0.0.0"`, `"::"` or `"localhost"`.
    Host,
    /// A size: `"100KiB"`, or a number of bytes.
    Size,
    /// A duration: `"30s"`.
    Duration,
    /// One of these words.
    Word(&'static [&'static str]),
    /// A path that starts with `/`, or `false` to turn it off.
    PathOrOff,
    /// A policy for the content of a page, in one line, or `false` to turn it off.
    PolicyOrOff,
    /// A duration, or `false` to turn it off.
    DurationOrOff,
    /// One of these words, or `false` to turn it off.
    WordOrOff(&'static [&'static str]),
    /// A list of texts.
    Texts,
    /// A list of address blocks: `"10.0.0.0/8"`.
    Blocks,
    /// The rules of `[[redirects]]` or, with `true`, of `[[rewrites]]`.
    Rules(bool),
    /// A path that starts with `/` and does not end with it, or nothing.
    BasePath,
    /// A text or a table, as a dependency is written.
    Source,
    /// Anything: the specification that owns the key checks it when it reads it.
    Any,
}

/// What ends the path of a URL, and what separates the settings.
const BESIDES_A_PATH: [char; 3] = ['?', '#', '\n'];
const EMBED: &[&str] = &["auto", "all", "none"];
const TLS_MODES: &[&str] = &["auto", "files", "off"];
const LEVELS: &[&str] = &["trace", "debug", "info", "warn", "error", "off"];
const PORTS: Kind = Kind::Number(0, 65_535);
const COUNT: Kind = Kind::Number(1, i32::MAX as i64);

/// Every key by its path; `*` stands for a name the project chooses.
pub const SCHEMA: &[(&str, Kind)] = &[
    ("package.name", Kind::Name),
    ("package.version", Kind::Version),
    ("package.rt", Kind::Text),
    ("package.edition", Kind::Text),
    ("package.description", Kind::Text),
    ("package.license", Kind::Text),
    ("package.repository", Kind::Text),
    ("package.authors", Kind::Texts),
    ("package.exports.*", Kind::Text),
    ("package.include", Kind::Texts),
    ("server.port", PORTS),
    ("server.hostname", Kind::Host),
    ("server.trust_proxy", Kind::Blocks),
    ("server.cores", COUNT),
    ("server.pin", Kind::Switch),
    ("server.steer", Kind::Word(&["hash", "cpu"])),
    ("server.memory_per_core", Kind::Size),
    ("server.task_quota", Kind::Duration),
    ("server.stall_threshold", Kind::Duration),
    ("limits.body", Kind::Size),
    ("limits.headers", Kind::Size),
    ("limits.header_count", COUNT),
    ("limits.request_timeout", Kind::Duration),
    ("limits.header_timeout", Kind::Duration),
    ("limits.idle_timeout", Kind::Duration),
    ("limits.h2_streams", COUNT),
    ("limits.h2.resets_per_second", COUNT),
    ("limits.h2.pings_per_second", COUNT),
    ("limits.h2.settings_per_second", COUNT),
    ("limits.h2.window_updates_per_second", COUNT),
    ("limits.h2.other_frames_per_second", COUNT),
    ("limits.h2.hpack_table", Kind::Size),
    ("limits.multipart_parts", COUNT),
    ("limits.multipart_files", COUNT),
    ("limits.multipart_part", Kind::Size),
    ("limits.regex_max_steps", COUNT),
    ("build.inline_max", Kind::Size),
    ("build.embed", Kind::Word(EMBED)),
    ("build.cpu", Kind::Text),
    ("build.deny_warnings", Kind::Switch),
    ("build.cache_size", Kind::Size),
    ("build.fonts.keep", Kind::Any),
    ("build.assets.cdn", Kind::Text),
    ("database.url", Kind::Text),
    ("database.*.url", Kind::Text),
    ("log.level", Kind::Word(LEVELS)),
    ("log.format", Kind::Text),
    ("log.output", Kind::Text),
    ("log.redact", Kind::Texts),
    ("i18n.locales", Kind::Texts),
    ("i18n.default", Kind::Text),
    ("comptime.read", Kind::Texts),
    ("comptime.timeout", Kind::Duration),
    ("comptime.memory", Kind::Size),
    ("observability.health", Kind::PathOrOff),
    ("observability.live", Kind::PathOrOff),
    ("observability.metrics", Kind::PathOrOff),
    ("observability.allow", Kind::Blocks),
    ("observability.rum", Kind::Any),
    ("observability.errors", Kind::Any),
    ("observability.profiling", Kind::Any),
    ("telemetry.*", Kind::Any),
    ("gc.heap_growth", Kind::Factor),
    ("gc.min_threshold", Kind::Size),
    ("gc.slice", Kind::Duration),
    ("gc.arena_block", Kind::Size),
    ("blocking.threads", COUNT),
    ("blocking.queue", COUNT),
    ("features.rtx", Kind::Switch),
    ("dependencies.policy.require_provenance", Kind::Switch),
    ("dependencies.policy.vendor", Kind::Text),
    ("dependencies.*", Kind::Source),
    ("dev-dependencies.*", Kind::Source),
    ("registries.*", Kind::Any),
    ("crates.*", Kind::Source),
    ("tls.mode", Kind::Word(TLS_MODES)),
    ("tls.domains", Kind::Texts),
    ("tls.email", Kind::Text),
    ("tls.ca", Kind::Text),
    ("tls.storage", Kind::Text),
    ("tls.storage_key", Kind::Text),
    ("tls.ca_account", Kind::Text),
    ("tls.ca_account_key", Kind::Text),
    ("routing.trailing_slash", Kind::Word(&["never", "always"])),
    ("routing.base_path", Kind::BasePath),
    ("routing.hosts", Kind::Texts),
    ("redirects", Kind::Rules(false)),
    ("rewrites", Kind::Rules(true)),
    ("http.client.allow", Kind::Blocks),
    ("http.client.deny", Kind::Blocks),
    ("cache.backend", Kind::Text),
    ("cache.max_bytes", Kind::Size),
    ("cache.cdn_purge", Kind::Any),
    ("cache.profiles.*", Kind::Any),
    ("jobs.leader", Kind::Word(&["local", "database", "redis", "nats"])),
    ("jobs.catch_up", Kind::Word(&["none", "latest", "all"])),
    ("security.native", Kind::Text),
    ("security.native_allow", Kind::Texts),
    ("security.headers", Kind::Switch),
    ("security.csp", Kind::PolicyOrOff),
    ("security.hsts", Kind::DurationOrOff),
    ("security.frame", Kind::WordOrOff(&["deny", "sameorigin"])),
    ("storage.inline_types", Kind::Texts),
    ("content.allow_html", Kind::Switch),
    ("workspace.members", Kind::Texts),
    ("workspace.exclude", Kind::Texts),
    ("workspace.default-members", Kind::Texts),
    ("workspace.allow_cycles", Kind::Switch),
    ("workspace.dependencies.*", Kind::Source),
    ("workspace.boundaries", Kind::Any),
    ("boundaries", Kind::Any),
    ("publishing.github", Kind::Any),
];

/// The values that the contract gives to the keys a manifest leaves out, as TOML writes them.
pub const DEFAULTS: &[(&str, &str)] = &[
    ("server.port", "3000"),
    ("server.hostname", "\"0.0.0.0\""),
    ("build.inline_max", "\"100 KiB\""),
    ("build.embed", "\"auto\""),
    ("build.cpu", "\"baseline\""),
    ("build.deny_warnings", "false"),
    ("build.cache_size", "\"10 GiB\""),
    ("i18n.locales", "[\"en\"]"),
    ("i18n.default", "\"en\""),
    ("features.rtx", "false"),
    ("tls.mode", "\"files\""),
    ("cache.backend", "\"core\""),
    ("cache.max_bytes", "\"256MiB\""),
    ("jobs.leader", "\"local\""),
    ("jobs.catch_up", "\"none\""),
    ("security.native", "\"allow\""),
    ("security.headers", "true"),
    ("security.hsts", "\"8760h\""),
    ("security.frame", "\"sameorigin\""),
    ("content.allow_html", "false"),
];

/// Whether a path of the schema, whose parts may be `*`, starts with `path`; gives what follows.
#[must_use]
pub fn after<'s>(rule: &'s str, path: &[&str]) -> Option<&'s str> {
    let mut rest = rule;
    for part in path {
        let (first, next) = rest.split_once('.').unwrap_or((rest, ""));
        if first != "*" && first != *part {
            return None;
        }
        rest = next;
    }
    Some(rest)
}

/// The rules of the schema for the key at `path`: what follows it in each one, and what the whole rule takes. A rule
/// that names the key leaves out those that take any name, so `dependencies.policy` is not a dependency.
#[must_use]
pub fn rules_of(path: &[&str]) -> Vec<(&'static str, Kind)> {
    let Some(depth) = path.len().checked_sub(1) else { return Vec::new() };
    let taken: Vec<(bool, &'static str, Kind)> = SCHEMA
        .iter()
        .filter_map(|(rule, kind)| Some((rule.split('.').nth(depth) == Some(path[depth]), after(rule, path)?, *kind)))
        .collect();
    let named = taken.iter().any(|(named, ..)| *named);
    taken.into_iter().filter(|(by_name, ..)| *by_name == named).map(|(_, rest, kind)| (rest, kind)).collect()
}

/// Whether the value of a key may hold a password or a key, which `rt` does not print.
#[must_use]
pub fn is_secret(path: &str) -> bool {
    let is_database = path.starts_with("database.") && path.ends_with("url");
    is_database || matches!(path, "tls.storage_key" | "tls.ca_account_key") || path.starts_with("telemetry.")
}

impl Kind {
    /// What the key takes, for a message: `` `server.port` is a number from 0 to 65535 ``.
    #[must_use]
    pub fn name(self) -> String {
        match self {
            Self::Text | Self::Name | Self::Version => "a text".to_owned(),
            Self::Switch => "true or false".to_owned(),
            Self::Factor => "a number above 0".to_owned(),
            Self::Number(from, to) => format!("a number from {from} to {to}"),
            Self::Host => "an IP address, or \"localhost\"".to_owned(),
            Self::Size => "a size such as \"64KiB\", or a number of bytes".to_owned(),
            Self::Duration => "a duration such as \"30s\"".to_owned(),
            Self::Word(words) => format!("one of {}", quoted(words)),
            Self::PathOrOff => "a path, or false to turn it off".to_owned(),
            Self::PolicyOrOff => "a policy, or false to turn it off".to_owned(),
            Self::DurationOrOff => "a duration such as \"30s\", or false to turn it off".to_owned(),
            Self::WordOrOff(words) => format!("one of {}, or false to turn it off", quoted(words)),
            Self::Texts => "a list of texts".to_owned(),
            Self::Blocks => "a list of address blocks such as \"10.0.0.0/8\"".to_owned(),
            Self::Rules(_) => "a list of tables".to_owned(),
            Self::BasePath => "a path".to_owned(),
            Self::Source => "a version or a table".to_owned(),
            Self::Any => "any value".to_owned(),
        }
    }

    /// Checks a value.
    ///
    /// # Errors
    ///
    /// Nothing more when it is of another kind; what is wrong with it when only its content is.
    pub fn check(self, value: &Value) -> Result<(), Option<String>> {
        let ok = |right: bool| if right { Ok(()) } else { Err(None) };
        match (self, value) {
            (Self::Any, _)
            | (Self::Text, Value::String(_))
            | (Self::Switch, Value::Boolean(_))
            | (
                Self::PathOrOff | Self::PolicyOrOff | Self::DurationOrOff | Self::WordOrOff(_),
                Value::Boolean(false),
            ) => Ok(()),
            (Self::Factor, Value::Integer(n)) => reason(*n > 0, || format!("is {n}; it is above 0")),
            (Self::Factor, Value::Float(n)) => reason(*n > 0.0 && n.is_finite(), || format!("is {n}; it is above 0")),
            (Self::Name, Value::String(text)) => reason(is_name(text), || format!("is \"{text}\"; {NAME_RULE}")),
            (Self::Version, Value::String(text)) => reason(Version::parse(text).is_some(), || {
                format!("is \"{text}\"; a version has three numbers, as in \"1.0.0\"")
            }),
            (Self::Number(from, to), Value::Integer(n)) => {
                reason((from..=to).contains(n), || format!("is {n}; it goes from {from} to {to}"))
            }
            (Self::Host, Value::String(text)) => {
                reason(host(text).is_some(), || format!("is \"{text}\"; it is an IP address or \"localhost\""))
            }
            (Self::Size, Value::Integer(n)) => reason(*n >= 0, || format!("is {n}; a size is not negative")),
            (Self::Size, Value::String(text)) => {
                reason(size(text).is_some(), || format!("is \"{text}\"; a size is a number with B, KiB, MiB or GiB"))
            }
            (Self::Duration | Self::DurationOrOff, Value::String(text)) => reason(duration(text).is_some(), || {
                format!("is \"{text}\"; a duration is a number with us, ms, s, m or h")
            }),
            (Self::PolicyOrOff, Value::String(text)) => {
                let is_policy = !text.is_empty() && text.bytes().all(|byte| matches!(byte, b' '..=b'~'));
                reason(is_policy, || format!("is {text:?}; a policy is one line of ASCII"))
            }
            (Self::Word(words) | Self::WordOrOff(words), Value::String(text)) => {
                reason(words.contains(&text.as_str()), || format!("is \"{text}\"; it is one of {}", quoted(words)))
            }
            (Self::PathOrOff, Value::String(text)) => {
                reason(text.starts_with('/'), || format!("is \"{text}\"; a path starts with /"))
            }
            (Self::Texts | Self::Blocks, Value::Array(items)) => {
                ok(items.iter().all(|item| matches!(item.value, Value::String(_))))?;
                let wrong = items.iter().find_map(|item| match &item.value {
                    Value::String(text) if self == Self::Blocks && !is_block(text) => Some(text),
                    _ => None,
                });
                wrong.map_or(Ok(()), |text| Err(Some(format!("has \"{text}\"; a block is an address and its prefix"))))
            }
            (Self::Rules(is_rewrite), Value::Array(items)) => {
                ok(items.iter().all(|item| matches!(item.value, Value::Table(_))))?;
                routing::problem(value, is_rewrite).map_or(Ok(()), |problem| Err(Some(problem)))
            }
            (Self::BasePath, Value::String(text)) => {
                let is_path = text.starts_with('/') && !text.ends_with('/') && !text.contains(BESIDES_A_PATH);
                reason(text.is_empty() || is_path, || format!("is \"{text}\"; it is a path such as \"/app\""))
            }
            (Self::Source, value) => ok(matches!(value, Value::String(_) | Value::Table(_))),
            _ => Err(None),
        }
    }
}

fn reason(right: bool, why: impl FnOnce() -> String) -> Result<(), Option<String>> {
    if right { Ok(()) } else { Err(Some(why())) }
}

fn quoted(words: &[&str]) -> String {
    words.iter().map(|word| format!("\"{word}\"")).collect::<Vec<_>>().join(", ")
}

/// A whole number and the unit after it.
fn with_unit<'u>(text: &str, units: &'u [(&str, u64)]) -> Option<(u64, &'u (&'u str, u64))> {
    let end = text.find(|c: char| !c.is_ascii_digit())?;
    let unit = units.iter().find(|(name, _)| *name == text[end..].trim_start())?;
    Some((text[..end].parse().ok()?, unit))
}

/// The address that `server.hostname` says.
#[must_use]
pub fn host(text: &str) -> Option<IpAddr> {
    if text == "localhost" { Some(IpAddr::V4(Ipv4Addr::LOCALHOST)) } else { text.parse().ok() }
}

/// The bytes of a size (`"64KiB"`).
#[must_use]
pub fn size(text: &str) -> Option<u64> {
    const UNITS: &[(&str, u64)] = &[("B", 1), ("KiB", 1 << 10), ("MiB", 1 << 20), ("GiB", 1 << 30)];
    let (count, (_, unit)) = with_unit(text, UNITS)?;
    count.checked_mul(*unit)
}

/// The microseconds of a duration (`"30s"`).
#[must_use]
pub fn duration(text: &str) -> Option<u64> {
    const UNITS: &[(&str, u64)] =
        &[("us", 1), ("ms", 1_000), ("s", 1_000_000), ("m", 60_000_000), ("h", 3_600_000_000)];
    let (count, (_, unit)) = with_unit(text, UNITS)?;
    count.checked_mul(*unit)
}

fn is_block(text: &str) -> bool {
    let Some((address, prefix)) = text.split_once('/') else { return false };
    let longest = match address.parse::<IpAddr>() {
        Ok(IpAddr::V4(_)) => 32,
        Ok(IpAddr::V6(_)) => 128,
        Err(_) => return false,
    };
    prefix.parse::<u8>().is_ok_and(|bits| bits <= longest)
}
