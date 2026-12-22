//! The code of a sum of native integers (004 T003, FR-001): the loop adds integers, with no float in the function.

use std::collections::HashMap;

use rtc_analysis::analyze;
use rtc_analysis::parallel::Here;
use rtc_codegen_common::backend::{BuildMode, CodegenOptions, Target};
use rtc_codegen_cranelift::clif;
use rtc_lower::{Options, lower};
use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::{File, Linked, check_linked};

const ENVIRONMENT: &str = include_str!("../../rt-project/templates/new/rt-env.d.ts");
const SUM: &str = "function sum(xs: i32[]): i64 {
  let total: i64 = 0;
  for (const x of xs) total += x;
  return total;
}
export function run(): string {
  return `${sum([1, 2])}`;
}
";

#[test]
fn a_sum_of_native_integers_has_no_float() {
    let file = File { name: "main.ts", text: SUM };
    let module = parse_file(SUM.as_bytes(), FileKind::Ts).program;
    let checked = check_linked(vec![Linked { file, module, imports: HashMap::new() }], ENVIRONMENT).link();
    assert_eq!(checked.diagnostics, []);
    let handlers = vec![(0, "run".to_owned())];
    let builds = [(false, BuildMode::Development, "sadd_overflow"), (true, BuildMode::Release, "iadd")];
    for (release, mode, add) in builds {
        let analysis_options = rtc_analysis::Options { handlers: handlers.clone(), ..Default::default() };
        let analysis = analyze(&checked.program, &analysis_options, &Here);
        let lowered = lower(analysis, &[file], Options { release });
        assert_eq!(lowered.unsupported, []);
        for target in [Target::X64, Target::Arm64] {
            let options = CodegenOptions::new(target, mode);
            let functions = clif(&lowered.program.modules[0], &options).expect("the module compiles");
            let sum = functions.iter().find(|f| f.function.contains("sum")).expect("the function");
            assert!(sum.text.contains(add) && sum.text.contains("sextend.i64"), "{}", sum.text);
            for float in ["f64", "f32", "fcvt", "fadd"] {
                assert!(!sum.text.contains(float), "`{float}` in\n{}", sum.text);
            }
        }
    }
}
