//! A literal given as an interface of the library whose place a class of `std/` takes has only members of the interface.
//! The interfaces come from the table that links them with their classes, so a new one is covered by being there. One
//! that no literal can be has a rule of the strict subset that says so.

use rtc_analysis::analyze;
use rtc_analysis::parallel::Here;
use rtc_ir::{Op, Type as Repr};
use rtc_lower::{Lowered, Options, lower};
use rtc_types::intern::{Type, is_signature_key};
use rtc_types::{File, check, library_interfaces};

/// The most type parameters that an interface of the library has.
const MOST_ARGUMENTS: usize = 3;

/// The interfaces that no literal can be, with the rule: those with a method that needs its type arguments, and the one
/// that asks for a member of Annex B.
const REFUSED: [(&str, &str); 16] = [
    ("Set", GENERIC),
    ("RegExp", "strict::annex-b"),
    ("IteratorObject", GENERIC),
    ("ArrayIterator", GENERIC),
    ("MapIterator", GENERIC),
    ("SetIterator", GENERIC),
    ("StringIterator", GENERIC),
    ("RegExpStringIterator", GENERIC),
    ("Generator", GENERIC),
    ("Intl$SegmentIterator", GENERIC),
    ("URLSearchParamsIterator", GENERIC),
    ("HeadersIterator", GENERIC),
    ("FormDataIterator", GENERIC),
    ("ReadableStream", GENERIC),
    ("ReadableStreamBYOBReader", GENERIC),
    ("Crypto", GENERIC),
];
const GENERIC: &str = "strict::generic-member";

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

/// The program that makes a literal of the interface `written`, whose methods are written as `method` says; the rules
/// that refuse it when no literal can be one.
fn lowered(written: &str, members: &[Member], method: &str) -> Result<Lowered, Vec<&'static str>> {
    let asked = members.iter().filter(|member| !member.is_optional);
    let values =
        asked.map(|m| if m.is_method { format!("{}{method},\n", m.name) } else { format!("{}: none(),\n", m.name) });
    let text = format!(
        "{VALUES}export function f(): string {{\nconst made: {written} = {{\n{}}};\nreturn typeof made;\n}}\n",
        values.collect::<String>()
    );
    let files = [File { name: "main.ts", text: &text }];
    let checked = check(&files).link();
    if !checked.diagnostics.is_empty() {
        let mut rules: Vec<&str> = checked.diagnostics.iter().map(|found| found.code).collect();
        rules.dedup();
        assert!(rules.iter().all(|rule| rule.starts_with("strict::")), "{text}\n{:#?}", checked.diagnostics);
        return Err(rules);
    }
    let options = rtc_analysis::Options { handlers: vec![(0, "f".to_owned())], ..Default::default() };
    Ok(lower(analyze(&checked.program, &options, &Here), &files, Options::default()))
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

/// What is wrong with the literals of the interface `name`: the members of its class that they have, what has no rule in
/// their program, or another rule than the one of [`REFUSED`].
fn wrong(name: &str) -> Vec<String> {
    let (written, members) = interface(name);
    let refused: Vec<&str> = REFUSED.iter().filter(|(own, _)| *own == name).map(|(_, rule)| *rule).collect();
    let is_own = |field: &String| members.iter().any(|member| member.name == *field);
    let of = |method: &str| match lowered(&written, &members, method) {
        Err(rules) if rules == refused => Vec::new(),
        Err(rules) => rules.into_iter().map(str::to_owned).collect(),
        Ok(_) if !refused.is_empty() => vec!["no rule refuses it".to_owned()],
        Ok(program) if !program.unsupported.is_empty() => {
            program.unsupported.iter().map(|found| found.what.clone()).collect()
        }
        Ok(program) => fields(&written, &program).into_iter().filter(|field| !is_own(field)).collect(),
    };
    [": fail", "(): never { throw new Error(); }"].into_iter().flat_map(of).collect()
}

#[test]
fn a_literal_of_an_interface_of_the_library_has_no_member_of_its_class() {
    let names: Vec<&str> = library_interfaces().collect();
    let found: Vec<(&str, Vec<String>)> = std::thread::scope(|scope| {
        let some = names.chunks(names.len().div_ceil(WORKERS));
        let workers: Vec<_> =
            some.map(|some| scope.spawn(|| some.iter().map(|name| (*name, wrong(name))).collect::<Vec<_>>())).collect();
        workers.into_iter().flat_map(|worker| worker.join().expect("the programs of a worker")).collect()
    });
    assert_eq!(found.len(), names.len());
    let wrong: Vec<_> = found.iter().filter(|(_, wrong)| !wrong.is_empty()).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}
