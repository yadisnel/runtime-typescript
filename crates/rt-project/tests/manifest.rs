//! `rt.toml`: what a right manifest gives, and the diagnostic of each thing wrong, at its place.

use rt_project::manifest::{Manifest, read};
use rt_project::schema::{DEFAULTS, SCHEMA, character_range, duration, size};
use rtc_diag::{Report, Source, terminal};

const PACKAGE: &str = "[package]\nname = \"app\"\nversion = \"1.0.0\"\n";

fn manifest(text: &str) -> Manifest {
    read(text, 0).unwrap_or_else(|found| panic!("{found:?}"))
}

/// Each diagnostic of a manifest after the package: its message with its help, and the text it marks.
fn wrong(rest: &str) -> Vec<(String, String)> {
    let text = format!("{PACKAGE}{rest}");
    let found = read(&text, 0).expect_err("a wrong manifest");
    found
        .into_iter()
        .map(|d| {
            assert_eq!(d.code, "project::manifest");
            let span = d.primary.expect("a place").span;
            let help = d.help.map(|h| format!("; {h}")).unwrap_or_default();
            (d.message + &help, text[span.start as usize..span.end as usize].to_owned())
        })
        .collect()
}

fn only(rest: &str) -> (String, String) {
    let mut found = wrong(rest);
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

#[test]
fn a_misspelled_key_is_reported_with_the_right_one() {
    let text = format!("{PACKAGE}\n[server]\nprot = 8080\n");
    let found = read(&text, 0).expect_err("a wrong key");
    let shown = terminal::render(&Report::new(found), &[Source::project("rt.toml", text)], false);
    let expected = "\
error[project::manifest]: `[server]` has no key `prot`
 --> rt.toml:6:1
  |
6 | prot = 8080
  | ^^^^
  |
  = help: did you mean \"port\"?

1 error
";
    assert_eq!(shown, expected);
}

#[test]
fn a_right_manifest_gives_its_values() {
    let text = r#"
[package]
name = "my-app"
version = "1.2.3-beta.1+7"
exports = { "." = "src/mod.ts" }
[server]
port = 80
steer = "cpu"
[build]
deny_warnings = true
[limits]
body = "8MiB"
headers = 100
request_timeout = "30s"
h2 = { resets_per_second = 100 }
[features]
rtx = false
[database.main]
url = "postgres://x"
[dependencies]
acme = "1"
other = { path = "../other" }
[observability]
health = false
live = "/live"
allow = ["10.0.0.0/8", "::1/128"]
[tls]
mode = "auto"
[i18n]
default = "es"
locales = ["es", "en-GB"]
[[redirects]]
source = "/a"
destination = "/b"
"#;
    let manifest = manifest(text);
    assert_eq!(manifest.text("package.name"), "my-app");
    assert_eq!(manifest.text("database.main.url"), "postgres://x");
    assert!(manifest.on("build.deny_warnings"));
    assert!(!manifest.on("features.rtx"));
    assert!(!manifest.on("features.none"));
    assert_eq!(manifest.names("dependencies"), ["acme", "other"]);
    assert_eq!(manifest.names("crates"), Vec::<&str>::new());
    assert_eq!(manifest.texts("i18n.locales"), ["es", "en-GB"]);
    assert_eq!(manifest.texts("comptime.read"), Vec::<&str>::new());
    assert_eq!(manifest.texts("i18n.default"), Vec::<&str>::new());
    assert_eq!((manifest.text("package.license"), manifest.text("server.port.x")), ("", ""));
    assert!(manifest.get("").is_none());
}

#[test]
fn an_unknown_section_or_key_is_refused() {
    let found = |message: &str, place: &str| (message.to_owned(), place.to_owned());
    assert_eq!(only("[sever]\nport = 1\n"), found("`rt.toml` has no key `sever`; did you mean \"server\"?", "sever"));
    assert_eq!(only("[server]\nabcdef = 1\n"), found("`[server]` has no key `abcdef`", "abcdef"));
    assert_eq!(
        only("[database.main]\nuri = \"x\"\n"),
        found("`[database.main]` has no key `uri`; did you mean \"url\"?", "uri")
    );
}

#[test]
fn the_policy_of_the_dependencies_is_not_a_dependency() {
    let rest = |line: &str| format!("[dependencies.policy]\n{line}\n");
    assert!(read(&format!("{PACKAGE}{}", rest("require_provenance = true")), 0).is_ok());
    let kind = "`dependencies.policy.require_provenance` is true or false, and this is an integer";
    assert_eq!(only(&rest("require_provenance = 1")).0, kind);
    assert_eq!(only(&rest("path = \"../x\"")).0, "`[dependencies.policy]` has no key `path`");
}

#[test]
fn a_key_in_quotes_is_one_key() {
    let package = |exports: &str| format!("{PACKAGE}exports = {{ {exports} }}\n");
    let manifest = manifest(&package("\".\" = \"src/mod.ts\", \"./a.b\" = \"src/a.ts\""));
    assert_eq!(manifest.names("package.exports"), [".", "./a.b"]);
    let found = read(&package("\"./two\" = 2"), 0).expect_err("a wrong value");
    assert_eq!(found[0].message, "`package.exports.\"./two\"` is a text, and this is an integer");
}

#[test]
fn a_value_of_another_kind_says_what_the_key_of_the_server_takes() {
    says_what_the_key_takes(&[
        ("server", "port = \"80\"", "`server.port` is a number from 0 to 65535, and this is a string"),
        ("server", "port = 70000", "`server.port` is 70000; it goes from 0 to 65535"),
        ("server", "pin = 1", "`server.pin` is true or false, and this is an integer"),
        ("server", "hostname = true", "`server.hostname` is an IP address, or \"localhost\", and this is a boolean"),
        ("server", "hostname = \"web\"", "`server.hostname` is \"web\"; it is an IP address or \"localhost\""),
        (
            "log",
            "level = \"info,rt:sql=x\"",
            "`log.level` has \"x\"; a level is one of \"trace\", \"debug\", \"info\", \"warn\", \"error\", \"fatal\", \"off\"",
        ),
        ("server", "steer = \"x\"", "`server.steer` is \"x\"; it is one of \"hash\", \"cpu\""),
        ("server", "steer = 1", "`server.steer` is one of \"hash\", \"cpu\", and this is an integer"),
        ("limits", "body = \"8 MB\"", "`limits.body` is \"8 MB\"; a size is a number with B, KiB, MiB or GiB"),
        ("limits", "body = -1", "`limits.body` is -1; a size is not negative"),
        (
            "limits",
            "body = 1.5",
            "`limits.body` is a size such as \"64KiB\", or a number of bytes, and this is a float",
        ),
        (
            "limits",
            "idle_timeout = \"1d\"",
            "`limits.idle_timeout` is \"1d\"; a duration is a number with us, ms, s, m or h",
        ),
        ("limits", "idle_timeout = 5", "`limits.idle_timeout` is a duration such as \"30s\", and this is an integer"),
    ]);
}

#[test]
fn a_value_of_another_kind_says_what_the_key_of_another_table_takes() {
    says_what_the_key_takes(&[
        ("observability", "live = \"live\"", "`observability.live` is \"live\"; a path starts with /"),
        (
            "observability",
            "live = true",
            "`observability.live` is a path, or false to turn it off, and this is a boolean",
        ),
        (
            "observability",
            "allow = 1",
            "`observability.allow` is a list of address blocks such as \"10.0.0.0/8\", and this is an integer",
        ),
        (
            "build.fonts",
            "keep = \"U+41\"",
            "`build.fonts.keep` is a list of ranges of characters such as \"U+0020-007E\", and this is a string",
        ),
        (
            "build.fonts",
            "keep = [\"U+41\", \"latin\"]",
            "`build.fonts.keep` has \"latin\"; a range is a character such as \"U+20AC\", or two with a hyphen",
        ),
        (
            "storage",
            "inline_types = 1",
            "`storage.inline_types` is a list of types of content such as \"image/png\", and this is an integer",
        ),
        ("i18n", "locales = [1]", "`i18n.locales` is a list of texts, and this is an array"),
        ("dependencies", "a = 1", "`dependencies.a` is a version or a table, and this is an integer"),
    ]);
}

/// Checks the message of each table, line and message of `cases`.
fn says_what_the_key_takes(cases: &[(&str, &str, &str)]) {
    for (section, line, expected) in cases {
        assert_eq!(only(&format!("[{section}]\n{line}\n")).0, *expected);
    }
}

#[test]
fn an_address_block_has_an_address_and_a_prefix_it_can_have() {
    for block in ["10.0.0.0", "10.0.0.0/33", "::1/129", "10.0.0.0/x", "x/8"] {
        let expected = format!("`observability.allow` has \"{block}\"; a block is an address and its prefix");
        assert_eq!(only(&format!("[observability]\nallow = [\"{block}\"]\n")).0, expected);
    }
}

#[test]
fn the_pages_that_have_those_of_the_project_in_a_frame_are_origins() {
    let of = |value: &str| format!("[security]\nframe = {value}\n");
    for right in
        ["false", "\"deny\"", "[\"https://partner.example\", \"http://localhost:3000\", \"https://*.a.example\"]"]
    {
        assert!(read(&format!("{PACKAGE}{}", of(right)), 0).is_ok(), "{right}");
    }
    let wrong = [
        "partner.example",
        "https://",
        "https://a.example/",
        "https://a.example/b",
        "https://a.example:0",
        "https://a..example",
        "https://A.example",
        "https://a.*.example",
        "https://a.example; script-src *",
        "https://a.example,https://b.example",
        "*",
    ];
    for origin in wrong {
        let expected = format!(
            "`security.frame` has \"{origin}\"; an origin is such as \"https://partner.example\", without a path"
        );
        assert_eq!(only(&of(&format!("[\"{origin}\"]"))).0, expected);
    }
    assert_eq!(only(&of("[]")).0, "`security.frame` is an empty list; \"deny\" is for no page");
    let words = "`security.frame` is \"self\"; it is one of \"deny\", \"sameorigin\", or a list of origins";
    assert_eq!(only(&of("\"self\"")).0, words);
}

#[test]
fn a_type_of_content_has_two_names() {
    for wrong in ["image", "image/", "/png", "image/*", "Image/png", "image/png; q=1", "image/png,"] {
        let expected = format!(
            "`storage.inline_types` has \"{wrong}\"; a type of content is such as \"image/png\", in lower case"
        );
        assert_eq!(only(&format!("[storage]\ninline_types = [\"{wrong}\"]\n")).0, expected);
    }
}

#[test]
fn a_value_where_a_table_goes_is_refused() {
    let found = read(&format!("redirects = 1\nserver = 2\n{PACKAGE}"), 0).expect_err("two wrong kinds");
    let messages: Vec<&str> = found.iter().map(|d| d.message.as_str()).collect();
    let tables = "`redirects` is a list of tables, and this is an integer";
    assert_eq!(messages, [tables, "`server` is a table, and this is an integer"]);
}

#[test]
fn the_name_and_the_version_of_a_package_have_their_form() {
    let package = |name: &str, version: &str| {
        let found = read(&format!("[package]\nname = \"{name}\"\nversion = \"{version}\"\n"), 0);
        found.err().map(|found| found.into_iter().map(|d| d.message).collect::<Vec<String>>())
    };
    for version in ["0.0.0", "10.2.3", "1.0.0-rc.1", "1.0.0+build.5"] {
        assert_eq!(package("a1-b", version), None, "{version}");
    }
    for version in ["1.0", "1.0.0.0", "01.0.0", "1.x.0", "1.0.0-", "1.0.0-a..b", "1.0.0+a_b", ""] {
        let expected = format!("`package.version` is \"{version}\"; a version has three numbers, as in \"1.0.0\"");
        assert_eq!(package("a", version), Some(vec![expected]));
    }
    for name in ["App", "1app", "my_app", ""] {
        let expected = format!(
            "`package.name` is \"{name}\"; a name has lowercase letters, digits and hyphens, and starts with a letter"
        );
        assert_eq!(package(name, "1.0.0"), Some(vec![expected]));
    }
}

#[test]
fn a_package_has_a_name_and_a_version_unless_it_is_only_a_workspace() {
    let messages = |text: &str| -> Vec<String> {
        read(text, 0).expect_err("a wrong manifest").into_iter().map(|d| d.message).collect()
    };
    assert_eq!(messages(""), ["`rt.toml` has no `[package]`"]);
    assert_eq!(messages("[package]\n"), ["`[package]` has no `name`", "`[package]` has no `version`"]);
    assert_eq!(messages("package = 1\n"), ["`package` is a table, and this is an integer"]);
    assert!(read("[workspace]\nmembers = [\"a\"]\n", 0).is_ok());
}

#[test]
fn a_syntax_error_is_reported_before_the_keys() {
    let found = wrong("[server\nprot = 1\n");
    assert!(!found.is_empty());
    assert!(found.iter().all(|(message, _)| !message.contains("prot")), "{found:?}");
}

#[test]
fn sizes_and_durations_have_their_units() {
    let sizes = [size("1B"), size("64KiB"), size("2 MiB"), size("1GiB")];
    assert_eq!(sizes, [1, 65_536, 2_097_152, 1_073_741_824].map(Some));
    assert_eq!([size("64"), size("KiB"), size("1.5MiB"), size("99999999999999GiB")], [None; 4]);
    let durations = [duration("5us"), duration("2ms"), duration("30s"), duration("1m"), duration("1h")];
    assert_eq!(durations, [5, 2_000, 30_000_000, 60_000_000, 3_600_000_000].map(Some));
    assert_eq!([duration("30"), duration("1d"), duration("")], [None; 3]);
}

#[test]
fn the_schema_has_the_keys_of_the_contract() {
    let contract = include_str!("../../../contracts/manifest-schema.md");
    let first_cells = contract.lines().filter_map(|line| line.strip_prefix("| ")?.split(" | ").next());
    let named = first_cells.flat_map(|cell| cell.split('`').skip(1).step_by(2)).map(|key| key.trim_matches(['[', ']']));
    let mut section = String::new();
    let mut seen = 0;
    let mut missing: Vec<String> = Vec::new();
    for key in named {
        seen += 1;
        // After `package.description`, `license` is short for `package.license`.
        let whole = key.contains('.') || SCHEMA.iter().any(|(rule, _)| rule.split('.').next() == Some(key));
        let full = if whole { key.to_owned() } else { format!("{section}.{key}") }.replace("<name>", "*");
        section = full.split('.').next().unwrap_or_default().to_owned();
        let start = format!("{}.", full.trim_end_matches(".*"));
        if !SCHEMA.iter().any(|(rule, _)| *rule == full || rule.starts_with(&start)) {
            missing.push(full);
        }
    }
    assert!(seen > 0, "the contract has no table of keys");
    assert!(missing.is_empty(), "the schema lacks {missing:?}");
}

#[test]
fn a_default_is_a_right_value_and_the_one_of_the_contract() {
    let contract = include_str!("../../../contracts/manifest-schema.md");
    for (key, value) in DEFAULTS {
        let (table, name) = key.split_once('.').expect("a table and a key");
        let package = "[package]\nname = \"a\"\nversion = \"1.0.0\"\n";
        assert!(read(&format!("{package}[{table}]\n{name} = {value}\n"), 0).is_ok(), "{key} = {value}");
        let row = contract.lines().find(|line| line.contains(&format!("`{key}`"))).expect("a row of the contract");
        let plain = value.trim_matches('"');
        assert!(row.split(" | ").nth(2).is_some_and(|cell| cell.contains(plain)), "{key} = {value}: {row}");
    }
}

#[test]
fn every_value_that_the_contract_gives_to_an_absent_key_is_a_default() {
    let contract = include_str!("../../../contracts/manifest-schema.md");
    let rows = contract.lines().filter_map(|line| line.strip_prefix("| `")?.strip_suffix(" |"));
    let mut lacking = Vec::new();
    for row in rows {
        let (key, rest) = row.split_once('`').expect("a key");
        let cell = rest.rsplit(" | ").next().expect("a default");
        // `true` is a value of TOML, and `none` or `twice the cores` say what happens.
        let is_value = rt_toml::tree::parse(&format!("a = {}", cell.replace('`', ""))).is_ok();
        if is_value && !DEFAULTS.iter().any(|(name, _)| *name == key) {
            lacking.push(key);
        }
    }
    assert!(lacking.is_empty(), "{lacking:?}");
}

#[test]
fn a_rule_that_cannot_be_followed_is_refused() {
    let redirects = |rule: &str| only(&format!("[[redirects]]\n{rule}\n")).0;
    let paths = [
        ("destination = \"/b\"", "has a rule without `source`"),
        ("source = \"/a\"", "has the source \"/a\" without `destination`"),
        ("source = 1", "has a rule whose `source` is an integer"),
        ("from = \"/a\"", "has a rule with the key `from`, which is none of its own"),
        (
            "source = \"a\"\ndestination = \"/b\"",
            "has the source \"a\"; it is a path, which starts with / and has no query",
        ),
        (
            "source = \"/:a*/b\"\ndestination = \"/b\"",
            "has the source \"/:a*/b\"; a parameter is :name, or :name* at the end",
        ),
        (
            "source = \"/x:a\"\ndestination = \"/b\"",
            "has the source \"/x:a\"; a parameter is :name, or :name* at the end",
        ),
        ("source = \"/:a/:a\"\ndestination = \"/b\"", "has the source \"/:a/:a\", with the parameter :a twice"),
        (
            "source = \"/a\"\ndestination = \"//b\"",
            "has the destination \"//b\"; it is a path, or a URL of http or https",
        ),
        (
            "source = \"/a\"\ndestination = \"javascript:x\"",
            "has the destination \"javascript:x\"; it is a path, or a URL of http or https",
        ),
        (
            "source = \"/:a\"\ndestination = \"/:b\"",
            "has the destination \"/:b\", whose parameter :b is not in the source",
        ),
    ];
    for (rule, problem) in paths {
        assert_eq!(redirects(rule), format!("`redirects` {problem}"));
    }
    let conditions = [
        ("type = \"ip\"", "of type \"ip\"; it is one of host, header, cookie, query"),
        ("type = \"host\"", "of type \"host\" without `value`"),
        ("type = \"header\", name = \"x\"", "of type \"header\" with a wrong `name`"),
    ];
    for (condition, problem) in conditions {
        let rule = format!("source = \"/a\"\ndestination = \"/b\"\nhas = [{{ {condition} }}]");
        assert_eq!(redirects(&rule), format!("`redirects` has a condition {problem}"));
    }
}

#[test]
fn a_rewrite_goes_to_the_application_or_to_another_server() {
    let rewrite = |to: &str| format!("[[rewrites]]\nsource = \"/a/:id\"\ndestination = \"{to}\"\n{PACKAGE}");
    for to in
        ["/b", "https://b.example", "http://b.example:8080/x/:id?y=:id", "http://127.0.0.1:1/", "https://[::1]:81/"]
    {
        assert!(read(&rewrite(to), 0).is_ok(), "{to}");
    }
    let right = "a path of the application, or a URL of http or https with a host and no user";
    for to in [
        "ftp://b.example/",
        "file:///etc/passwd",
        "b.example/a",
        "HTTP:/a",
        "https://",
        "https:///a",
        "https://:80/",
        "https://u:p@b.example/",
        "https://u@b.example/",
        "https://:id/",
        "https://:id.b.example/",
        "https://b.example:id/",
        "https://b.example:0/",
        "https://b.example:65536/",
        "https://b.example:+1/",
        "https://b.example?x",
        "https://b.*/",
        "https://[::1/",
        "https://[b]/",
        "https://b.example/a b",
    ] {
        let found = only(&format!("[[rewrites]]\nsource = \"/a/:id\"\ndestination = \"{to}\"\n")).0;
        assert_eq!(found, format!("`rewrites` has the destination \"{to}\"; a rewrite goes to {right}"));
    }
    let unknown = "[[rewrites]]\nsource = \"/a\"\ndestination = \"https://b.example/:id\"\n";
    let problem = "whose parameter :id is not in the source";
    assert_eq!(only(unknown).0, format!("`rewrites` has the destination \"https://b.example/:id\", {problem}"));
}

#[test]
fn a_base_path_is_a_path() {
    let base = "`routing.base_path` is \"/app/\"; it is a path such as \"/app\"";
    assert_eq!(only("[routing]\nbase_path = \"/app/\"\n").0, base);
}

#[test]
fn the_boundaries_name_layers_that_exist() {
    let layers = "\n[boundaries]\nlayers = [{ name = \"domain\", path = \"src/domain/**\" }]\nrules = ";
    let rule = |text: &str| only(&format!("{layers}[{text}]\n")).0;
    let unknown = "names the layer `infra`, and the layers are: domain";
    assert_eq!(rule("{ from = \"infra\", deny = [\"rt:sql\"] }"), format!("`boundaries` {unknown}"));
    assert_eq!(rule("{ from = \"domain\", allow = [\"infra\"] }"), format!("`boundaries` {unknown}"));
    let both = "`boundaries` needs `allow` or `deny` in each rule, and not both";
    assert_eq!(rule("{ from = \"domain\" }"), both);
    assert_eq!(rule("{ from = \"domain\", allow = [], deny = [] }"), both);
    assert_eq!(rule("{ from = \"domain\", deny = \"rt:sql\" }"), "`boundaries` has a list of texts in each rule");
    let (message, marked) = only("\n[workspace.boundaries]\nlayers = []\n");
    assert_eq!(
        (message.as_str(), marked.as_str()),
        ("`workspace.boundaries` has no key `layers` there; it has `rules`", "layers")
    );

    let right = format!("{PACKAGE}{layers}[{{ from = \"domain\", allow = [\"domain\", \"rt:*\", \"dates\"] }}]\n");
    let read = manifest(&(right + "\n[dependencies]\ndates = \"1\"\n"));
    let boundaries = read.packages.boundaries;
    assert_eq!((boundaries.layers.len(), boundaries.rules[0].place.as_str()), (1, "7"));
}

#[test]
fn a_package_says_the_files_that_it_publishes() {
    let read = manifest(&PACKAGE.replace("version", "include = [\"src/**\", \"data/*.json\"]\nversion"));
    assert_eq!(read.packages.include.as_deref(), Some(&["src/**".to_owned(), "data/*.json".to_owned()][..]));
    assert_eq!(manifest(PACKAGE).packages.include, None);
}

#[test]
fn a_range_of_characters_is_written_as_in_a_style_sheet() {
    assert_eq!(character_range("U+20AC"), Some('€'..='€'));
    assert_eq!(character_range("u+0400-04FF"), Some('\u{400}'..='\u{4FF}'));
    for wrong in ["", "20AC", "U+", "U+-41", "U+41-", "U+42-41", "U+D800", "U+110000", "U+4?", "U++41", "U+0000041"] {
        assert_eq!(character_range(wrong), None, "{wrong}");
    }
}
