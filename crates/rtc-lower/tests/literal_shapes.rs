//! A literal given as an interface of the library whose place a class of `std/` takes has only members of the interface.
//! The interfaces come from the table that links them with their classes, so a new one is covered by being there.

use rtc_analysis::analyze;
use rtc_analysis::parallel::Here;
use rtc_ir::{Op, Type as Repr};
use rtc_lower::{Lowered, Options, lower};
use rtc_types::intern::{Type, is_signature_key};
use rtc_types::{File, check, library_interfaces};

/// The most type parameters that an interface of the library has.
const MOST_ARGUMENTS: usize = 3;

/// How many threads make the programs.
const WORKERS: usize = 4;

/// The functions that stand for the values of a literal: it is only made, and no program here runs.
const VALUES: &str = "function none<T>(): T { throw new Error(); }\nfunction fail(): never { throw new Error(); }\n";

/// A member of an interface.
struct Member {
    name: String,
    is_method: bool,
    is_optional: bool,
}

/// How a program writes the type `name`, an interface of the library, with the type arguments it takes, and the members
/// of the interface.
fn interface(name: &str) -> (String, Vec<Member>) {
    let name = name.replace('$', ".");
    let with =
        |count: usize| if count == 0 { name.clone() } else { format!("{name}<{}>", vec!["object"; count].join(", ")) };
    let found = (0..=MOST_ARGUMENTS).map(with).find_map(|written| {
        let text = format!("{VALUES}export const made = none<{written}>();\n");
        let mut checked = check(&[File { name: "main.ts", text: &text }]);
        if !checked.diagnostics.is_empty() {
            return None;
        }
        let (_, symbol) = checked.program.module(0)?.export_symbols.iter().find(|(name, _)| name == "made")?.clone();
        let ty = checked.program.symbols[symbol].ty;
        let types = &mut checked.program.types;
        let ty = types.expand(ty);
        let Type::Object { properties, .. } = types.get(ty).clone() else { return None };
        let members = properties.into_iter().filter(|p| !is_signature_key(&p.name)).map(|p| {
            let ty = types.expand(p.ty);
            let is_method = matches!(types.get(ty), Type::Object { calls, .. } if !calls.is_empty());
            Member { is_method, is_optional: p.optional, name: p.name }
        });
        Some((written, members.collect()))
    });
    found.unwrap_or_else(|| panic!("no program can name {name}"))
}

/// The program that makes a literal of the interface `written`, whose methods are written as `method` says.
fn lowered(written: &str, members: &[Member], method: &str) -> Lowered {
    let asked = members.iter().filter(|member| !member.is_optional);
    let values = asked.map(|m| format!("{}: {},\n", m.name, if m.is_method { method } else { "none()" }));
    let text = format!(
        "{VALUES}export function f(): string {{\nconst made: {written} = {{\n{}}};\nreturn typeof made;\n}}\n",
        values.collect::<String>()
    );
    let files = [File { name: "main.ts", text: &text }];
    let checked = check(&files).link();
    assert!(checked.diagnostics.is_empty(), "{text}\n{:#?}", checked.diagnostics);
    let options = rtc_analysis::Options { handlers: vec![(0, "f".to_owned())], ..Default::default() };
    lower(analyze(&checked.program, &options, &Here), &files, Options::default())
}

/// The fields of the object that `f` makes.
fn fields(written: &str, lowered: &Lowered) -> Vec<String> {
    let function = |module: &rtc_ir::Module| module.functions.iter().position(|f| f.name == "main.ts#f");
    let found = lowered.program.modules.iter().find_map(|module| Some((module, function(module)?)));
    let (module, index) = found.unwrap_or_else(|| panic!("the program of {written} has no `f`"));
    let mut ops = module.functions[index].blocks.iter().flat_map(|block| &block.insts).map(|inst| &inst.op);
    let made = ops.find_map(|op| match op {
        Op::Alloc { ty: Repr::Struct(shape), .. } => Some(*shape),
        _ => None,
    });
    let shape = made.expect("the object of the literal") as usize;
    module.shapes[shape].fields.iter().map(|field| field.name.clone()).collect()
}

/// The members of its class that a literal of the interface `name` has; none when the literal has no rule, which is an
/// error of the build, so it never runs.
fn hidden(name: &str) -> Option<Vec<String>> {
    let (written, members) = interface(name);
    let mut programs = ["none()", "fail"].into_iter().map(|method| lowered(&written, &members, method));
    let program = programs.find(|program| program.unsupported.is_empty())?;
    let is_own = |field: &String| members.iter().any(|member| member.name == *field);
    Some(fields(&written, &program).into_iter().filter(|field| !is_own(field)).collect())
}

#[test]
fn a_literal_of_an_interface_of_the_library_has_no_member_of_its_class() {
    let names: Vec<&str> = library_interfaces().collect();
    let found: Vec<(&str, Option<Vec<String>>)> = std::thread::scope(|scope| {
        let some = names.chunks(names.len().div_ceil(WORKERS));
        let workers: Vec<_> = some
            .map(|some| scope.spawn(|| some.iter().map(|name| (*name, hidden(name))).collect::<Vec<_>>()))
            .collect();
        workers.into_iter().flat_map(|worker| worker.join().expect("the programs of a worker")).collect()
    });
    let made = found.iter().filter(|(_, hidden)| hidden.is_some()).count();
    let wrong: Vec<_> = found.iter().filter(|(_, hidden)| hidden.as_ref().is_some_and(|h| !h.is_empty())).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(made > names.len() / 2, "only {made} literals have a rule");
}
