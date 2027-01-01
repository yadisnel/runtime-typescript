//! What `rt.toml` sets for the program when it runs (`contracts/program-object.md`): a line `key=value` for each key
//! that the project gives, with the sizes in bytes and the times in microseconds. The executable carries it.

use std::fmt::Write as _;

use rt_toml::tree::{Item, Value};

use crate::manifest::Manifest;
use crate::routing;
use crate::schema::{Kind, SCHEMA, duration, host, size};

/// The tables and the keys of `rt.toml` that the runtime reads.
const TABLES: [&str; 19] = [
    "server.",
    "limits.",
    "gc.",
    "blocking.",
    "shutdown.",
    "database.migrate",
    "cache.",
    "jobs.",
    "log.",
    "observability.",
    "telemetry.",
    "security.headers",
    "security.csp",
    "security.hsts",
    "security.frame",
    "storage.inline_types",
    "i18n.routing",
    "tls.",
    "http.client.",
];

/// The value as the runtime reads it. The manifest has checked it against the schema.
fn text(kind: Kind, value: &Value) -> Option<String> {
    match (kind, value) {
        (Kind::Size, Value::String(text)) => size(text).map(|bytes| bytes.to_string()),
        (Kind::Duration | Kind::DurationOrOff, Value::String(text)) => duration(text).map(|time| time.to_string()),
        // An empty list is not the same as none, which leaves the usual types.
        (Kind::MediaTypes, Value::Array(items)) if items.is_empty() => Some(",".to_owned()),
        (Kind::Frame | Kind::Blocks | Kind::MediaTypes, Value::Array(items)) => Some(between_commas(items)),
        (Kind::Host, Value::String(text)) => host(text).map(|host| host.to_string()),
        (_, Value::String(text)) => Some(text.clone()),
        (_, Value::Integer(number)) => Some(number.to_string()),
        (_, Value::Float(number)) => Some(number.to_string()),
        (_, Value::Boolean(is_on)) => Some(is_on.to_string()),
        (Kind::Texts, Value::Array(texts)) => {
            Some(texts.iter().filter_map(|item| text(Kind::Text, &item.value)).collect::<Vec<_>>().join(","))
        }
        _ => None,
    }
}

/// The texts of a list, none of which has a comma.
fn between_commas(items: &[Item]) -> String {
    let texts = items.iter().filter_map(|item| match &item.value {
        Value::String(text) => Some(text.as_str()),
        _ => None,
    });
    texts.collect::<Vec<_>>().join(",")
}

/// The keys of `manifest` that `key` of the schema is for: as many as names it has where the key says `*`.
fn keys<'m>(manifest: &'m Manifest, key: &str) -> Vec<(String, &'m Value)> {
    let Some((table, rest)) = key.split_once(".*") else {
        return manifest.get(key).map(|value| (key.to_owned(), value)).into_iter().collect();
    };
    let Some(Value::Table(named)) = manifest.get(table) else { return Vec::new() };
    let value = |item: &'m Item| match &item.value {
        // The name of a table may have a dot, so what it has is not asked for with a path.
        Value::Table(own) => own.get(rest.trim_start_matches('.')).map(|item| &item.value),
        value => rest.is_empty().then_some(value),
    };
    let of_each = named.iter().filter_map(|(key, item)| Some((format!("{table}.{}{rest}", key.name), value(item)?)));
    of_each.collect()
}

/// The settings of the program of `manifest`; empty when it sets none.
#[must_use]
pub fn of(manifest: &Manifest) -> String {
    let read = SCHEMA.iter().filter(|(key, _)| TABLES.iter().any(|table| key.starts_with(table)));
    let named = read.flat_map(|(key, kind)| keys(manifest, key).into_iter().map(|(key, value)| (key, *kind, value)));
    let set = named.filter_map(|(key, kind, value)| {
        let value = text(kind, value)?;
        Some((key, value))
    });
    set.fold(String::new(), |mut out, (key, value)| {
        let _ = writeln!(out, "{key}={value}");
        out
    }) + &routing::settings(manifest)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::fs;
    use std::path::Path;

    use super::{TABLES, of};
    use crate::manifest::read;
    use crate::schema::SCHEMA;

    fn settings(text: &str) -> String {
        of(&read(&format!("[package]\nname = \"a\"\nversion = \"1.0.0\"\n{text}"), 0).expect("a right manifest"))
    }

    #[test]
    fn only_what_the_project_sets_for_the_runtime_is_there() {
        assert_eq!(settings("[build]\ncache_size = \"1GiB\""), "");
        assert_eq!(settings("[server]\nport = 8080"), "server.port=8080\n");
        let paths = "[observability]\nhealth = \"/ready\"\nlive = false\nallow = [\"10.0.0.0/8\", \"::1/128\"]";
        let expected =
            "observability.health=/ready\nobservability.live=false\nobservability.allow=10.0.0.0/8,::1/128\n";
        assert_eq!(settings(paths), expected);
        let jobs = "[jobs]\ncatch_up = \"latest\"\nstorage = \"/var/lib/app\"";
        assert_eq!(settings(jobs), "jobs.catch_up=latest\njobs.storage=/var/lib/app\n");
        assert_eq!(settings("[database]\nurl = \"sqlite:a\"\nmigrate = true"), "database.migrate=true\n");
        let proxies = "[server]\ntrust_proxy = [\"10.0.0.0/8\", \"::1/128\"]";
        assert_eq!(settings(proxies), "server.trust_proxy=10.0.0.0/8,::1/128\n");
    }

    /// The names between quotes after each `call(` of the modules of `folder`.
    fn asked(folder: &Path, call: &str, out: &mut BTreeSet<String>) {
        for entry in fs::read_dir(folder).expect("a folder of the library").flatten() {
            let path = entry.path();
            if path.is_dir() {
                asked(&path, call, out);
            } else if path.extension().is_some_and(|extension| extension == "ts") {
                let text = fs::read_to_string(&path).expect("a module");
                out.extend(text.split(call).skip(1).filter_map(|rest| Some(rest.split_once('"')?.0.to_owned())));
            }
        }
    }

    #[test]
    fn the_program_has_each_setting_that_the_library_reads() {
        let mut names = BTreeSet::new();
        for call in ["programSetting(\"", "blocksOf(\"", "timeOf(\""] {
            asked(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../std"), call, &mut names);
        }
        assert!(names.contains("http.client.deny") && names.contains("jobs.leader"), "{names:?}");
        let of_project = names.iter().filter(|name| SCHEMA.iter().any(|(key, _)| key == name));
        let lost: Vec<&String> = of_project
            .filter(|name| {
                !name.starts_with("routing.")
                    && *name != "package.version"
                    && !TABLES.iter().any(|table| name.starts_with(table))
            })
            .collect();
        assert_eq!(lost, Vec::<&String>::new());
        let blocks = "[http.client]\nallow = [\"10.0.0.0/8\", \"::1/128\"]\ndeny = [\"192.0.2.0/24\"]";
        assert_eq!(settings(blocks), "http.client.allow=10.0.0.0/8,::1/128\nhttp.client.deny=192.0.2.0/24\n");
    }

    #[test]
    fn the_values_are_in_the_units_of_the_runtime() {
        let text = "[server]\nhostname = \"localhost\"\npin = false\nstall_threshold = \"25ms\"\n\
                    [limits]\nbody = \"2MiB\"\nheaders = 4096\n[limits.h2]\nhpack_table = \"0B\"\n\
                    [gc]\nheap_growth = 1.5\n[blocking]\nthreads = 3";
        let expected = "server.hostname=127.0.0.1\nserver.pin=false\nserver.stall_threshold=25000\n\
                        limits.body=2097152\nlimits.headers=4096\nlimits.h2.hpack_table=0\ngc.heap_growth=1.5\n\
                        blocking.threads=3\n";
        assert_eq!(settings(text), expected);
    }

    #[test]
    fn the_names_of_a_list_are_separated_by_commas() {
        let text = "[log]\nlevel = \"warn,rt:sql=debug\"\nredact = [\"pin\", \"iban\"]\nrequests = false";
        let expected = "log.level=warn,rt:sql=debug\nlog.redact=pin,iban\nlog.requests=false\n";
        assert_eq!(settings(text), expected);
    }

    #[test]
    fn each_profile_of_the_cache_has_its_times() {
        let text = "[cache]\nmax_bytes = \"1MiB\"\n[cache.profiles.news]\nstale = \"5s\"\nexpire = \"1h\"\n\
                    [cache.profiles.prices]\nrevalidate = \"1m\"";
        let expected = "cache.max_bytes=1048576\ncache.profiles.news.stale=5000000\n\
                        cache.profiles.prices.revalidate=60000000\ncache.profiles.news.expire=3600000000\n";
        assert_eq!(settings(text), expected);
    }

    #[test]
    fn the_name_of_a_profile_may_have_a_dot_and_no_text_adds_a_line() {
        let text = "[cache.profiles.\"news.short\"]\nstale = \"5s\"";
        assert_eq!(settings(text), "cache.profiles.news.short.stale=5000000\n");
        for text in [
            "[telemetry]\nservice_name = \"shop\\nserver.port=1\"",
            "[log]\nredact = [\"pin\\r\"]",
            "[observability]\nhealth = \"/a\\nb\"",
        ] {
            let text = format!("[package]\nname = \"a\"\nversion = \"1.0.0\"\n{text}");
            let found = read(&text, 0).expect_err("a wrong manifest");
            assert!(found[0].message.contains("a text has one line"), "{found:?}");
        }
        assert_eq!(settings("description = \"Two\\nlines\""), "");
    }

    #[test]
    fn the_end_of_the_process_goes_to_the_runtime() {
        let text = "[shutdown]\ndelay = \"5s\"\ndrain = \"1m\"";
        let expected = "shutdown.delay=5000000\nshutdown.drain=60000000\n";
        assert_eq!(settings(text), expected);
    }

    #[test]
    fn no_type_that_a_browser_shows_is_not_the_usual_types() {
        assert_eq!(settings("[storage]"), "");
        let types = "[storage]\ninline_types = [\"image/png\", \"application/pdf\"]";
        assert_eq!(settings(types), "storage.inline_types=image/png,application/pdf\n");
        assert_eq!(settings("[storage]\ninline_types = []"), "storage.inline_types=,\n");
    }

    #[test]
    fn a_protection_that_is_off_is_a_setting_too() {
        let text =
            "[security]\nnative = \"deny\"\nheaders = true\ncsp = \"default-src 'self'\"\nhsts = \"1h\"\nframe = false";
        let expected = "security.headers=true\nsecurity.csp=default-src 'self'\nsecurity.hsts=3600000000\n\
                        security.frame=false\n";
        assert_eq!(settings(text), expected);
    }

    #[test]
    fn the_origins_of_a_frame_go_between_commas() {
        let text = "[security]\nframe = [\"https://a.example\", \"https://b.example\"]";
        assert_eq!(settings(text), "security.frame=https://a.example,https://b.example\n");
    }

    #[test]
    fn the_rules_of_the_paths_go_in_the_order_of_the_server() {
        let text = "[routing]\nbase_path = \"/app\"\ntrailing_slash = \"never\"\n\
                    [[rewrites]]\nsource = \"/api/:v/users\"\ndestination = \"/users?api=:v\"\n\
                    [[redirects]]\nsource = \"/a\"\ndestination = \"/b\"\npermanent = true\n\
                    has = [{ type = \"host\", value = \"old.example\" }, { type = \"cookie\", key = \"x\", value = \"1\" }]\n\
                    [[redirects]]\nsource = \"/c/:p*\"\ndestination = \"https://d.example/:p*\"";
        let expected = "routing.base_path=/app\nrouting.trailing_slash=never\n\
                        routing.rules=permanent\u{1f}/a\u{1f}/b\u{1f}host\u{1d}old.example\u{1f}cookie\u{1d}x\u{1d}1\u{1e}\
                        temporary\u{1f}/c/:p*\u{1f}https://d.example/:p*\u{1e}\
                        rewrite\u{1f}/api/:v/users\u{1f}/users?api=:v\n";
        assert_eq!(settings(text), expected);
    }
}
