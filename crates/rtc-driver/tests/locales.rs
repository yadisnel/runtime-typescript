//! The data of the locales of an executable (019 FR-014, D-034): what the program and `rt.toml` ask for.

use std::num::NonZeroUsize;

use rt_std_lang::intl::service::{Data, Kind, Service};
use rtc_codegen_common::backend::{BuildMode, CodegenOptions, Target};
use rtc_codegen_cranelift::Cranelift;
use rtc_driver::locales::{Locales, section};
use rtc_driver::{Driver, Lowered};
use rtc_types::{File, check};

const SPANISH: Locales<'static> = Locales { all: &["es", "en"], usual: "es" };

fn lowered(body: &str) -> Lowered {
    let text = format!("export function run(): string {{ {body} }}\n");
    let files = [File { name: "main.ts", text: &text }];
    let checked = check(&files).link();
    assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
    let options = CodegenOptions {
        workers: NonZeroUsize::new(2).expect("two"),
        ..CodegenOptions::new(Target::Arm64, BuildMode::Development)
    };
    let driver = Driver {
        backend: &Cranelift,
        store: None,
        shared: None,
        options: &options,
        toolchain: "0.1.0",
        coverage: false,
    };
    driver.lower(&checked.program, &files, vec![(0, "run".to_owned())]).expect("a program that compiles")
}

fn of(body: &str, locales: Locales<'_>) -> Result<Vec<u8>, String> {
    section(&lowered(body).program, locales)
}

#[test]
fn a_program_without_intl_carries_nothing() {
    let wrong = Locales { all: &["qq"], usual: "qq" };
    assert_eq!(of("return new Date(0).toISOString() + (1.5).toFixed(2);", wrong), Ok(Vec::new()));
}

#[test]
fn a_program_with_numbers_carries_the_texts_of_its_locales() {
    let section = of("return (1234.5).toLocaleString();", SPANISH).expect("a section");
    let data = Data::from_section(&section).expect("the data");
    assert_eq!((data.usual, data.collation_root.len(), data.collation_locales.len()), ("es", 0, 0));
    assert!(section.len() < 1 << 21, "{} bytes", section.len());
    let service = Service::new(data, "UTC").expect("a service");
    let number = |locales| {
        let resolved = service.resolve(Kind::Number, locales, "").expect("options");
        service.number(&resolved, 12_345.5).expect("a text")
    };
    // Those that the project does not list are the nearest one that it has, or the usual one.
    assert_eq!(["", "en ", "es-MX ", "de "].map(number), ["12.345,5", "12,345.5", "12.345,5", "12.345,5"]);
}

#[test]
fn a_program_that_compares_carries_the_order_of_its_locales() {
    let section = of("return `${\"a\".localeCompare(\"b\")}`;", SPANISH).expect("a section");
    let service = Service::new(Data::from_section(&section).expect("the data"), "UTC").expect("a service");
    let order = service.resolve(Kind::Collator, "es ", "").expect("options");
    assert_eq!(service.compare(&order, "ñu", "oso"), Ok(std::cmp::Ordering::Less));
    assert_eq!(service.compare(&order, "ñu", "nz"), Ok(std::cmp::Ordering::Greater));
}

#[test]
fn a_locale_without_data_is_an_error_of_the_build() {
    let body = "return (1).toLocaleString();";
    let unknown = Locales { all: &["es", "qq"], usual: "es" };
    assert_eq!(of(body, unknown), Err("`i18n.locales` has `qq`, and rt has no data for it".to_owned()));
    let malformed = Locales { all: &["es_ES"], usual: "es_ES" };
    let message = "`i18n.locales`: Incorrect locale information provided: es_ES";
    assert_eq!(of(body, malformed), Err(message.to_owned()));
    let absent = Locales { all: &["es"], usual: "en" };
    assert_eq!(of(body, absent), Err("`i18n.default` is `en`, which `i18n.locales` does not have".to_owned()));
}
