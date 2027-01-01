//! The time zones of an executable: those that the program names.

use std::collections::{BTreeSet, HashMap};
use std::num::NonZeroUsize;

use rt_tz::{Database, Zone};
use rtc_codegen_common::backend::{BuildMode, CodegenOptions, Target};
use rtc_codegen_cranelift::Cranelift;
use rtc_driver::zones::section;
use rtc_driver::{Driver, Lowered};
use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::{File, Linked, check_linked};

/// The types of the numbers of rt.
const ENVIRONMENT: &str = include_str!("../../rt-project/templates/new/rt-env.d.ts");
const LIBRARY: &str =
    "declare function zoneFind(id: string): i32;\nexport function place(id: string): i32 { return zoneFind(id); }\n";

fn lowered(text: &str) -> Lowered {
    let files = [File { name: "rt:time/native.ts", text: LIBRARY }, File { name: "main.ts", text }];
    let imports = [HashMap::new(), HashMap::from([("rt:time/native.ts".to_owned(), 0)])];
    let linked = files.into_iter().zip(imports);
    let linked = linked
        .map(|(file, imports)| Linked { file, module: parse_file(file.text.as_bytes(), FileKind::Ts).program, imports })
        .collect();
    let checked = check_linked(linked, ENVIRONMENT).link();
    assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
    let options = CodegenOptions {
        workers: NonZeroUsize::new(2).expect("two"),
        ..CodegenOptions::new(Target::Arm64, BuildMode::Development)
    };
    let driver = Driver {
        backend: &Cranelift,
        store: None,
        shared: &[],
        options: &options,
        toolchain: "0.1.0",
        coverage: false,
        kept: None,
    };
    let run = checked.program.modules.iter().position(|module| module.name == "main.ts").expect("the module");
    driver.lower(&checked.program, &files, vec![(run, "run".to_owned())]).expect("a program that compiles")
}

#[test]
fn an_executable_carries_the_zones_of_its_program() {
    let none = lowered("export function run(): string { return \"\"; }\n");
    assert_eq!(section(&none.program, None), Ok(Vec::new()));
    let one = lowered(
        "import { place } from \"rt:time/native.ts\";\nexport function run(): i32 { return place(\"UTC\"); }\n",
    );
    let zones = |named: Option<&BTreeSet<String>>| -> Vec<&'static str> {
        let bytes = section(&one.program, named).expect("zones of the database").leak();
        Database::open(bytes).expect("a database").zones().expect("whole bytes").iter().map(Zone::name).collect()
    };
    assert_eq!(zones(Some(&BTreeSet::from(["Europe/Madrid".to_owned()]))), ["Europe/Madrid", "UTC"]);
    assert_eq!(zones(None).len(), rt_tz::names().count());
    let unknown = section(&one.program, Some(&BTreeSet::from(["Mars/Base".to_owned()])));
    assert_eq!(unknown, Err("rt has no time zone `Mars/Base`".to_owned()));
}
