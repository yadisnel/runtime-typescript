//! The lowering of a program with the native integers, whose types are in the environment of a new project.

use std::collections::HashMap;

use rtc_analysis::analyze;
use rtc_analysis::parallel::Here;
use rtc_lower::{Lowered, Options, lower};
use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::{File, Linked, check_linked};

const ENVIRONMENT: &str = include_str!("../../../rt-project/templates/new/rt-env.d.ts");

/// Lowers `text`, whose function `run` is the program.
pub fn lowered(text: &str, options: Options) -> Lowered {
    let module = parse_file(text.as_bytes(), FileKind::Ts).program;
    let program = Linked { file: File { name: "main.ts", text }, module, imports: HashMap::new() };
    let checked = check_linked(vec![program], ENVIRONMENT).link();
    let errors: Vec<_> = checked.diagnostics.iter().map(|d| (d.code, d.start, &d.message)).collect();
    assert!(errors.is_empty(), "{errors:?}");
    let handlers = vec![(0, "run".to_owned())];
    let analysis = analyze(&checked.program, &rtc_analysis::Options { handlers, ..Default::default() }, &Here);
    lower(analysis, &[File { name: "main.ts", text }], options)
}
