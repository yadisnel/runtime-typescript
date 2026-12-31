//! A comment of a program changes nothing of its code.

use rtc_analysis::analyze;
use rtc_analysis::parallel::Here;
use rtc_ir::printer::print;
use rtc_lower::{Options, lower};
use rtc_types::{File, check};

/// The IR of the modules of the program `text`, with their names.
fn ir(text: &str) -> Vec<(String, String)> {
    let inputs = [File { name: "main.ts", text }];
    let checked = check(&inputs).link();
    assert_eq!(checked.diagnostics, []);
    let options = rtc_analysis::Options { handlers: vec![(0, "run".to_owned())], ..Default::default() };
    let lowered = lower(analyze(&checked.program, &options, &Here), &inputs, Options::default());
    assert_eq!(lowered.unsupported, []);
    lowered.program.modules.iter().map(|module| (module.name.clone(), print(module))).collect()
}

#[test]
fn a_comment_with_the_names_of_the_library_leaves_the_code_as_it_is() {
    let programs = [
        "export function run(): string { return `${[1, 2].map((n) => n * 2).length}`; }\n",
        "export function run(): string { const all: unknown[] = [1, \"a\"]; return all.map((one) => String(one)).join(); }\n",
        "export function run(): string { console.log(new Map([[1, { a: [2] }]])); return \"\"; }\n",
    ];
    for program in programs {
        let expected = ir(program);
        for comment in ["// calls fetch and then Response, like Promise\n", "/* an Error of\n Headers */"] {
            assert!(ir(&format!("{program}{comment}")) == expected, "{program}{comment}");
        }
    }
}
