//! The keys of `rt.toml` and what each one takes (`contracts/manifest-schema.md`).

use core::net::{IpAddr, Ipv4Addr};
use core::ops::RangeInclusive;

pub use rt_pkg::name::{NAME_RULE, is_name};
use rt_pkg::version::Version;
use rt_toml::tree::Value;

use crate::routing;

/// What a key takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Any text.
    Text,
    /// A text that may have several lines.
    Prose,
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
    /// A level of the log, `off`, or several parts with commas: `"info,rt:sql=debug"`.
    Levels,
    /// One of these words.
    Word(&'static [&'static str]),
    /// A path that starts with `/`, or `false` to turn it off.
    PathOrOff,
    /// A policy for the content of a page, in one line, or `false` to turn it off.
    PolicyOrOff,
    /// A duration, or `false` to turn it off.
    DurationOrOff,
    /// Which pages may have those of the project in a frame: one of [`FRAMES`], a list of origins, or `false` for any.
    Frame,
    /// A list of texts.
    Texts,
    /// A list of address blocks: `"10.0.0.0/8"`.
    Blocks,
    /// A list of types of content: `"image/png"`.
    MediaTypes,
    /// A list of ranges of characters: `"U+0020-007E"`.
    CharacterRanges,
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
/// What `security.frame` may be besides a list of origins.
pub const FRAMES: [&str; 2] = ["deny", "sameorigin"];
const EMBED: &[&str] = &["auto", "all", "none"];
const TLS_MODES: &[&str] = &["auto", "files", "off"];
const LEVELS: &[&str] = &["trace", "debug", "info", "warn", "error", "fatal", "off"];
const PROTOCOLS: &[&str] = &["http/protobuf", "http/json"];
const SAMPLERS: &[&str] = &["always", "never", "parent", "ratio"];
const PORTS: Kind = Kind::Number(0, 65_535);
const COUNT: Kind = Kind::Number(1, i32::MAX as i64);

/// Every key by its path; `*` stands for a name the project chooses.
pub const SCHEMA: &[(&str, Kind)] = &[
    ("package.name", Kind::Name),
    ("package.version", Kind::Version),
    ("package.rt", Kind::Text),
    ("package.edition", Kind::Text),
    ("package.description", Kind::Prose),
    ("package.license", Kind::Text),
    ("package.repository", Kind::Text),
    ("package.authors", Kind::Texts),
    ("package.keywords", Kind::Texts),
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
    ("shutdown.delay", Kind::Duration),
    ("shutdown.drain", Kind::Duration),
    ("build.inline_max", Kind::Size),
    ("build.embed", Kind::Word(EMBED)),
    ("build.cpu", Kind::Text),
    ("build.deny_warnings", Kind::Switch),
    ("build.cache_size", Kind::Size),
    ("build.fonts.keep", Kind::CharacterRanges),
    ("build.assets.cdn", Kind::Text),
    ("build.site", Kind::Text),
    ("database.url", Kind::Text),
    ("database.migrate", Kind::Switch),
    ("database.*.url", Kind::Text),
    ("log.level", Kind::Levels),
    ("log.format", Kind::Text),
    ("log.output", Kind::Text),
    ("log.redact", Kind::Texts),
    ("log.requests", Kind::Switch),
    ("i18n.locales", Kind::Texts),
    ("i18n.default", Kind::Text),
    ("i18n.routing", Kind::Word(&["none", "prefix"])),
    ("comptime.read", Kind::Texts),
    ("comptime.timeout", Kind::Duration),
    ("comptime.memory", Kind::Size),
    ("observability.health", Kind::PathOrOff),
    ("observability.live", Kind::PathOrOff),
    ("observability.metrics", Kind::PathOrOff),
    ("observability.traces", Kind::Switch),
    ("observability.allow", Kind::Blocks),
    ("observability.rum", Kind::Switch),
    ("observability.rum.sample", Kind::Factor),
    ("observability.errors.endpoint", Kind::Text),
    ("observability.errors.format", Kind::Word(&["sentry", "otlp"])),
    ("observability.profiling", Kind::Switch),
    ("observability.config", Kind::Switch),
    ("telemetry.service_name", Kind::Text),
    ("telemetry.otlp_endpoint", Kind::Text),
    ("telemetry.protocol", Kind::Word(PROTOCOLS)),
    ("telemetry.sampler", Kind::Word(SAMPLERS)),
    ("telemetry.ratio", Kind::Factor),
    ("telemetry.export_interval", Kind::Duration),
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
    ("tls.cert", Kind::Text),
    ("tls.key", Kind::Text),
    ("tls.http_port", PORTS),
    ("tls.ca_roots", Kind::Text),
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
    ("cache.backend", Kind::Word(&["core", "redis", "nats"])),
    ("cache.max_bytes", Kind::Size),
    ("cache.cdn_purge", Kind::Text),
    ("cache.profiles.*.stale", Kind::Duration),
    ("cache.profiles.*.revalidate", Kind::Duration),
    ("cache.profiles.*.expire", Kind::Duration),
    ("jobs.leader", Kind::Word(&["local", "database", "redis", "nats"])),
    ("jobs.catch_up", Kind::Word(&["none", "latest", "all"])),
    ("jobs.storage", Kind::Text),
    ("security.native", Kind::Word(&["allow", "deny", "allow-list"])),
    ("security.native_allow", Kind::Texts),
    ("security.headers", Kind::Switch),
    ("security.csp", Kind::PolicyOrOff),
    ("security.hsts", Kind::DurationOrOff),
    ("security.frame", Kind::Frame),
    ("storage.inline_types", Kind::MediaTypes),
    ("content.allow_html", Kind::Switch),
    ("test.database", Kind::Text),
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
    ("i18n.routing", "\"none\""),
    ("features.rtx", "false"),
    ("cache.backend", "\"core\""),
    ("cache.max_bytes", "\"256MiB\""),
    ("jobs.leader", "\"local\""),
    ("jobs.catch_up", "\"none\""),
    ("jobs.storage", "\".rt/jobs\""),
    ("security.native", "\"allow\""),
    ("observability.traces", "true"),
    ("security.headers", "true"),
    ("security.hsts", "\"8760h\""),
    ("security.frame", "\"sameorigin\""),
    ("content.allow_html", "false"),
    ("server.pin", "true"),
    ("server.steer", "\"hash\""),
    ("server.task_quota", "\"500us\""),
    ("server.stall_threshold", "\"50ms\""),
    ("limits.body", "\"1MiB\""),
    ("limits.headers", "\"64KiB\""),
    ("limits.header_count", "100"),
    ("limits.request_timeout", "\"30s\""),
    ("limits.header_timeout", "\"5s\""),
    ("limits.idle_timeout", "\"75s\""),
    ("limits.h2_streams", "100"),
    ("limits.h2.resets_per_second", "100"),
    ("limits.h2.pings_per_second", "10"),
    ("limits.h2.settings_per_second", "10"),
    ("limits.h2.window_updates_per_second", "1000"),
    ("limits.h2.other_frames_per_second", "100"),
    ("limits.h2.hpack_table", "\"4KiB\""),
    ("limits.multipart_parts", "100"),
    ("limits.multipart_files", "10"),
    ("limits.regex_max_steps", "1000000"),
    ("log.level", "\"info\""),
    ("log.output", "\"stdout\""),
    ("log.requests", "true"),
    ("comptime.timeout", "\"30s\""),
    ("comptime.memory", "\"2GiB\""),
    ("observability.health", "\"/_rt/health\""),
    ("observability.live", "\"/_rt/live\""),
    ("observability.metrics", "\"/_rt/metrics\""),
    ("observability.profiling", "false"),
    ("observability.config", "false"),
    ("observability.rum", "false"),
    ("observability.rum.sample", "0.1"),
    ("observability.errors.format", "\"sentry\""),
    ("telemetry.protocol", "\"http/protobuf\""),
    ("telemetry.sampler", "\"parent\""),
    ("telemetry.ratio", "1"),
    ("telemetry.export_interval", "\"5s\""),
    ("shutdown.delay", "\"0s\""),
    ("shutdown.drain", "\"30s\""),
    ("gc.heap_growth", "1.0"),
    ("gc.min_threshold", "\"8MiB\""),
    ("gc.slice", "\"1ms\""),
    ("gc.arena_block", "\"64KiB\""),
    ("blocking.queue", "1024"),
    ("tls.ca", "\"letsencrypt\""),
    ("build.fonts.keep", "[\"U+0020-007E\"]"),
    ("workspace.allow_cycles", "false"),
    ("dependencies.policy.require_provenance", "false"),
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
    is_database
        || matches!(path, "tls.storage_key" | "tls.ca_account_key" | "cache.cdn_purge")
        || matches!(path, "telemetry.otlp_endpoint" | "observability.errors.endpoint")
}

impl Kind {
    /// What the key takes, for a message: `` `server.port` is a number from 0 to 65535 ``.
    #[must_use]
    pub fn name(self) -> String {
        match self {
            Self::Text | Self::Prose | Self::Name | Self::Version => "a text".to_owned(),
            Self::Switch => "true or false".to_owned(),
            Self::Factor => "a number above 0".to_owned(),
            Self::Number(from, to) => format!("a number from {from} to {to}"),
            Self::Host => "an IP address, or \"localhost\"".to_owned(),
            Self::Size => "a size such as \"64KiB\", or a number of bytes".to_owned(),
            Self::Duration => "a duration such as \"30s\"".to_owned(),
            Self::Levels => "a level such as \"info\", or several such as \"info,rt:sql=debug\"".to_owned(),
            Self::Word(words) => format!("one of {}", quoted(words)),
            Self::PathOrOff => "a path, or false to turn it off".to_owned(),
            Self::PolicyOrOff => "a policy, or false to turn it off".to_owned(),
            Self::DurationOrOff => "a duration such as \"30s\", or false to turn it off".to_owned(),
            Self::Frame => format!("one of {}, a list of origins, or false to turn it off", quoted(&FRAMES)),
            Self::Texts => "a list of texts".to_owned(),
            Self::CharacterRanges => "a list of ranges of characters such as \"U+0020-007E\"".to_owned(),
            Self::MediaTypes => "a list of types of content such as \"image/png\"".to_owned(),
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
            | (Self::Prose | Self::Source, Value::String(_))
            | (Self::Source, Value::Table(_))
            | (Self::Switch, Value::Boolean(_))
            | (Self::PathOrOff | Self::PolicyOrOff | Self::DurationOrOff | Self::Frame, Value::Boolean(false)) => {
                Ok(())
            }
            (Self::Factor, Value::Integer(n)) => reason(*n > 0, || format!("is {n}; it is above 0")),
            (Self::Factor, Value::Float(n)) => reason(*n > 0.0 && n.is_finite(), || format!("is {n}; it is above 0")),
            (Self::Number(from, to), Value::Integer(n)) => {
                reason((from..=to).contains(n), || format!("is {n}; it goes from {from} to {to}"))
            }
            (Self::Size, Value::Integer(n)) => reason(*n >= 0, || format!("is {n}; a size is not negative")),
            (kind, Value::String(text)) => kind.check_text(text),
            (Self::Frame, Value::Array(items)) if items.is_empty() => {
                Err(Some("is an empty list; \"deny\" is for no page".to_owned()))
            }
            (
                Self::Frame | Self::Texts | Self::Blocks | Self::MediaTypes | Self::CharacterRanges,
                Value::Array(items),
            ) => {
                ok(items.iter().all(|item| matches!(item.value, Value::String(_))))?;
                let texts = items.iter().filter_map(|item| match &item.value {
                    Value::String(text) => Some(text.as_str()),
                    _ => None,
                });
                self.check_items(texts)
            }
            (Self::Rules(is_rewrite), Value::Array(items)) => {
                ok(items.iter().all(|item| matches!(item.value, Value::Table(_))))?;
                routing::problem(value, is_rewrite).map_or(Ok(()), |problem| Err(Some(problem)))
            }
            _ => Err(None),
        }
    }

    /// The same for a text.
    fn check_text(self, text: &str) -> Result<(), Option<String>> {
        let (is_right, rule) = match self {
            Self::Name => (is_name(text), NAME_RULE.to_owned()),
            Self::Version => {
                (Version::parse(text).is_some(), "a version has three numbers, as in \"1.0.0\"".to_owned())
            }
            Self::Host => (host(text).is_some(), "it is an IP address or \"localhost\"".to_owned()),
            Self::Size => (size(text).is_some(), "a size is a number with B, KiB, MiB or GiB".to_owned()),
            Self::Duration | Self::DurationOrOff => {
                (duration(text).is_some(), "a duration is a number with us, ms, s, m or h".to_owned())
            }
            Self::PolicyOrOff => {
                let is_policy = !text.is_empty() && text.bytes().all(|byte| matches!(byte, b' '..=b'~'));
                return reason(is_policy, || format!("is {text:?}; a policy is one line of ASCII"));
            }
            Self::Word(words) => (words.contains(&text), format!("it is one of {}", quoted(words))),
            Self::Frame => (FRAMES.contains(&text), format!("it is one of {}, or a list of origins", quoted(&FRAMES))),
            // The program has each of its settings in a line.
            Self::Text => return reason(is_line(text), || format!("is {text:?}; {LINE_RULE}")),
            Self::PathOrOff if !is_line(text) => (false, LINE_RULE.to_owned()),
            Self::PathOrOff => (text.starts_with('/'), "a path starts with /".to_owned()),
            Self::BasePath => {
                let is_path = text.starts_with('/') && !text.ends_with('/') && !text.contains(BESIDES_A_PATH);
                (text.is_empty() || is_path, "it is a path such as \"/app\"".to_owned())
            }
            Self::Levels => return levels(text),
            _ => return Err(None),
        };
        reason(is_right, || format!("is \"{text}\"; {rule}"))
    }

    /// The same for the texts of a list.
    fn check_items<'t>(self, mut texts: impl Iterator<Item = &'t str>) -> Result<(), Option<String>> {
        let (is_right, what): (fn(&str) -> bool, _) = match self {
            Self::Texts => (is_line, LINE_RULE),
            Self::Frame => (is_origin, "an origin is such as \"https://partner.example\", without a path"),
            Self::Blocks => (is_block, "a block is an address and its prefix"),
            Self::MediaTypes => (is_media_type, "a type of content is such as \"image/png\", in lower case"),
            Self::CharacterRanges => (
                |text| character_range(text).is_some(),
                "a range is a character such as \"U+20AC\", or two with a hyphen",
            ),
            _ => return Ok(()),
        };
        let wrong = texts.find(|text| !is_right(text));
        wrong.map_or(Ok(()), |text| Err(Some(format!("has {text:?}; {what}"))))
    }
}

const LINE_RULE: &str = "a text has one line";

/// Whether a text has neither ends of line nor other control characters.
fn is_line(text: &str) -> bool {
    !text.contains(char::is_control)
}

/// Whether a text is the origin of a page, which may have `*` in place of the first part of its name.
fn is_origin(text: &str) -> bool {
    let host = |rest: &str| {
        let (name, port) = rest.split_once(':').map_or((rest, None), |(name, port)| (name, Some(port)));
        let name = name.strip_prefix("*.").unwrap_or(name);
        let is_label = |label: &str| {
            !label.is_empty()
                && label.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        };
        name.split('.').all(is_label) && port.is_none_or(|port| port.parse::<u16>().is_ok_and(|port| port > 0))
    };
    ["https://", "http://"].into_iter().any(|scheme| text.strip_prefix(scheme).is_some_and(host))
}

/// Whether a text is a type of content without parameters (RFC 6838, 4.2).
fn is_media_type(text: &str) -> bool {
    let is_name = |name: &str| {
        name.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
            && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"!#$&-^_.+".contains(&b))
    };
    text.split_once('/').is_some_and(|(kind, name)| is_name(kind) && is_name(name))
}

/// What is wrong with the levels of the log, as `RT_LOG` has them.
fn levels(text: &str) -> Result<(), Option<String>> {
    // The level of a part is after the name of its module, when it has one.
    let level = |part: &str| part.rsplit_once('=').map_or(part, |(_, level)| level).trim().to_ascii_lowercase();
    let wrong = text.split(',').map(level).find(|level| !LEVELS.contains(&level.as_str()));
    wrong.map_or(Ok(()), |level| Err(Some(format!("has \"{level}\"; a level is one of {}", quoted(LEVELS)))))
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

/// Reads a range of characters as `unicode-range` of CSS has it: `U+20AC` or `U+0400-04FF`.
#[must_use]
pub fn character_range(text: &str) -> Option<RangeInclusive<char>> {
    let digits = text.strip_prefix("U+").or_else(|| text.strip_prefix("u+"))?;
    let (first, last) = digits.split_once('-').unwrap_or((digits, digits));
    let character = |digits: &str| {
        let is_right = (1..=6).contains(&digits.len()) && digits.bytes().all(|byte| byte.is_ascii_hexdigit());
        char::from_u32(u32::from_str_radix(digits, 16).ok().filter(|_| is_right)?)
    };
    let (first, last) = (character(first)?, character(last)?);
    (first <= last).then_some(first..=last)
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
