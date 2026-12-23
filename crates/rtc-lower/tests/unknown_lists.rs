//! The array of values whose type is not known: the code generators and the runtime know it by the text of its type,
//! which has to name every member of `unknown`.

use rtc_analysis::parallel::Here;
use rtc_analysis::{Options, analyze};
use rtc_ir::Type;
use rtc_types::{File, check};

#[test]
fn the_type_of_the_array_is_the_one_that_the_runtime_makes() {
    let text = "export function run(xs: unknown[]): number {\n  return xs.length;\n}\n";
    let files = [File { name: "main.ts", text }];
    let checked = check(&files).link();
    assert_eq!(checked.diagnostics, []);
    let handlers = vec![(0, "run".to_owned())];
    let analysis = analyze(&checked.program, &Options { handlers, ..Default::default() }, &Here);
    let lowered = rtc_lower::lower(analysis, &files, rtc_lower::Options::default());
    let mut lists = Vec::new();
    for module in &lowered.program.modules {
        let params = module.functions.iter().flat_map(|function| &function.params).map(|param| &param.ty);
        lists.extend(params.filter(|ty| matches!(ty, Type::Array(_))).map(|ty| module.is_made_by_runtime(ty)));
    }
    assert_eq!(lists, [true]);
}
