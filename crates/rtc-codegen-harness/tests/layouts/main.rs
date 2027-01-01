//! The rows of `contracts/layouts.md`: each function of `rows.ts` and `rows.ir` gives a value, written by
//! compiled code, and its bytes are read here at the offsets of the contract and through the types of the runtime.

use std::ptr::NonNull;

use rt_abi::array::{Array, ELEMENTS_OFFSET};
use rt_abi::bigint;
use rt_abi::dynamic::Unknown;
use rt_abi::error::ErrorObject;
use rt_abi::header::{Header, Region};
use rt_abi::layouts::UNDEFINED;
use rt_abi::layouts::{Closure, Nullable, Optional, Union, Vtable};
use rt_abi::microtasks;
use rt_abi::object::kind;
use rt_abi::promise::{self, Promise, PromiseState, VALUE_OFFSET};
use rt_abi::string_object;
use rt_gc::TypeInfo;
use rtc_analysis::analyze;
use rtc_analysis::parallel::Here;
use rtc_codegen_common::backend::{Backend as _, BuildMode, CodegenOptions, Target};
use rtc_codegen_cranelift::Cranelift;
use rtc_codegen_harness::Program;
use rtc_lower::{Options, async_sm, lower, preempt};
use rtc_types::{File, check};

const HOST: Target = if cfg!(target_arch = "x86_64") { Target::X64 } else { Target::Arm64 };

/// The program with both files.
fn program() -> rtc_ir::Program {
    let text = include_str!("rows.ts");
    let input = [File { name: "main.ts", text }];
    let checked = check(&input);
    assert!(checked.diagnostics.is_empty(), "{:?}", checked.diagnostics);
    // The analysis keeps what an entry point reaches, and here each row is one.
    let functions = text.lines().filter_map(|line| {
        let line = line.strip_prefix("export ")?;
        line.strip_prefix("async ").unwrap_or(line).strip_prefix("function ")?.split_once('(')
    });
    let handlers = functions.map(|(name, _)| (0, name.to_owned())).collect();
    let analysis = analyze(&checked.program, &rtc_analysis::Options { handlers, ..Default::default() }, &Here);
    let lowered = lower(analysis, &input, Options::default());
    assert_eq!(lowered.unsupported, []);
    let mut program = lowered.program;
    async_sm::split(&mut program);
    preempt::add(&mut program);
    program.modules.push(rtc_ir::parser::parse(include_str!("rows.ir")).expect("the IR"));
    for module in &program.modules {
        assert_eq!(rtc_ir::verify::verify(module), Ok(()));
    }
    program
}

/// An object of the program.
#[derive(Clone, Copy)]
struct Object(NonNull<u8>);

impl Object {
    fn at<T>(self, offset: usize) -> T {
        // SAFETY: each test reads a value inside the object whose type its row gives.
        unsafe { self.0.byte_add(offset).cast::<T>().read() }
    }

    fn header(self) -> Header {
        self.at(0)
    }

    /// The size its type is registered with.
    fn size(self) -> u32 {
        TypeInfo::of(self.header().type_id()).size
    }

    fn object(self, offset: usize) -> Self {
        Self(NonNull::new(self.at(offset)).expect("an object"))
    }

    fn text(self) -> String {
        assert_eq!(self.header().type_id(), kind::STRING);
        // SAFETY: a string of the program.
        String::from_utf8(unsafe { string_object::bytes(self.0) }.to_vec()).expect("a text")
    }
}

/// Calls functions of the program.
struct Rows(Program);

impl Rows {
    /// The object that a function with one argument gives. One without parameters does not look at it.
    fn give<A>(&self, name: &str, argument: A) -> Object {
        let function = self.0.function(name);
        // SAFETY: the functions of the rows take nothing or an `A`, and give a pointer.
        let function = unsafe { std::mem::transmute::<*const (), extern "C-unwind" fn(A) -> *mut u8>(function) };
        Object(NonNull::new(function(argument)).expect("an object"))
    }

    fn row(&self, name: &str) -> Object {
        self.give(&format!("main.ts::{name}"), 0_u64)
    }
}

#[test]
fn compiled_code_writes_the_layouts_of_the_contract() {
    let compiled = Cranelift.compile_program(&program(), &CodegenOptions::new(HOST, BuildMode::Development));
    let objects = compiled.unwrap_or_else(|error| panic!("{error}"));
    let files: Vec<&[u8]> = objects.iter().map(|object| &*object.bytes).collect();
    let rows = Rows(Program::load(&files));
    for row in [
        objects_and_optionals,
        unions,
        arrays,
        closures,
        numbers_out_of_line,
        classes,
        scalars_of_the_ir,
        decimals,
        promises,
        continuations,
        errors,
    ] {
        rows.0.run(|| row(&rows));
    }
}

fn objects_and_optionals(rows: &Rows) {
    // { id: number; name: string; active: boolean }, the struct of story 1.
    let user = rows.row("object");
    let header = user.header();
    // Each row is a handler, and what a handler makes for its result lives in the arena of the request.
    assert!(header.type_id() >= kind::FIRST_PROGRAM && header.region() == Region::Arena);
    assert_eq!((user.at::<f64>(8), user.object(16).text(), user.at::<u8>(24)), (7.5, "Ada".to_owned(), 1));
    assert_eq!(user.size(), 32);

    // The bits of `a` and `b` in byte 8; `text` is absent when it holds `undefined`.
    let none = rows.give("main.ts::presence", false);
    assert_eq!((none.at::<u8>(8), none.at::<usize>(16), none.at::<u8>(32)), (0, UNDEFINED, 1));
    let all = rows.give("main.ts::presence", true);
    assert_eq!((all.at::<u8>(8), all.at::<u8>(9), all.at::<f64>(24), all.at::<u8>(32)), (3, 1, 2.5, 1));
    assert_eq!((all.object(16).text(), all.size()), ("t".to_owned(), 40));

    let pointers = rows.row("pointers");
    assert_eq!((pointers.at::<usize>(8), pointers.at::<usize>(16)), (0, UNDEFINED));
    assert_eq!((pointers.object(24).at::<f64>(8), pointers.size()), (7.5, 32));

    let small = rows.row("optionals");
    assert_eq!(small.at::<Optional<u8>>(8).get(), Nullable::Null);
    assert_eq!(small.at::<Optional<f64>>(16).get(), Nullable::Value(-3.5));
    assert_eq!(small.at::<Optional<f64>>(32).get(), Nullable::Undefined);
    assert_eq!(small.size(), 48);

    assert_eq!(rows.give("empty_object", 0_u64).size(), 8);
}

fn unions(rows: &Rows) {
    // The tags follow the order of the kinds: `boolean`, `f64`, pointers.
    let mixed = rows.row("unions");
    let members = [8, 24, 40].map(|at| mixed.at::<Union<1>>(at));
    assert_eq!(members.map(|union| union.tag()), [0, 1, 2]);
    // SAFETY: the members the tags say.
    let payloads = unsafe { (members[0].payload::<u8>(), members[1].payload::<f64>()) };
    assert_eq!(payloads, (1, -1.5));
    assert_eq!(mixed.object(48).text(), "u");
    // `string | number | null`: null is held as a pointer.
    assert_eq!((mixed.at::<u8>(56), mixed.at::<usize>(64), mixed.size()), (1, 0, 72));

    // A closure makes the payload of 16 bytes.
    let wide = rows.row("wide");
    let union = wide.at::<Union<2>>(8);
    // SAFETY: the last kind of the union is the closure.
    let closure = unsafe { union.payload::<Closure>() };
    assert_eq!((union.tag(), closure.env.is_null(), wide.size(), call(closure, 2.0)), (2, true, 32, 3.0));

    // i8 | i16 | i32 | f32 | i64 | f64 | str | bigint
    let narrow = rows.give("narrow_unions", 0_u64);
    let members = [8, 24, 40].map(|at| narrow.at::<Union<1>>(at));
    assert_eq!(members.map(|union| union.tag()), [1, 3, 7]);
    // SAFETY: the members the tags say.
    let payloads = unsafe { (members[0].payload::<i16>(), members[1].payload::<f32>(), members[2].payload::<u64>()) };
    assert_eq!(payloads, (-2, 1.5, 13));
    assert_eq!(narrow.at::<Optional<i32>>(56).get(), Nullable::Value(-9));
    assert_eq!(narrow.at::<Optional<u8>>(64).get(), Nullable::Undefined);
}

/// The type and the size of the elements of an array, after checking its buffer.
fn elements(array: Object) -> (u32, u32) {
    assert!(array.header().type_id() >= kind::FIRST_PROGRAM, "each type of array is a type of the program");
    assert_eq!(array.size(), 32);
    let start = array.at::<Array>(0).buffer().expect("a buffer");
    // SAFETY: the buffer of an array of the program.
    let start = unsafe { start.as_ref() };
    assert_eq!(start.header.type_id(), kind::ELEMENTS);
    (start.elem_type, start.elem_size)
}

fn arrays(rows: &Rows) {
    let numbers = rows.row("numbers");
    let (length, capacity) = (numbers.at::<i64>(8), numbers.at::<i64>(16));
    assert_eq!((length, capacity, elements(numbers)), (5, 8, (kind::RAW, 8)));
    let first = numbers.object(24);
    assert_eq!(first.at::<[u64; 5]>(0), [0.0_f64, 1.5, 3.0, 4.5, 6.0].map(f64::to_bits));
    assert!((first.0.addr().get() - ELEMENTS_OFFSET).is_multiple_of(16));

    let booleans = rows.row("booleans");
    assert_eq!((booleans.object(24).at::<[u8; 3]>(0), elements(booleans)), ([1, 0, 1], (kind::RAW, 1)));

    let empty = rows.row("empty");
    assert_eq!([8, 16, 24].map(|at| empty.at::<u64>(at)), [0, 0, 0]);

    let mixed = rows.row("mixed");
    assert_eq!(elements(mixed), (kind::UNION_16, 16));
    let first = mixed.object(24);
    assert_eq!((first.at::<u8>(0), first.object(8).text()), (1, "a".to_owned()));
    assert_eq!((first.at::<u8>(16), first.at::<f64>(24)), (0, 4.0));

    let words = rows.give("words", 0_u64);
    assert_eq!((words.at::<i64>(16), words.object(24).at::<i32>(0), elements(words)), (3, -1, (kind::RAW, 4)));
}

/// Calls a closure that takes and gives a number.
fn call(closure: Closure, argument: f64) -> f64 {
    // SAFETY: the closures of the rows have this type, with their environment first.
    let code = unsafe { std::mem::transmute::<*const (), extern "C-unwind" fn(*mut u8, f64) -> f64>(closure.code) };
    code(closure.env, argument)
}

fn closures(rows: &Rows) {
    let object = rows.give("main.ts::closures", 10.0_f64);
    let [bare, bound] = [8, 24].map(|at| object.at::<Closure>(at));
    assert!(bare.env.is_null() && !bound.env.is_null());
    assert_eq!((call(bare, 4.0), call(bound, 1.0), call(bound, 2.0)), (8.0, 11.0, 13.0));
    assert_eq!(object.size(), 40);
}

fn numbers_out_of_line(rows: &Rows) {
    for (object, sign) in [(rows.row("bigints"), 0), (rows.give("negative_bigints", 0_u64), 1)] {
        let small = if sign == 0 { 5 } else { -5 };
        assert_eq!(object.at::<u64>(8), bigint::inline(small).expect("a small value"));
        let limbs = object.object(16);
        // 2 × 2^64 + 3, with the sign apart and the least significant limb first.
        assert_eq!((limbs.header().type_id(), limbs.at::<u32>(8), limbs.at::<u32>(12)), (kind::BIGINT, sign, 2));
        assert_eq!((limbs.at::<u64>(16), limbs.at::<u64>(24)), (3, 2));
    }
}

fn classes(rows: &Rows) {
    let (animal, bird) = (rows.row("animal"), rows.row("bird"));
    let vtables = [animal, bird].map(|object| object.at::<*const Vtable>(8));
    let ids = [animal, bird].map(|object| object.header().type_id());
    // SAFETY: the vtables of two classes, with the two methods of `Animal`.
    unsafe {
        assert_eq!(vtables.map(|vtable| (*vtable).class_id), ids);
        assert_eq!((*vtables[1]).superclass, vtables[0]);
        assert!((*vtables[0]).superclass.is_null());
        assert!(Vtable::inherits(vtables[1], ids[0]) && !Vtable::inherits(vtables[0], ids[1]));
        let slots = vtables.map(|vtable| [0, 1].map(|slot| Vtable::slot(vtable, slot)));
        let method = |code: *const (), of: Object| {
            std::mem::transmute::<*const (), extern "C-unwind" fn(*mut u8) -> f64>(code)(of.0.as_ptr())
        };
        assert_eq!((method(slots[0][0], animal), method(slots[0][1], animal)), (1.0, 4.0));
        assert_eq!((method(slots[1][0], bird), method(slots[1][1], bird)), (1.0, 2.0));
        assert_eq!(slots[0][0], slots[1][0], "a method nobody overrides is one function");
    }
    assert_eq!((animal.at::<f64>(16), animal.at::<u8>(24), animal.size()), (3.0, 1, 32));
    // The first field of the subclass goes inside the padding of the superclass.
    assert_eq!((bird.at::<f64>(16), bird.at::<u8>(24), bird.at::<u8>(25), bird.at::<f64>(32)), (3.0, 1, 1, 2.0));
    assert_eq!(bird.size(), 40);

    // No method of this tree is overridden, so there is no vtable.
    let derived = rows.row("derived");
    assert_eq!((derived.at::<f64>(8), derived.at::<u8>(16), derived.at::<u8>(17)), (1.25, 1, 1));
    assert_eq!((derived.at::<f64>(24), derived.size()), (6.5, 32));
}

fn scalars_of_the_ir(rows: &Rows) {
    let object = rows.give("scalars", 0_u64);
    assert_eq!((object.at::<i8>(8), object.at::<i16>(10), object.at::<i8>(12), object.at::<i32>(16)), (-1, -2, 3, -4));
    assert_eq!((object.at::<i8>(20), object.at::<i64>(24), object.at::<f32>(32)), (-1, -5, 1.5));
    assert_eq!((object.at::<u8>(36), object.at::<i8>(37), object.at::<i32>(40), object.size()), (1, 3, -4, 48));
}

fn decimals(rows: &Rows) {
    let object = rows.give("decimals", 0_u64);
    // The coefficient, the sign in the bit 96 and the scale from the bit 97.
    let price = 1250 + (1 << 96) + (2 << 97);
    assert_eq!((object.at::<i8>(8), object.at::<u128>(16), object.at::<i8>(32)), (1, price, 1));
    // In a union it is at the byte 8 of it, and zero has no sign.
    assert_eq!((object.at::<u8>(40), object.at::<[u64; 2]>(48), object.size()), (1, [0, 1 << 33], 64));

    let list = rows.give("decimal_list", 0_u64);
    assert_eq!((list.at::<i64>(8), elements(list)), (2, (kind::RAW, 16)));
    let first = list.object(24);
    let largest = 10_u128.pow(28) - 1;
    assert_eq!((first.at::<u128>(0), first.at::<u128>(16)), (largest + (3 << 97), 3));
}

fn continuations(rows: &Rows) {
    let gate = rows.give("pending", 0_u64);
    let function = rows.0.function("main.ts::waits");
    // SAFETY: the function takes the promise and a number, and gives a promise.
    let waits = unsafe { std::mem::transmute::<*const (), extern "C-unwind" fn(*mut u8, f64) -> *mut u8>(function) };
    let results = [1.0, 2.0].map(|by| Object(NonNull::new(waits(gate.0.as_ptr(), by)).expect("a promise")));
    let last = gate.object(16);
    let first = last.object(24);
    for (waiting, result) in [(first, results[0]), (last, results[1])] {
        assert_eq!((waiting.header().type_id(), waiting.size()), (kind::CONTINUATION, 72));
        // The function runs in an arena, so its state is there, and the promise and what waits for it are in the heap.
        assert!(waiting.header().region() == Region::Heap && waiting.at::<u32>(32) != 0);
        assert_eq!(
            (waiting.at::<usize>(16), waiting.at::<i64>(56)),
            (0, 0),
            "no other state and no code with a number"
        );
        assert!(waiting.at::<usize>(8) != 0 && waiting.at::<usize>(64) != 0, "what goes on, and the call that waits");
        // The state starts with the point it goes on from and, at the byte 16, the promise of the function.
        assert_eq!(waiting.object(40).object(16).0, result.0);
    }
    assert_eq!(first.at::<usize>(24), 0, "nothing waited before it");

    let value = 1.5_f64;
    // SAFETY: a promise of a number, with a number.
    unsafe { promise::resolve(gate.0, std::ptr::from_ref(&value).cast()) }.expect("the value of the heap");
    microtasks::run();
    assert_eq!(results.map(|result| result.at::<u64>(VALUE_OFFSET)), [2.5_f64, 3.5].map(f64::to_bits));
}

fn promises(rows: &Rows) {
    let fulfilled = rows.give("fulfilled", 0_u64);
    let start = fulfilled.at::<Promise>(0);
    assert_eq!(start.state, PromiseState::Fulfilled);
    assert_eq!((fulfilled.at::<f64>(VALUE_OFFSET), fulfilled.size()), (2.5, 40));

    let pending = rows.give("pending", 0_u64);
    let start = pending.at::<Promise>(0);
    assert_eq!((start.state, start.flags, start.continuations.is_null()), (PromiseState::Pending, 0, true));

    let error = rows.give("error", 0_u64);
    let rejected = rows.give("rejected", error.0);
    let start = rejected.at::<Promise>(0);
    assert_eq!((start.state, start.reason), (PromiseState::Rejected, error.0.as_ptr()));
}

fn errors(rows: &Rows) {
    // The runtime makes the error, and compiled code reads it.
    let error = rows.give("error", 0_u64);
    let start = error.at::<ErrorObject>(0);
    assert_eq!((error.size(), start.vtable.is_null()), (80, true));
    assert_eq!((start.presence, start.cause.get()), (0, Unknown::UNDEFINED));
    let texts = rows.give("error_texts", error.0);
    let [name, message, code] = [8, 16, 24].map(|at| texts.object(at).text());
    assert_eq!((&*name, &*message, &*code), ("ReferenceError", "Cannot access 'x' before initialization", "ERR_TDZ"));
}
