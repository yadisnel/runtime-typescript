//! The functions that go through an object whose shape its type does not tell: one for all the types whose objects may
//! have the same shapes. With the shapes of a whole program in each one, one for each type was most of its code.

use rtc_analysis::parallel::Here;
use rtc_analysis::{Options, analyze};
use rtc_types::{File, check};

/// How many functions of the program of `text` have `part` in their name.
fn count(text: &str, part: &str) -> usize {
    let files = [File { name: "main.ts", text }];
    let checked = check(&files).link();
    assert_eq!(checked.diagnostics, []);
    let handlers = vec![(0, "run".to_owned())];
    let analysis = analyze(&checked.program, &Options { handlers, ..Default::default() }, &Here);
    let lowered = rtc_lower::lower(analysis, &files, rtc_lower::Options::default());
    assert_eq!(lowered.unsupported, []);
    for module in &lowered.program.modules {
        assert_eq!(rtc_ir::verify::verify(module), Ok(()), "{}", module.name);
    }
    let functions = lowered.program.modules.iter().flat_map(|module| &module.functions);
    functions.filter(|function| function.name.contains(part)).count()
}

const SAME: &str = "interface Id { id: number }
interface Maybe { id: number | string }
class A { id: number = 1; a: string = \"a\"; }
class B { id: number = 2; b: string = \"b\"; }
export function run(): string {
  const one: Id = [1].length > 0 ? new A() : new B();
  const other: Maybe = [1].length > 1 ? new A() : new B();
  return `${JSON.stringify(one)}${JSON.stringify(other)}${Object.keys(one).length}${Object.keys(other).length}`;
}
";

const OTHERS: &str = "interface Id { id: number }
interface Named { name: string }
class A { id: number = 1; }
class B { id: number = 2; name: string = \"b\"; }
class C { name: string = \"c\"; }
export function run(): string {
  const one: Id = [1].length > 0 ? new A() : new B();
  const other: Named = [1].length > 1 ? new C() : new B();
  return `${JSON.stringify(one)}${JSON.stringify(other)}${Object.keys(one).length}${Object.keys(other).length}`;
}
";

#[test]
fn two_types_with_the_same_objects_share_the_functions_that_go_through_them() {
    assert_eq!((count(SAME, "#@json.write.ptr"), count(SAME, "#@keys.ptr")), (1, 1));
}

#[test]
fn two_types_with_other_objects_have_a_function_each() {
    assert_eq!(count(OTHERS, "#@keys.ptr"), 2);
    // The library writes objects too.
    assert!(count(OTHERS, "#@json.write.ptr") >= 2);
}

#[test]
fn the_modules_share_the_function_that_finds_a_property() {
    // The module of `JSON` looks for the names of the list, and that of `Intl` for the options.
    let text = "class A { id: number = 1; }
export function run(): string {
  const list = new Intl.NumberFormat(\"en\", { minimumFractionDigits: 2 });
  return `${JSON.stringify(new A(), [\"id\"])}${list.format(1)}`;
}
";
    assert_eq!(count(text, "@property"), 1);
}
