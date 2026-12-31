//! What the safe layer does with a module: it reads it, joins it with another, optimizes it and compiles it.

use rtc_llvm_sys::{Context, Form, Linkage, Llvm, Machine, MachineOptions, PassOptions};

const TRIPLES: [(&str, &str, u8); 2] =
    [("x86_64-unknown-linux-musl", "x86-64-v2", 62), ("aarch64-unknown-linux-musl", "generic", 183)];
const OPTIONS: PassOptions = PassOptions { verifies: true, vectorizes: true };

const DOUBLE: &str = "define i64 @double(i64 %a) {\n  %b = add i64 %a, %a\n  ret i64 %b\n}\n";
const FOUR: &str = "declare i64 @double(i64)\ndefine i64 @four() {\n  %a = call i64 @double(i64 2)\n  ret i64 %a\n}\n";

fn llvm() -> Llvm {
    Llvm::load().expect("LLVM")
}

fn machine(at: usize) -> Machine {
    let (triple, cpu, _) = TRIPLES[at];
    Machine::new(llvm(), MachineOptions { triple, cpu, features: "" }).expect("a machine")
}

#[test]
fn two_modules_become_one_object_for_each_machine() {
    for (at, (.., number)) in TRIPLES.iter().enumerate() {
        let (context, machine) = (Context::new(llvm()), machine(at));
        let module = context.parse("four", FOUR).expect("a module");
        module.link(context.parse("double", DOUBLE).expect("a module")).expect("one module");
        machine.lay_out(&module);
        assert!(module.set_linkage("double", Linkage::Internal));
        module.run("lto<O3>", &machine, OPTIONS).expect("the passes");
        let text = module.text();
        assert!(text.contains("ret i64 4") && !text.contains("@double"), "{text}");
        let object = machine.emit(&module, Form::Object).expect("an object");
        assert_eq!((&object[..4], object[18]), (&b"\x7FELF"[..], *number));
    }
}

#[test]
fn a_module_goes_to_another_context_as_bitcode() {
    let bitcode = Context::new(llvm()).parse("double", DOUBLE).expect("a module").bitcode();
    let context = Context::new(llvm());
    let module = context.read_bitcode("again", &bitcode).expect("the module");
    assert!(module.text().contains("%b = add i64 %a, %a"));
    assert!(context.read_bitcode("none", b"nothing").is_err());
}

/// Two functions, of which `@four` calls the second one of [`PAIR`].
const PAIR: &str = "define i64 @other() {\n  ret i64 5\n}\n\
    define fastcc noundef i64 @double(i64 signext %a) noinline {\n  ret i64 %a\n}\n\
    define i64 @both() {\n  %a = call fastcc i64 @double(i64 1)\n  ret i64 %a\n}\n";

#[test]
fn a_link_takes_from_a_lazy_module_what_is_named() {
    let bitcode = Context::new(llvm()).parse("pair", PAIR).expect("a module").bitcode();
    let context = Context::new(llvm());
    let whole = context.parse("four", FOUR).expect("a module");
    let pair = context.read_lazily("pair", &bitcode).expect("a module");
    let names: Vec<String> = pair.symbols().into_iter().map(|symbol| symbol.name).collect();
    assert_eq!(names, ["other", "double", "both"]);
    for name in &names {
        assert!(pair.set_linkage(name, Linkage::WhenNamed));
    }
    whole.link_lazily(pair).expect("one module");
    let text = whole.text();
    assert!(text.contains("ret i64 %a") && !text.contains("@other") && !text.contains("@both"), "{text}");
    assert!(context.read_lazily("none", b"nothing").is_err());
}

#[test]
fn a_function_of_a_lazy_module_can_be_only_declared() {
    let bitcode = Context::new(llvm()).parse("pair", PAIR).expect("a module").bitcode();
    let context = Context::new(llvm());
    let pair = context.read_lazily("pair", &bitcode).expect("a module");
    assert!(pair.only_declare("double"));
    assert!(!pair.only_declare("double") && !pair.only_declare("nobody"));
    let whole = context.parse("whole", "").expect("a module");
    whole.link_lazily(pair).expect("one module");
    let text = whole.text();
    assert!(text.contains("declare hidden fastcc noundef i64 @double(i64 signext) "), "{text}");
    assert!(text.contains("call fastcc i64 @double(i64 1)") && text.contains("ret i64 5"), "{text}");
}

#[test]
fn another_name_of_a_function_can_be_only_declared() {
    let source = format!("@again = alias i64 (i64), ptr @double\n{PAIR}")
        .replace("call fastcc i64 @double", "call fastcc i64 @again");
    let bitcode = Context::new(llvm()).parse("pair", &source).expect("a module").bitcode();
    let context = Context::new(llvm());
    let pair = context.read_lazily("pair", &bitcode).expect("a module");
    assert!(pair.only_declare("double") && pair.only_declare("again"));
    let whole = context.parse("whole", "").expect("a module");
    whole.link_lazily(pair).expect("one module");
    let text = whole.text();
    assert!(text.contains("declare hidden i64 @again(i64)") && !text.contains("alias"), "{text}");
    whole.run("verify", &machine(0), OPTIONS).expect("a whole module");
}

#[test]
fn what_is_wrong_is_told() {
    let context = Context::new(llvm());
    let wrong = context.parse("wrong", "define i64 @f() {\n  ret i32 1\n}\n").expect_err("another type");
    assert!(wrong.contains("wrong:2:") && wrong.contains("i64"), "{wrong}");
    let module = context.parse("double", DOUBLE).expect("a module");
    let twice = module.link(context.parse("double", DOUBLE).expect("a module")).expect_err("two of them");
    assert!(twice.contains("double"), "{twice}");
    let passes = module.run("nothing-like-this", &machine(0), OPTIONS).expect_err("no such pass");
    assert!(passes.contains("nothing-like-this"), "{passes}");
    let options = MachineOptions { triple: "vax-dec-ultrix", cpu: "", features: "" };
    assert!(Machine::new(llvm(), options).expect_err("no such machine").contains("vax"));
}

#[test]
fn the_symbols_say_what_a_module_has() {
    let context = Context::new(llvm());
    let source =
        format!("@kept = constant i32 7\n@own = internal global i32 0\n@again = alias i64 (), ptr @four\n{FOUR}");
    let module = context.parse("names", &source).expect("a module");
    let symbols = module.symbols();
    let seen: Vec<_> = symbols.iter().map(|s| (&*s.name, s.is_function, s.is_declaration, s.is_local)).collect();
    let expected = [
        ("double", true, true, false),
        ("four", true, false, false),
        ("kept", false, false, false),
        ("own", false, false, true),
        ("again", true, false, false),
    ];
    assert_eq!(seen, expected);
    assert_eq!(symbols[4].alias_of.as_deref(), Some("four"));
    assert!(!module.set_linkage("double", Linkage::Internal), "it is of another module");
    assert!(!module.set_linkage("nobody", Linkage::Internal));
    assert!(module.set_linkage("own", Linkage::External));
    assert!(module.text().contains("@own = hidden global i32 0"));
    module.strip_debug_info();
}

#[test]
fn this_machine_has_a_name() {
    let (name, _) = llvm().host();
    assert!(!name.is_empty());
    assert!(format!("{:?}", llvm()).contains("22"));
}
