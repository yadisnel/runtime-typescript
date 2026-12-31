//! The manifest and the bill of materials.

#[path = "schema/mod.rs"]
mod schema;

use rt_json_core::Value;
use rt_names::{LINUX_ARM64, LINUX_X64};
use rtc_link::inputs::Libc;
use rtc_link::licenses;
use rtc_link::link::BUILD_ID_LEN;
use rtc_link::manifest::{Backend, Manifest, Mode};
use rtc_link::sbom::{Contents, Crate, Package, json_of};

fn manifest() -> Manifest {
    Manifest {
        name: "hello".to_owned(),
        version: "1.2.0".to_owned(),
        rt: "0.1.0".to_owned(),
        abi: 1,
        target: LINUX_X64,
        libc: Libc::Musl,
        mode: Mode::Development,
        backend: Backend::Cranelift,
        source_date: None,
        lock: None,
        features: Vec::new(),
        functions: Vec::new(),
    }
}

#[test]
fn the_manifest_has_the_fields_of_its_contract() {
    let contract = include_str!("../../../contracts/manifest.md");
    let table = contract.lines().skip_while(|line| !line.starts_with("| Field |")).skip(2);
    let rows = table.take_while(|line| line.starts_with('|')).filter_map(|row| row.split('|').nth(1));
    let documented: Vec<&str> = rows.flat_map(|cell| cell.split('`').skip(1).step_by(2)).collect();
    let json = rt_json_core::parse(manifest().json([0x0f; BUILD_ID_LEN]).as_bytes()).expect("JSON");
    let written: Vec<&str> = json.as_object().expect("an object").iter().map(|(key, _)| key).collect();
    assert_eq!(written, documented);
}

#[test]
fn the_text_of_a_manifest() {
    let id = "0f".repeat(BUILD_ID_LEN);
    assert_eq!(
        manifest().json([0x0f; BUILD_ID_LEN]),
        format!(
            r#"{{"name":"hello","version":"1.2.0","rt":"0.1.0","abi":1,"target":"linux-x64","libc":"musl","mode":"development","backend":"cranelift","build_id":"{id}","source_date":null,"lock_hash":null,"features":[],"functions":[]}}"#
        )
    );
    let release = Manifest {
        target: LINUX_ARM64,
        libc: Libc::Gnu,
        mode: Mode::Release,
        backend: Backend::Llvm,
        source_date: Some(1_782_000_000),
        lock: Some(b"version = 1\n".to_vec()),
        features: vec!["rtx".to_owned()],
        functions: vec!["a1".to_owned(), "b2".to_owned()],
        ..manifest()
    };
    let json = release.json([0; BUILD_ID_LEN]);
    let lock = rt_blake3::hash(b"version = 1\n").iter().map(|byte| format!("{byte:02x}")).collect::<Vec<_>>().concat();
    let expected =
        format!(r#""source_date":1782000000,"lock_hash":"{lock}","features":["rtx"],"functions":["a1","b2"]}}"#);
    assert!(json.ends_with(&expected), "{json}");
    assert!(json.contains(r#""target":"linux-arm64","libc":"gnu","mode":"release","backend":"llvm""#), "{json}");
}

fn contents() -> Contents<'static> {
    let (packages, crates, std_crates) = (&[], &[], &[]);
    Contents {
        name: "hello",
        version: "1.2.0",
        rt: "0.1.0",
        source_date: None,
        packages,
        crates,
        std_crates,
        libc: Libc::Musl,
    }
}

fn components(json: &str) -> Vec<Value> {
    let json = rt_json_core::parse(json.as_bytes()).expect("JSON");
    json.get("components").and_then(Value::as_array).expect("components").to_vec()
}

fn text<'v>(value: &'v Value, key: &str) -> &'v str {
    value.get(key).and_then(Value::as_str).unwrap_or_else(|| panic!("`{key}` is text"))
}

#[test]
fn a_bill_validates_against_the_schema_and_lists_everything() {
    let package = |name: &str, source: &str, license: Option<&str>| Package {
        name: name.to_owned(),
        version: "2.1.0".to_owned(),
        source: source.to_owned(),
        checksum: (!source.starts_with("path+")).then(|| "ab".repeat(32)),
        license: license.map(str::to_owned),
    };
    let packages = [
        package("fechas", "registry+https://registry.rt.invalid/fechas", Some("MIT")),
        package("@scope/tablas", "git+https://example.com/tablas#ab12", None),
        package("ui", "path+../ui", None),
    ];
    let crates = [Crate {
        name: "image".to_owned(),
        version: "0.25.0".to_owned(),
        checksum: "cd".repeat(32),
        license: Some("MIT OR Apache-2.0".to_owned()),
    }];
    let std_crates = ["rt-dwarf".to_owned()];
    let contents = Contents {
        packages: &packages,
        crates: &crates,
        std_crates: &std_crates,
        source_date: Some(1_782_000_000),
        ..contents()
    };
    let json = json_of(&contents);
    assert_eq!(schema::errors(&rt_json_core::parse(json.as_bytes()).expect("JSON")), Vec::<String>::new());
    let found = components(&json);
    let names: Vec<&str> = found.iter().map(|component| text(component, "name")).collect();
    for source in [
        r#"{"type":"distribution","url":"https://registry.rt.invalid/fechas"}"#,
        r#"{"type":"vcs","url":"https://example.com/tablas#ab12"}"#,
        r#"{"type":"distribution","url":"../ui"}"#,
    ] {
        assert!(json.contains(source), "{source}: {json}");
    }
    assert!(found[2].get("hashes").is_none(), "a folder has no checksum");
    for name in
        ["fechas", "@scope/tablas", "ui", "image", "rt-runtime", "rt-engine", "rt-abi", "rt-gc", "rt-dwarf", "musl"]
    {
        assert_eq!(names.iter().filter(|other| **other == name).count(), 1, "{name}: {names:?}");
    }
    let engine = &found[names.iter().position(|name| *name == "rt-engine").expect("the engine")];
    assert!(engine.get("pedigree").is_some(), "the engine says where it comes from");
    assert!(json.contains(r#""timestamp":"2026-06-21T00:00:00Z""#), "{json}");
}

#[test]
fn a_bill_lists_only_what_the_program_links() {
    let json = json_of(&contents());
    assert_eq!(schema::errors(&rt_json_core::parse(json.as_bytes()).expect("JSON")), Vec::<String>::new());
    assert!(!json.contains("timestamp"));
    assert!(!json.contains("rt-dwarf") && !json.contains("rt-cli"), "{json}");
    let gnu = json_of(&Contents { libc: Libc::Gnu, ..contents() });
    assert!(gnu.contains("rust-std") && !gnu.contains(r#""musl""#) && !gnu.contains("libunwind"), "{gnu}");
}

#[test]
fn the_serial_number_depends_on_the_contents_alone() {
    let serial = |contents: &Contents<'_>| {
        text(&rt_json_core::parse(json_of(contents).as_bytes()).expect("JSON"), "serialNumber").to_owned()
    };
    assert_eq!(serial(&contents()), serial(&contents()));
    assert_ne!(serial(&contents()), serial(&Contents { version: "1.2.1", ..contents() }));
}

#[test]
fn dates_are_the_ones_of_the_calendar() {
    let dates = [
        (0, "1970-01-01T00:00:00Z"),
        (951_782_399, "2000-02-28T23:59:59Z"),
        (951_782_400, "2000-02-29T00:00:00Z"),
        (4_107_542_400, "2100-03-01T00:00:00Z"),
        (1_798_761_599, "2026-12-31T23:59:59Z"),
    ];
    for (seconds, date) in dates {
        let json = json_of(&Contents { source_date: Some(seconds), ..contents() });
        assert!(json.contains(&format!(r#""timestamp":"{date}""#)), "{date}: {json}");
    }
}

#[test]
fn the_version_of_rust_is_the_pinned_one() {
    let pinned = include_str!("../../../rust-toolchain.toml");
    let version = pinned.lines().find_map(|line| line.strip_prefix("channel = ")).expect("a channel").trim_matches('"');
    let json = json_of(&contents());
    assert!(json.contains(&format!(r#""name":"rust-std","version":"{version}""#)), "{json}");
}

#[test]
fn the_schema_refuses_a_bill_with_something_wrong() {
    let json = json_of(&contents());
    for (from, to) in [
        (r#""bomFormat":"CycloneDX""#, r#""bomFormat":"Other""#),
        (r#""specVersion":"1.6","#, ""),
        (r#""version":1,"#, r#""version":0,"#),
        ("urn:uuid:", "uuid:"),
        (r#""type":"library""#, r#""type":"libraries""#),
        (r#""expression":"#, r#""expressions":"#),
        (r#""name":"rt-gc""#, r#""name":7"#),
    ] {
        let wrong = json.replace(from, to);
        assert_ne!(wrong, json, "{from}");
        assert_ne!(schema::errors(&rt_json_core::parse(wrong.as_bytes()).expect("JSON")), Vec::<String>::new(), "{to}");
    }
}

/// The parts of the licenses of a program that uses `rt-dwarf`, with how many texts each one has.
const TITLES: [(&str, usize); 21] = [
    ("rt", 1),
    ("rt-avif", 3),
    ("rt-bcrypt", 4),
    ("rt-blake3", 4),
    ("rt-brotli", 3),
    ("rt-cldr", 1),
    ("rt-collation", 1),
    ("rt-dwarf", 3),
    ("rt-engine", 2),
    ("rt-jpeg", 3),
    ("rt-libm", 1),
    ("rt-raster", 11),
    ("rt-regex", 2),
    ("rt-roots", 1),
    ("rt-scrypt", 3),
    ("rt-sqlite", 1),
    ("rt-toml", 2),
    ("rt-webp", 3),
    ("rust-std", 1),
    ("musl", 1),
    ("libunwind", 1),
];

#[test]
fn the_licenses_are_the_ones_of_what_the_program_links() {
    let all = licenses::text(&["rt-dwarf".to_owned()], Libc::Musl);
    let titles: Vec<&str> = all.split(&"-".repeat(80)).filter_map(|part| part.trim().lines().next()).collect();
    let expected: Vec<&str> = TITLES.iter().flat_map(|(name, texts)| std::iter::repeat_n(*name, *texts)).collect();
    assert_eq!(titles, expected);
    for text in ["Seastar Framework", "Android Open Source Project", "Rich Felker", "Alex Crichton", "LLVM Exceptions"]
    {
        assert!(all.contains(text), "{text}");
    }
    let pinned = include_str!("../../../rust-toolchain.toml");
    let version = pinned.lines().find_map(|line| line.strip_prefix("channel = ")).expect("a channel").trim_matches('"');
    assert!(all.contains(&format!("The Rust Standard Library {version} ")));
    let gnu = licenses::text(&[], Libc::Gnu);
    for text in ["Rich Felker", "libunwind", "rt-dwarf"] {
        assert!(!gnu.contains(text), "{text}");
    }
}
