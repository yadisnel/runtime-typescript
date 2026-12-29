//! The code of native integers: a loop adds them with no float in the function (004 T003, FR-001), and a checked sum
//! is an add and a branch on its overflow flag (022 SC-003).

use std::collections::HashMap;

use rtc_analysis::analyze;
use rtc_analysis::parallel::Here;
use rtc_codegen_common::backend::{BuildMode, CodegenOptions, Target};
use rtc_codegen_cranelift::clif;
use rtc_lower::{Options, inline, lower};
use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::{File, Linked, check_linked};

const ENVIRONMENT: &str = include_str!("../../rt-project/templates/new/rt-env.d.ts");
const SUM: &str = "export function sum(xs: i32[]): i64 {
  let total: i64 = 0;
  for (const x of xs) total += x;
  return total;
}
export function run(): string {
  return `${sum([1, 2])}`;
}
";

const CHECKED: &str = "import { checkedAdd } from \"./ops.ts\";
export function total(a: i64, b: i64): i64 {
  const sum = checkedAdd<i64>(a, b);
  return sum === null ? -1 : sum;
}
export function run(): string {
  return `${total(1, 2)}`;
}
";
/// The files of `rt:num` that the sum needs, and the name each is imported with.
const LIBRARY: [(&str, &str, &str); 3] = [
    ("./ops.ts", "rt:num/ops.ts", include_str!("../../../std/num/ops.ts")),
    ("./native.ts", "rt:num/native.ts", include_str!("../../../std/num/native.ts")),
    ("./types.ts", "rt:num/types.ts", include_str!("../../../std/num/types.ts")),
];
const BUILDS: [(bool, BuildMode); 2] = [(false, BuildMode::Development), (true, BuildMode::Release)];

/// The code of the function whose name holds `name` in the program `files`, whose first one is `main.ts`, for each
/// target of a build.
fn code(files: &[File<'_>], imports: &HashMap<String, usize>, build: (bool, BuildMode), name: &str) -> Vec<String> {
    let linked = files.iter().map(|file| {
        let module = parse_file(file.text.as_bytes(), FileKind::Ts).program;
        Linked { file: *file, module, imports: imports.clone() }
    });
    let checked = check_linked(linked.collect(), ENVIRONMENT).link();
    assert_eq!(checked.diagnostics, []);
    let options =
        rtc_analysis::Options { handlers: vec![(0, "run".to_owned()), (0, name.to_owned())], ..Default::default() };
    let mut lowered =
        lower(analyze(&checked.program, &options, &Here), files, Options { release: build.0, ..Options::default() });
    assert_eq!(lowered.unsupported, []);
    inline::run(&mut lowered.program, &lowered.inlined);
    let of_target = |target| {
        let options = CodegenOptions::new(target, build.1);
        let modules = lowered.program.modules.iter();
        let mut functions = modules.flat_map(|module| clif(module, &options).expect("the module compiles"));
        functions.find(|f| f.function.contains(name)).expect("the function").text
    };
    [Target::X64, Target::Arm64].map(of_target).into()
}

#[test]
fn a_sum_of_native_integers_has_no_float() {
    for (build, add) in BUILDS.into_iter().zip(["sadd_overflow", "iadd"]) {
        for sum in code(&[File { name: "main.ts", text: SUM }], &HashMap::new(), build, "sum") {
            assert!(sum.contains(add) && sum.contains("sextend.i64"), "{sum}");
            for float in ["f64", "f32", "fcvt", "fadd"] {
                assert!(!sum.contains(float), "`{float}` in\n{sum}");
            }
        }
    }
}

#[test]
fn a_checked_sum_is_an_add_and_a_branch_on_the_overflow_flag() {
    let library = LIBRARY.map(|(_, name, text)| File { name, text });
    let files = [&[File { name: "main.ts", text: CHECKED }][..], &library].concat();
    let imports = LIBRARY.iter().zip(1..).map(|((specifier, ..), at)| ((*specifier).to_owned(), at)).collect();
    for build in BUILDS {
        for sum in code(&files, &imports, build, "total") {
            let added = sum.lines().find(|line| line.contains("sadd_overflow.i64")).expect("an add with its flag");
            let (_, flag) = added.split_once(" = ").expect("two results").0.split_once(", ").expect("the flag");
            let branch = format!("brif {}", flag.trim());
            assert!(sum.contains(&branch) && !sum.contains("call"), "{sum}");
        }
    }
}
