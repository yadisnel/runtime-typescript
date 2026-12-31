//! The DWARF of an executable on both architectures, read with an independent reader: the lines are the
//! ones of the back end, and the functions, the variables and the types have their names of TypeScript and the layouts.

#[path = "dwarf/reader.rs"]
mod reader;

use reader::{Dwarf, Entry, Row};
use rt_dwarf::constants as dw;
use rt_link::{Debug, Input, Options, link};
use rt_object::LittleEndian as LE;
use rt_object::elf::SHT_SYMTAB;
use rt_object::read::elf::ElfFile;
use rtc_codegen_common::backend::{Backend as _, BuildMode, CodegenOptions, ObjectFile, Target};
use rtc_codegen_common::names::symbol;
use rtc_codegen_cranelift::Cranelift;
use rtc_ir::Program;

const TARGETS: [Target; 2] = [Target::X64, Target::Arm64];
const MODULE: &str = r#"module "src/app.ts"
file "src/app.ts"
file "rt:array/map.ts"
shape 0 "src/app.ts#User" { name: str, age?: i32, next: union<0>, tags: array<str> }
shape 1 cell { value: f64 }
shape 2 "@env" { total: struct<1>, user: struct<0> }
union 0 = struct<0> | undefined
union 1 = f64 | str | struct<0>
union 2 = i32 | null
global 0 @src/app.ts#count: i64
global 1 @src/app.ts#count.@ready: i1
declare @src/db.ts#save(struct<0>) -> i64
declare @src/db.ts#total(bigint, null) -> undefined
declare @src/db.ts#look(ptr) -> i64

fn @_start(v0: struct<0>, v1: struct<2>, v2: bigint, v3: null) -> void span(src/app.ts:1:1) {
block0:
    v4 = call @src/app.ts#GET(v0)
    store_global 0, v4
    v5 = iconst.i1 1
    store_global 1, v5
    v6 = call @src/app.ts#GET.@arrow(v1)
    v7 = make_union 1, 0, v6
    call @src/app.ts#show(v7, v1)
    v8 = call @src/db.ts#total(v2, v3)
    v9 = call @src/app.ts#sums(v4)
    v10 = call @src/app.ts#local(v6)
    v11 = call @src/app.ts#stops(v4)
    v12 = strconst "Ada"
    v13 = call @src/app.ts#greets(v12, v5)
    return
}

fn @src/app.ts#GET(v0: struct<0>) -> i64 span(src/app.ts:8:1) {
    local user v0
    local id v1
    local id v3
block0:
    v1 = call @src/db.ts#save(v0) span(src/app.ts:9:10)
    v2 = load_field v0, 0 span("rt:array/map.ts":300:7)
    v3 = call @src/db.ts#save(v0) span(src/app.ts:7:5)
    v4 = iadd.wrapping v1, v3
    return v4
}

fn @src/app.ts#GET.@arrow(v0: struct<2>) -> f64 span(src/app.ts:12:14) {
    local total v0, 0, 0
    local user v0, 1
block0:
    v1 = load_field v0, 0
    v2 = load_field v1, 0
    return v2
}

fn @src/app.ts#sums(v0: i64) -> i64 span(src/app.ts:40:1) {
    inlined @src/db.ts#twice span(src/app.ts:50:1) at(src/app.ts:41:5)
    inlined @"rt:array/map.ts#add" span("rt:array/map.ts":7:1) at(src/app.ts:51:9 in 1)
    inlined @src/db.ts#twice span(src/app.ts:50:1) at(src/app.ts:42:5)
    inlined @src/db.ts#nothing span(src/app.ts:60:1) at(src/app.ts:43:5)
    local n v0
    local n v0 in 1
    local result v1 in 2
    local lost v0 in 4
block0:
    v1 = iadd.wrapping v0, v0 span("rt:array/map.ts":8:3 in 2)
    v2 = iadd.wrapping v1, v0 span(src/app.ts:52:3 in 1)
    v3 = iadd.wrapping v2, v2 span(src/app.ts:52:3 in 3)
    v4 = iadd.wrapping v3, v0 span(44:3)
    return v4
}

fn @src/app.ts#show(v0: union<1>, v1: struct<2>) -> void span(src/app.ts:20:1) {
    local value v0
block0:
    v2 = union_payload v0, 0
    v3 = load_field v1, 1
    v4 = call @src/db.ts#save(v3)
    v5 = call @src/app.ts#keep(v0)
    return
}

fn @src/app.ts#keep(v0: union<1>) -> union<2> span(src/app.ts:30:1) {
block0:
    v1 = null
    v2 = make_union 2, 1, v1
    return v2
}

fn @src/app.ts#local(v0: f64) -> f64 span(src/app.ts:70:1) {
    local cell v1
    local held v1, 0
block0:
    v1 = alloc_stack struct<1>
    store_field v1, 0, v0
    v2 = load_field v1, 0
    return v2
}

fn @src/app.ts#stops(v0: i64) -> i64 span(src/app.ts:80:1) {
    local total v1
    local user v4
block0:
    v2 = iconst.i64 0
    jump block1(v2)
block1(v1: i64):
    v3 = icmp.slt v1, v0
    branch v3, block2, block3
block2:
    v7 = iadd.wrapping v1, v0
    jump block1(v7)
block3:
    v5 = alloc_stack struct<0>
    v8 = strconst "Ada"
    store_field v5, 0, v8
    v4 = cast.ptr v5
    breakpoint span(81:3)
    v6 = call @src/db.ts#save(v5) span(82:3)
    v9 = cast.struct<0> v4
    v10 = load_field v9, 0
    return v1
}

fn @src/app.ts#greets(v0: str, v1: i1) -> i64 span(src/app.ts:90:1) {
    inlined @src/app.ts#greeting span(src/app.ts:95:1) at(src/app.ts:92:5)
    local first v2
    local user v4
    local user v4 in 1
    local either v7
block0:
    v2 = alloc_stack struct<0>
    store_field v2, 0, v0
    v3 = alloc_stack struct<0>
    store_field v3, 0, v0
    v4 = cast.ptr v3
    v5 = call @src/db.ts#save(v2) span(96:3 in 1)
    v6 = call @src/db.ts#save(v3) span(97:3 in 1)
    branch v1, block1, block2
block1:
    jump block3(v4)
block2:
    v8 = alloc_stack struct<1>
    v9 = cast.ptr v8
    jump block3(v9)
block3(v7: ptr):
    v10 = call @src/db.ts#look(v7)
    return v10
}
"#;
const DATABASE: &str = r#"module "src/db.ts"
file "src/db.ts"
shape 0 "src/app.ts#User" { name: str, age?: i32, next: union<0>, tags: array<str> }
union 0 = struct<0> | undefined

fn @src/db.ts#save(v0: struct<0>) -> i64 span(src/db.ts:100:3) {
block0:
    v1 = iconst.i64 1 span(src/db.ts:101:7)
    return v1
}

fn @src/db.ts#look(v0: ptr) -> i64 span(src/db.ts:130:1) {
    local seen v0
block0:
    v1 = iconst.i64 1
    return v1
}

fn @rt_debugger_attached() -> i1 span(src/db.ts:120:1) {
block0:
    v0 = iconst.i1 0
    return v0
}

fn @src/db.ts#total(v0: bigint, v1: null) -> undefined span(src/db.ts:110:1) {
    local sum v0
    local none v1
block0:
    v2 = undefined
    return v2
}
"#;

fn objects(target: Target) -> Vec<ObjectFile> {
    let modules = [MODULE, DATABASE].map(|text| rtc_ir::parser::parse(text).expect("the IR"));
    for module in &modules {
        rtc_ir::verify::verify(module).expect("a right module");
    }
    let program = Program { modules: modules.into(), ..Program::default() };
    let options = CodegenOptions::new(target, BuildMode::Development);
    Cranelift.compile_program(&program, &options).unwrap_or_else(|error| panic!("{error}"))
}

fn linked(objects: &[ObjectFile]) -> Vec<u8> {
    let inputs: Vec<_> =
        objects.iter().map(|object| Input { name: &object.name, data: &object.bytes, exports: None }).collect();
    let options = Options { debug: Debug::Keep, ..Options::default() };
    link(&options, &inputs).unwrap_or_else(|error| panic!("{error}")).executable
}

/// Runs `check` with the objects, the reader and the units of the executable of each architecture.
fn on_both(check: impl Fn(&[ObjectFile], &ElfFile<'_>, &Dwarf<'_>, &[Entry])) {
    for target in TARGETS {
        let objects = objects(target);
        let bytes = linked(&objects);
        let file = ElfFile::parse(&bytes).expect("an executable");
        let dwarf = Dwarf::new(&file);
        let units = dwarf.units();
        check(&objects, &file, &dwarf, &units);
    }
}

fn address_of(file: &ElfFile<'_>, name: &str) -> u64 {
    let symbols = file.sections().symbols(file.data(), SHT_SYMTAB).expect("the symbols");
    let mut named = symbols.enumerate().map(|(_, one)| one);
    let found = named.find(|one| symbols.symbol_name(one).expect("a name") == name.as_bytes());
    found.unwrap_or_else(|| panic!("the symbol {name}")).st_value.get(LE)
}

#[test]
fn the_lines_and_the_functions_are_those_of_the_back_end() {
    on_both(|objects, file, dwarf, units| {
        assert_eq!(units.iter().map(Entry::name).collect::<Vec<_>>(), ["src/app.ts", "src/db.ts", "@program"]);
        // The unit of the program has the numbers of its types and no code.
        let units = &units[..2];
        for (object, unit) in objects.iter().zip(units) {
            let mut expected = Vec::new();
            let mut ranges = Vec::new();
            for function in &object.lines.functions {
                let name = symbol(&function.symbol);
                let start = address_of(file, &name);
                let end = start + u64::from(function.size);
                let entry = unit.child(&name);
                assert_eq!(entry.tag, dw::DW_TAG_subprogram);
                let code = [dw::DW_AT_low_pc, dw::DW_AT_high_pc].map(|at| entry.number(at));
                assert_eq!(code, [start, function.size.into()]);
                assert_eq!(entry.bytes(dw::DW_AT_frame_base), [dw::DW_OP_call_frame_cfa.0]);
                expected.extend(function.rows.iter().map(|row| Row {
                    address: start + u64::from(row.offset),
                    file: object.lines.files[row.file as usize].clone(),
                    line: row.line.into(),
                    column: row.column.into(),
                }));
                expected.push(Row { address: end, file: String::new(), line: 0, column: 0 });
                ranges.push((start, end, Vec::new()));
            }
            assert_eq!(dwarf.rows(unit.number(dw::DW_AT_stmt_list)), expected);
            assert_eq!(dwarf.list(".debug_rnglists", unit.number(dw::DW_AT_ranges)), ranges);
        }
        let get = units[0].child("src/app.ts::GET");
        let place = [dw::DW_AT_decl_file, dw::DW_AT_decl_line, dw::DW_AT_decl_column].map(|at| get.number(at));
        assert_eq!(place, [0, 8, 1]);
        assert!(units[0].children.iter().any(|child| child.name() == "src/app.ts::GET::{closure#0}"));
    });
}

#[test]
fn a_variable_is_where_the_code_has_it() {
    on_both(|_, _, dwarf, units| {
        let unit = &units[0];
        let get = unit.child("src/app.ts::GET");
        assert_eq!(get.children.iter().map(Entry::name).collect::<Vec<_>>(), ["user", "id"]);
        let (user, id) = (get.child("user"), get.child("id"));
        assert_eq!((user.tag, id.tag), (dw::DW_TAG_formal_parameter, dw::DW_TAG_variable));
        assert_eq!(unit.type_of(id).name(), "i64");
        for variable in [user, id] {
            let places = dwarf.list(".debug_loclists", variable.number(dw::DW_AT_location));
            assert!(!places.is_empty(), "{}", variable.name());
            let start = get.number(dw::DW_AT_low_pc);
            for (place, next) in places.iter().zip(places.iter().skip(1)) {
                assert!(place.1 <= next.0, "one place at a time");
            }
            assert!(places.iter().all(|(from, to, _)| *from >= start && *to <= start + get.number(dw::DW_AT_high_pc)));
        }
        // A cell of the environment: the address in the register, its first field, and the field of the cell.
        let arrow = unit.child("src/app.ts::GET::{closure#0}");
        let total = dwarf.list(".debug_loclists", arrow.child("total").number(dw::DW_AT_location));
        let (_, _, expression) = &total[0];
        assert!((dw::DW_OP_breg0.0..=dw::DW_OP_breg31.0).contains(&expression[0]), "{expression:?}");
        assert_eq!(expression[1..], [8, dw::DW_OP_deref.0, dw::DW_OP_plus_uconst.0, 8]);
        // A union in two registers has a piece for the tag, one for the hole and one for the payload.
        let value = unit.child("src/app.ts::show").child("value");
        let value = dwarf.list(".debug_loclists", value.number(dw::DW_AT_location));
        let sizes: Vec<u8> =
            value[0].2.windows(2).filter(|two| two[0] == dw::DW_OP_piece.0).map(|two| two[1]).collect();
        assert_eq!(sizes, [1, 7, 8], "{:?}", value[0]);
        let count = unit.child("count");
        assert_eq!((unit.type_of(count).name(), count.bytes(dw::DW_AT_location)[0]), ("i64", dw::DW_OP_addr.0));
        assert!(!unit.children.iter().any(|child| child.name().contains("@ready")));
    });
}

#[test]
fn an_object_of_the_frame_is_known_up_to_the_end_of_its_function() {
    on_both(|_, _, dwarf, units| {
        let local = units[0].child("src/app.ts::local");
        let end = local.number(dw::DW_AT_low_pc) + local.number(dw::DW_AT_high_pc);
        let place = |name: &str| {
            let places = dwarf.list(".debug_loclists", local.child(name).number(dw::DW_AT_location));
            let [(_, to, expression)] = &places[..] else { panic!("{places:?}") };
            assert_eq!(*to, end, "{name}");
            expression.clone()
        };
        // The variable is the address of the place, and the one that a field holds is in the place, 8 bytes after.
        let (cell, held) = (place("cell"), place("held"));
        assert_eq!((cell[0], cell[2..].to_vec()), (dw::DW_OP_fbreg.0, vec![dw::DW_OP_stack_value.0]));
        assert_eq!((held[0], held.len()), (dw::DW_OP_fbreg.0, 2));
        assert_eq!(held[1], cell[1] + 8);
    });
}

#[test]
fn the_variables_are_known_where_a_debugger_statement_stops() {
    on_both(|objects, file, dwarf, units| {
        // The code that stops is in a block out of the way of the rest, at the end of the function.
        let function = objects[0].lines.functions.iter().find(|f| f.symbol == "src/app.ts#stops").expect("the lines");
        let start = address_of(file, "src/app.ts::stops");
        let row_at = |offset: u32| function.rows.iter().rev().find(|row| row.offset <= offset).expect("a row");
        let returns = (0..function.size).rev().find(|offset| row_at(*offset).line == 82).expect("the return");
        let stop = (returns..function.size).find(|offset| row_at(*offset).line == 81).expect("the stop");
        // Before it the code asks for the debugger, and the variables stay where that call leaves them.
        let after = (0..returns).rev().find(|offset| row_at(*offset).line == 81).expect("the question");
        for name in ["total", "user"] {
            let place = units[0].child("src/app.ts::stops").child(name).number(dw::DW_AT_location);
            let places = dwarf.list(".debug_loclists", place);
            let at = |offset: u32| {
                let address = start + u64::from(offset);
                places.iter().find(|(from, to, _)| (*from..*to).contains(&address)).map(|(.., place)| place)
            };
            assert!(at(stop).is_some() && at(stop) == at(after), "{name} at {stop} and {after}: {places:?}");
        }
    });
}

/// The unit with the numbers of the types, and the number and the name of each one.
fn numbers(units: &[Entry]) -> Vec<(u64, String)> {
    let types = units.iter().find(|unit| unit.name() == "@program").expect("the unit of the program").child("rt_types");
    assert_eq!((types.tag, types.number(dw::DW_AT_byte_size)), (dw::DW_TAG_enumeration_type, 4));
    types.children.iter().map(|one| (one.number(dw::DW_AT_const_value), one.name().to_owned())).collect()
}

#[test]
fn a_variable_of_an_interface_is_described_as_the_object_that_it_has() {
    on_both(|_, _, dwarf, units| {
        let unit = &units[0];
        let greets = unit.child("src/app.ts::greets");
        let end = greets.number(dw::DW_AT_low_pc) + greets.number(dw::DW_AT_high_pc);
        let call = greets.children.iter().find(|one| one.tag == dw::DW_TAG_inlined_subroutine).expect("the call");
        // Two objects of one shape have the same header, and each one has its place.
        let place = |of: &Entry, name: &str| {
            let places = dwarf.list(".debug_loclists", of.child(name).number(dw::DW_AT_location));
            let [(_, to, expression)] = &places[..] else { panic!("{name}: {places:?}") };
            assert_eq!((*to, expression[0]), (end, dw::DW_OP_fbreg.0), "{name}");
            expression.clone()
        };
        assert_eq!(place(greets, "user"), place(call, "user"));
        assert_ne!(place(greets, "user"), place(greets, "first"));
        for of in [greets, call] {
            assert_eq!(unit.type_of(unit.type_of(of.child("user"))).name(), "src/app.ts::User");
        }
        // The code does not say which one of the two it has.
        assert_eq!(unit.type_of(unit.type_of(greets.child("either"))).name(), "object");
    });
}

#[test]
fn the_number_of_an_object_leads_to_its_type() {
    on_both(|_, _, _, units| {
        let numbers = numbers(units);
        let own: Vec<&(u64, String)> = numbers.iter().filter(|(number, _)| *number >= 256).collect();
        let named = |unit: &Entry, name: &str| -> Option<(String, Vec<String>)> {
            let alias = unit.children.iter().find(|one| one.name() == name)?;
            assert_eq!(alias.tag, dw::DW_TAG_typedef);
            let object = unit.type_of(unit.type_of(alias));
            Some((object.name().to_owned(), object.children.iter().map(|one| one.name().to_owned()).collect()))
        };
        let known: Vec<_> = own.iter().filter_map(|(_, name)| named(&units[0], name)).collect();
        let user = ["name", "age", "age?", "next", "tags"].map(str::to_owned).to_vec();
        assert!(known.contains(&("src/app.ts::User".to_owned(), user)), "{known:?}");
        assert!(known.contains(&("cell".to_owned(), vec!["value".to_owned()])), "{known:?}");
        // What the runtime makes has the numbers of `rt_gc::object::kind`.
        for (kind, object) in [(2, "string"), (3, "string[]")] {
            let (_, name) = numbers.iter().find(|(number, _)| *number == kind).expect("a kind of the runtime");
            assert_eq!(named(&units[0], name).expect("its type").0, object);
        }
    });
}

#[test]
fn a_debugger_goes_on_after_the_code_that_stops() {
    // `int3` leaves the counter after it. `brk` does not, and `gdb` would stop there for ever: the thread sends itself
    // the signal instead, `tkill(gettid(), SIGTRAP)`, and the counter is after the call.
    let expected = [
        (Target::X64, vec![0xcc]),
        (
            Target::Arm64,
            [0xd280_1648_u32, 0xd400_0001, 0xd280_00a1, 0xd280_1048, 0xd400_0001, 0xd503_201f]
                .into_iter()
                .flat_map(u32::to_le_bytes)
                .collect(),
        ),
    ];
    for (target, code) in expected {
        let objects = objects(target);
        let bytes = linked(&objects);
        let file = ElfFile::parse(&bytes).expect("an executable");
        let start = address_of(&file, "src/app.ts::stops");
        let (_, text) = file.sections().section_by_name(b".text").expect("the code");
        let from = usize::try_from(start - text.sh_addr.get(LE)).expect("64 bits");
        let function = objects[0].lines.functions.iter().find(|f| f.symbol == "src/app.ts#stops").expect("the lines");
        let own = &text.data(file.data()).expect("its bytes")[from..][..function.size as usize];
        assert!(own.windows(code.len()).any(|part| part == code), "{target:?}: {own:x?}");
    }
}

#[test]
fn an_inlined_call_has_its_code_its_place_and_its_variables() {
    on_both(|objects, file, dwarf, units| {
        let unit = &units[0];
        let sums = unit.child("src/app.ts::sums");
        let calls = |of: &Entry| -> Vec<Entry> {
            of.children.iter().filter(|child| child.tag == dw::DW_TAG_inlined_subroutine).cloned().collect()
        };
        let names = |of: &Entry| -> Vec<String> {
            let variables = of.children.iter().filter(|child| child.tag != dw::DW_TAG_inlined_subroutine);
            variables.map(|child| child.name().to_owned()).collect()
        };
        let origin = |call: &Entry| {
            let at = call.number(dw::DW_AT_abstract_origin);
            unit.children.iter().find(|child| child.at == at).expect("the function").clone()
        };
        let place =
            |call: &Entry| [dw::DW_AT_call_file, dw::DW_AT_call_line, dw::DW_AT_call_column].map(|a| call.number(a));
        let [first, second] = &*calls(sums) else { panic!("{sums:?}") };
        let [inner] = &*calls(first) else { panic!("{first:?}") };
        assert_eq!([place(first), place(inner), place(second)], [[0, 41, 5], [0, 51, 9], [0, 42, 5]]);
        assert_eq!(
            [names(sums), names(first), names(inner), names(second)],
            [vec!["n"], vec!["n"], vec!["result"], vec![]]
        );
        assert_eq!((origin(first).name(), origin(inner).name()), ("src/db.ts::twice", "rt:array/map.ts::add"));
        assert_eq!(origin(first).at, origin(second).at);
        assert_eq!(origin(first).number(dw::DW_AT_inline), u64::from(dw::DW_INL_inlined.0));
        // The code of a call has that of the ones inside it, as the rows of the back end say.
        let function = objects[0].lines.functions.iter().find(|f| f.symbol == "src/app.ts#sums").expect("the lines");
        let start = address_of(file, "src/app.ts::sums");
        for (call, numbers) in [(first, &[1, 2][..]), (inner, &[2]), (second, &[3])] {
            let ranges = dwarf.list(".debug_rnglists", call.number(dw::DW_AT_ranges));
            for offset in 0..function.size {
                let row = function.rows.iter().rev().find(|row| row.offset <= offset).expect("a row");
                let address = start + u64::from(offset);
                let inside = ranges.iter().any(|(from, to, _)| (*from..*to).contains(&address));
                assert_eq!(inside, numbers.contains(&row.call), "{offset}");
            }
        }
    });
}

/// The members of a structure: name, offset and the name of the type, `*` before the one of a pointer.
fn members(unit: &Entry, of: &Entry) -> Vec<(String, u64, String)> {
    let fields = of.children.iter().filter(|child| child.get(dw::DW_AT_data_member_location).is_some());
    let fields = fields.map(|field| {
        let ty = unit.type_of(field);
        let pointed = (ty.tag == dw::DW_TAG_pointer_type).then(|| format!("*{}", unit.type_of(ty).name()));
        let ty = pointed.unwrap_or_else(|| ty.name().to_owned());
        (field.name().to_owned(), field.number(dw::DW_AT_data_member_location), ty)
    });
    fields.collect()
}

fn member(name: &str, offset: u64, ty: &str) -> (String, u64, String) {
    (name.to_owned(), offset, ty.to_owned())
}

#[test]
fn the_types_have_the_layouts_of_the_runtime() {
    on_both(|_, _, _, units| {
        let unit = &units[0];
        let user = unit.type_of(unit.type_of(unit.child("src/app.ts::GET").child("user")));
        assert_eq!((user.name(), user.tag), ("src/app.ts::User", dw::DW_TAG_structure_type));
        let expected = [
            member("name", 16, "*string"),
            member("age", 24, "i32"),
            member("next", 32, "src/app.ts::User | undefined"),
            member("tags", 40, "*string[]"),
        ];
        assert_eq!(members(unit, user), expected);
        assert_eq!(user.number(dw::DW_AT_byte_size), 48);
        assert_eq!(user.child("age?").number(dw::DW_AT_data_bit_offset), 64);
        let next = unit.type_of(user.child("next"));
        assert_eq!((next.tag, unit.type_of(unit.type_of(next)).at), (dw::DW_TAG_typedef, user.at));
        let tags = unit.type_of(unit.type_of(user.child("tags")));
        let array = [member("length", 8, "i64"), member("capacity", 16, "i64"), member("elements", 24, "*")];
        assert_eq!(members(unit, tags), array);

        let union = unit.type_of(unit.child("src/app.ts::show").child("value"));
        assert_eq!((union.name(), union.number(dw::DW_AT_byte_size)), ("number | string | src/app.ts::User", 16));
        let tag = unit.type_of(union.child("tag"));
        let names: Vec<_> = tag.children.iter().map(|one| (one.name(), one.number(dw::DW_AT_const_value))).collect();
        assert_eq!(names, [("number", 0), ("string | src/app.ts::User", 1)]);
        let optional = unit.type_of(unit.child("src/app.ts::keep"));
        assert_eq!((optional.name(), optional.number(dw::DW_AT_byte_size)), ("i32 | null", 8));
        assert_eq!(members(unit, optional)[1], member("value", 4, "i32"));

        let total = units[1].child("src/db.ts::total");
        for (entry, name, word) in [
            (total.child("sum"), "bigint", "i64"),
            (total.child("none"), "null", "address"),
            (total, "undefined", "address"),
        ] {
            let ty = units[1].type_of(entry);
            assert_eq!((ty.tag, ty.name(), units[1].type_of(ty).name()), (dw::DW_TAG_typedef, name, word));
        }
    });
}
