//! The decoders of `rt:json`: for each type, a function that reads its value from an indexed text, in one
//! pass, and notes every problem. A value that is wrong is gone over and leaves an empty one, which nobody sees: the
//! caller throws the problems.
//!
//! What a type asks is the same as for its validator. An issue is noted with how many marks of the index are
//! before its value, and the library asks for the paths once the text ends.

use rtc_analysis::escape::Region as Decision;
use rtc_analysis::json_schema::{literal_text, shown};
use rtc_analysis::validated::{Asked, JSON_NATIVES, Kind};
use rtc_ir::inst::IntCond;
use rtc_ir::{BlockId, Op, Signature, Type, Value};
use rtc_swc::ast::Expr;
use rtc_swc::common::Span;
use rtc_types::intern::{Property, TypeId, well_known};

mod parts;

use crate::alloc::REGION_HEAP;
use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::functions::emit;
use crate::integers::ir_type;
use crate::validate_gen::{MOST_ISSUES, PARTS_OF_ISSUE, Walk, expected_of};

/// The words of a reader (`contracts/api-rt-abi-json.md`): the marks before the next token, the open containers and
/// the last value read.
const MARK: i64 = 0;
const DEPTH: i64 = 1;
const VALUE: i64 = 11;

/// What the functions that read a scalar say when they read it.
const READ: i64 = 1;
/// What `rt_json_read_more` says when there is another entry.
const HAS_MORE: i64 = 1;
/// What `rt_json_read_place` says for the first name.
const FIRST_NAME: i64 = 2;
/// The greatest number, as an issue shows it.
const GREATEST: &str = "1.7976931348623157e+308";

/// The kinds of value that `rt_json_read_next` tells, and the words for them. The first one is of no value.
const WORDS: [&str; 7] = ["undefined", "null", "boolean", "number", "string", "array", "object"];
const NO_VALUE: i64 = 0;
const NULL: i64 = 1;
const BOOLEAN: i64 = 2;
const NUMBER: i64 = 3;
const TEXT: i64 = 4;
const LIST: i64 = 5;
const OBJECT: i64 = 6;

/// What the code of a decoder has at hand: the text, its reader, where the issues go and the function that runs the
/// refinements of the program, with the ones that make a `decimal` and an object of a class from their texts.
#[derive(Clone, Copy)]
struct Reading {
    text: Value,
    reader: Value,
    parts: Value,
    refine: Value,
    decimal: Value,
    object: Value,
}

impl Reading {
    /// The first of `values`, and the ones after it.
    fn of(values: &[Value]) -> Option<(Self, &[Value])> {
        let ([text, reader, parts, refine, decimal, object], rest) = values.split_first_chunk()?;
        let reading =
            Self { text: *text, reader: *reader, parts: *parts, refine: *refine, decimal: *decimal, object: *object };
        Some((reading, rest))
    }

    /// The values that [`Self::of`] takes.
    fn values(self) -> [Value; 6] {
        [self.text, self.reader, self.parts, self.refine, self.decimal, self.object]
    }
}

/// The names of the fields of an object in the text.
#[derive(Clone, Copy)]
enum Names {
    /// Those of the type.
    Own,
    /// Those of a codec, and whether another one is an issue.
    Given { names: Value, is_strict: Value },
}

/// What an issue says of the value that is `mark` marks into the text.
#[derive(Clone, Copy)]
struct Found<'t> {
    mark: Value,
    /// What goes after the path of the value.
    end: &'t str,
    code: &'t str,
    expected: &'t str,
    /// The kind of the value.
    kind: Value,
}

/// A type that is read, with the type of its values here.
#[derive(Clone, Copy)]
struct Goal<'t> {
    asked: &'t Asked,
    target: &'t Type,
    span: Span,
}

/// The kind of the value of a text that `kind` takes; none for one that no text has or that takes any.
fn kind_in_text(kind: &Kind) -> Option<i64> {
    Some(match kind {
        Kind::Null => NULL,
        Kind::Boolean | Kind::BooleanLiteral(_) => BOOLEAN,
        Kind::Number | Kind::NumberLiteral(_) | Kind::Native(_) | Kind::Decimal => NUMBER,
        // The commands refuse the classes that no text writes.
        Kind::Text | Kind::TextLiteral(_) | Kind::Instance(_) => TEXT,
        Kind::List(_) | Kind::Tuple(_) => LIST,
        Kind::Object(_) => OBJECT,
        Kind::Unknown | Kind::Undefined | Kind::Union(_) => return None,
    })
}

/// The names of `properties`, one in each line, as `rt_json_read_place` takes them.
fn lines_of(properties: &[Property]) -> String {
    let names = properties.iter().map(|property| property.name.replace('\\', "\\\\").replace('\n', "\\n"));
    names.collect::<Vec<_>>().join("\n")
}

impl ModuleCx<'_> {
    /// The word for what `asked` asks of a text: the name of the class for an object of one.
    fn word_in_text(&self, asked: &Asked) -> String {
        let Kind::Instance(ty) = asked.kind else { return expected_of(std::slice::from_ref(asked)) };
        let program = self.program();
        program.class_of_instance(ty).map_or_else(String::new, |class| program.classes[class].name.clone())
    }
}

impl FunctionCx<'_, '_> {
    /// The call at `span` of `name`, a function of the library that takes a type of the program.
    pub fn about_type(&mut self, name: &str, args: &[&Expr], span: Span) -> Lower<Value> {
        if JSON_NATIVES.contains(&name) {
            return self.about_decoding(name, args, span);
        }
        self.about_validation(name, args, span)
    }

    /// The same for one of the natives of `std/json/native.ts`.
    fn about_decoding(&mut self, name: &str, args: &[&Expr], span: Span) -> Lower<Value> {
        let Some(ty) = self.cx.given(span).first().copied() else { return self.fail(span, "a decoder of no type") };
        let values = args.iter().map(|arg| self.expr(arg)).collect::<Lower<Vec<Value>>>()?;
        match (name, values.as_slice()) {
            ("fieldNames", []) => {
                let asked = self.cx.asked(ty, span)?;
                let names =
                    if let Kind::Object(properties) = &asked.kind { lines_of(properties) } else { String::new() };
                Ok(self.string(&names))
            }
            ("decoded", given) if let Some((reading, [])) = Reading::of(given) => self.decoded(ty, reading, span),
            ("decodedAs", given) if let Some((reading, [names, is_strict])) = Reading::of(given) => {
                let asked = self.cx.asked(ty, span)?;
                if !matches!(asked.kind, Kind::Object(_)) {
                    return self.decoded(ty, reading, span);
                }
                self.decoded_by_function(&asked, reading, Names::Given { names: *names, is_strict: *is_strict }, span)
            }
            _ => self.fail(span, format!("the arguments of `{name}`")),
        }
    }

    /// Reads the next value as a `ty`.
    fn decoded(&mut self, ty: TypeId, reading: Reading, span: Span) -> Lower<Value> {
        let asked = self.cx.asked(ty, span)?;
        if asked.kind.is_nested() || matches!(asked.kind, Kind::Union(_)) {
            return self.decoded_by_function(&asked, reading, Names::Own, span);
        }
        let target = self.cx.value_type(asked.ty, span)?;
        self.read_simple(Goal { asked: &asked, target: &target, span }, reading)
    }

    /// Reads a value with parts with the function of its type, which is made the first time.
    fn decoded_by_function(&mut self, asked: &Asked, reading: Reading, names: Names, span: Span) -> Lower<Value> {
        let target = self.cx.value_type(asked.ty, span)?;
        let what = if matches!(names, Names::Own) { "read" } else { "read_as" };
        let short = self.cx.short_name(asked.ty);
        let name = format!("{}#@{what}.{short}", self.cx.out.name);
        let mut args = reading.values().to_vec();
        if let Names::Given { names, is_strict } = names {
            args.extend([names, is_strict]);
        }
        if self.cx.made.insert(name.clone()) {
            let params = args.iter().map(|arg| self.ty(*arg)).collect();
            let signature = Signature::new(params, target.clone());
            emit(self.cx, name.clone(), span, &signature, None, |f, params| {
                let Some((reading, rest)) = Reading::of(params) else {
                    return f.fail(span, "a decoder without its text");
                };
                let names = match rest {
                    [names, is_strict] => Names::Given { names: *names, is_strict: *is_strict },
                    _ => Names::Own,
                };
                let goal = Goal { asked, target: &target, span };
                match &asked.kind {
                    Kind::Object(properties) => f.read_object(goal, properties, reading, names),
                    Kind::List(element) => f.list_in_text(goal, *element, reading),
                    Kind::Tuple(elements) => f.read_tuple(goal, elements, reading),
                    Kind::Union(members) => f.read_union(goal, members, reading),
                    _ => f.fail(span, "a value without parts"),
                }
            })?;
        }
        Ok(self.call_op(Op::Call { function: name, args }, target))
    }

    /// Calls `name`, a function that takes the text and its reader, and then `others`.
    fn read_with(&mut self, name: &str, reading: Reading, others: &[Value]) -> Value {
        let reader = self.cast(reading.reader, &Type::Ptr);
        self.call_runtime(name, [reading.text, reader].iter().chain(others).copied().collect())
    }

    /// The word of the reader at `place`.
    fn reader_word(&mut self, reading: Reading, place: i64) -> Value {
        let at = self.int(Type::I64, place);
        self.element(reading.reader, at, &Type::I64)
    }

    /// The last number read.
    fn last_number(&mut self, reading: Reading) -> Value {
        let words = self.cast(reading.reader, &Type::Ptr);
        let words = self.cast(words, &Type::array(Type::F64));
        let at = self.int(Type::I64, VALUE);
        self.element(words, at, &Type::F64)
    }

    /// Goes on in a new block when `value` is `known`, and gives the block of the other values.
    fn when_equal(&mut self, value: Value, known: i64) -> BlockId {
        let known = self.int(Type::I64, known);
        let is_it = self.compare(IntCond::Eq, value, known);
        self.go_on_when(is_it)
    }

    /// Goes on in a new block when `holds`, and gives the other one.
    fn go_on_when(&mut self, holds: Value) -> BlockId {
        let (yes, no) = (self.body.block(), self.body.block());
        self.body.branch(holds, yes, no);
        self.body.go_to(yes);
        no
    }

    /// Goes on when `is_right`, and notes `found` before when it is not.
    fn expect_in_text(&mut self, is_right: Value, reading: Reading, found: Found<'_>) -> Lower<()> {
        let wrong = self.go_on_when(is_right);
        let next = self.body.block();
        self.body.jump(next);
        self.body.go_to(wrong);
        self.note_found(reading, found)?;
        self.body.jump(next);
        self.body.go_to(next);
        Ok(())
    }

    /// Adds an issue with the function that does it, unless there are too many.
    fn note_found(&mut self, reading: Reading, found: Found<'_>) -> Lower<()> {
        let name = format!("{}#@found", self.cx.out.name);
        let (end, code, expected) = (self.string(found.end), self.string(found.code), self.string(found.expected));
        let args = vec![reading.parts, found.mark, end, code, expected, found.kind];
        if self.cx.made.insert(name.clone()) {
            let params = args.iter().map(|arg| self.ty(*arg)).collect();
            let signature = Signature::new(params, Type::Void);
            emit(self.cx, name.clone(), self.source, &signature, None, |f, params| {
                let parts = params[0];
                let (length, most) = (f.length(parts), f.int(Type::I64, MOST_ISSUES * PARTS_OF_ISSUE));
                let has_room = f.compare(IntCond::Slt, length, most);
                let full = f.go_on_when(has_room);
                let digits = f.text_of_native(params[1], REGION_HEAP);
                let path = f.join_text(digits, params[2], REGION_HEAP);
                let kind = f.word_for(params[5]);
                let message = f.string("");
                for part in [path, params[3], params[4], kind, message] {
                    f.push(parts, part);
                }
                f.body.jump(full);
                f.body.go_to(full);
                f.body.end(Op::Return(None));
                Ok(())
            })?;
        }
        self.body.effect(Op::Call { function: name, args });
        Ok(())
    }

    /// The word for `kind`, what `rt_json_read_next` tells.
    fn word_for(&mut self, kind: Value) -> Value {
        let (after, word) = self.join(Type::Str);
        for (known, text) in (0..).zip(WORDS) {
            let next = self.when_equal(kind, known);
            let text = self.string(text);
            self.body.jump_with(after, text);
            self.body.go_to(next);
        }
        self.body.end(Op::Unreachable);
        self.body.go_to(after);
        word
    }

    /// An empty value of `ty`, for one that could not be read.
    fn empty_value(&mut self, ty: &Type, span: Span) -> Lower<Value> {
        Ok(match ty {
            Type::I1 => self.boolean(false),
            Type::F64 => self.number(0.0),
            Type::F32 => {
                let zero = self.number(0.0);
                self.widened(zero, ty)
            }
            Type::Str => self.string(""),
            Type::Undefined => self.undefined(),
            Type::Null => self.body.emit(Op::Null, Type::Null),
            Type::Ptr => {
                let null = self.body.emit(Op::Null, Type::Null);
                self.cast(null, ty)
            }
            Type::Union(_) => {
                let first = self.cx.members(ty).first().cloned().unwrap_or(Type::Undefined);
                let value = self.empty_value(&first, span)?;
                self.convert(value, ty, span)?
            }
            Type::Array(element) => {
                let none = self.int(Type::I64, 0);
                self.new_array(element, none, Decision::Heap)
            }
            Type::Struct(_) => self.alloc(ty.clone(), Decision::Heap),
            ty if ty.int_bits().is_some() => self.int(ty.clone(), 0),
            _ => return self.fail(span, format!("an empty value of type {ty}")),
        })
    }

    /// Reads a value without parts.
    fn read_simple(&mut self, goal: Goal<'_>, reading: Reading) -> Lower<Value> {
        let Goal { asked, target, span } = goal;
        if asked.kind == Kind::Unknown {
            return Ok(self.read_unknown(reading));
        }
        let out = self.body.var(target.clone());
        let none = self.empty_value(target, span)?;
        self.body.set(out, none);
        let done = self.body.block();
        let mark = self.reader_word(reading, MARK);
        let kind = self.read_with("rt_json_read_next", reading, &[]);
        let wrong = if asked.kind == Kind::Decimal {
            // A `decimal` is written as a string, which keeps its digits in any reader.
            let (number, text) = (self.int(Type::I64, NUMBER), self.int(Type::I64, TEXT));
            let is_number = self.compare(IntCond::Eq, kind, number);
            let is_text = self.compare(IntCond::Eq, kind, text);
            let is_right = self.binary(rtc_ir::inst::BinaryOp::Bor, is_number, is_text, Type::I1);
            self.go_on_when(is_right)
        } else {
            self.when_equal(kind, kind_in_text(&asked.kind).unwrap_or(NO_VALUE))
        };
        let word = self.cx.word_in_text(asked);
        let found = Found { mark, end: "", code: "type", expected: &word, kind };
        let value = self.read_right_kind(goal, reading, (found, done))?;
        let value = self.convert(value, target, span)?;
        self.body.set(out, value);
        self.body.jump(done);
        self.body.go_to(wrong);
        let literal = literal_text(&asked.kind);
        let is_literal = asked.kind.is_literal();
        let found = if is_literal { Found { code: "enum", expected: &literal, ..found } } else { found };
        self.note_found(reading, found)?;
        self.read_with("rt_json_read_skip", reading, &[]);
        self.body.jump(done);
        self.body.go_to(done);
        Ok(self.body.get(out))
    }

    /// Reads a value of any type.
    fn read_unknown(&mut self, reading: Reading) -> Value {
        let (unknown, one) = (self.cx.unknown(), self.int(Type::I64, 1));
        let made = self.new_array(&unknown, one, Decision::Heap);
        let list = self.cast(made, &Type::Ptr);
        self.read_with("rt_json_read_unknown", reading, &[list]);
        let first = self.int(Type::I64, 0);
        self.element(made, first, &unknown)
    }

    /// Reads a value whose kind is right. Where it is no value of the type, it notes the issue and goes to `done`.
    fn read_right_kind(&mut self, goal: Goal<'_>, reading: Reading, to: (Found<'_>, BlockId)) -> Lower<Value> {
        match &goal.asked.kind {
            Kind::Null => {
                self.read_with("rt_json_read_scalar", reading, &[]);
                Ok(self.body.emit(Op::Null, Type::Null))
            }
            Kind::Boolean => Ok(self.read_literal(Some(BOOLEAN), reading)),
            Kind::Number => self.read_number(goal, &Type::F64, reading, to),
            Kind::Native(native) => {
                let ty = ir_type(*native);
                let Some(bits) = ty.int_bits() else { return self.read_number(goal, &ty, reading, to) };
                let is_unsigned = native.range().is_some_and(|(least, _)| least == 0);
                let shape = [self.int(Type::I32, i64::from(bits)), self.int(Type::I8, i64::from(is_unsigned))];
                let status = self.read_with("rt_json_read_integer", reading, &shape);
                self.go_on_when_read(status, reading, (Found { code: "integer", ..to.0 }, to.1))?;
                let word = self.reader_word(reading, VALUE);
                let value = self.count(word, &ty);
                self.refined_in_text(goal, value, reading, to.0.mark)
            }
            Kind::Decimal => {
                let status = self.read_with("rt_json_read_is_decimal", reading, &[]);
                let wrong = self.when_equal(status, READ);
                self.leave_from(wrong, reading, to, true)?;
                let digits = self.read_with("rt_json_read_decimal", reading, &[]);
                let region = self.int(Type::I8, REGION_HEAP);
                let text = self.call_runtime("rt_decimal_to_string", vec![digits, region]);
                let Type::Closure(signature) = self.ty(reading.decimal) else {
                    return self.fail(goal.span, "the maker of a `decimal`");
                };
                Ok(self.call_op(Op::CallIndirect { closure: reading.decimal, args: vec![text] }, signature.ret.clone()))
            }
            Kind::Instance(ty) => self.read_object_of_class(*ty, goal, reading, to),
            Kind::Text => {
                let text = self.read_literal(Some(TEXT), reading);
                self.refined_in_text(goal, text, reading, to.0.mark)
            }
            literal => {
                let value = self.read_literal(kind_in_text(literal), reading);
                let known = self.only_value(literal);
                let is_it = self.strict_equal(value, known, goal.span)?;
                let wrong = self.go_on_when(is_it);
                let found = Found { code: "enum", expected: &literal_text(literal), ..to.0 };
                self.leave_from(wrong, reading, (found, to.1), false)?;
                Ok(value)
            }
        }
    }

    /// Reads the text of an object of the class whose instances have the type `ty`.
    fn read_object_of_class(
        &mut self,
        ty: TypeId,
        goal: Goal<'_>,
        reading: Reading,
        (found, done): (Found<'_>, BlockId),
    ) -> Lower<Value> {
        let class = self.cx.word_in_text(goal.asked);
        let Type::Closure(signature) = self.ty(reading.object) else {
            return self.fail(goal.span, "the maker of the objects of a class");
        };
        let text = self.read_literal(Some(TEXT), reading);
        let args = vec![self.string(&class), text];
        let made = self.call_op(Op::CallIndirect { closure: reading.object, args }, signature.ret.clone());
        let is_one = self.is_a(made, (well_known::UNKNOWN, ty), goal.span)?;
        let wrong = self.go_on_when(is_one);
        self.leave_from(wrong, reading, (Found { code: "format", expected: &class, ..found }, done), false)?;
        let object = self.payload(made, &Type::Ptr);
        Ok(self.cast(object, goal.target))
    }

    /// Reads a number as a `ty`, `f64` or `f32`.
    fn read_number(
        &mut self,
        goal: Goal<'_>,
        ty: &Type,
        reading: Reading,
        (found, done): (Found<'_>, BlockId),
    ) -> Lower<Value> {
        let status = self.read_with("rt_json_read_scalar", reading, &[]);
        self.go_on_when_read(status, reading, (Found { code: "max", expected: GREATEST, ..found }, done))?;
        let number = self.last_number(reading);
        let number = if *ty == Type::F64 { number } else { self.widened(number, ty) };
        self.refined_in_text(goal, number, reading, found.mark)
    }

    /// Notes `found` in the block `wrong` and goes from it to `done`, over the value when `is_next`. The code goes on
    /// where it was.
    fn leave_from(
        &mut self,
        wrong: BlockId,
        reading: Reading,
        (found, done): (Found<'_>, BlockId),
        is_next: bool,
    ) -> Lower<()> {
        let here = self.body.at();
        self.body.go_to(wrong);
        self.note_found(reading, found)?;
        if is_next {
            self.read_with("rt_json_read_skip", reading, &[]);
        }
        self.body.jump(done);
        self.body.go_to(here);
        Ok(())
    }

    /// The value of the next string, number or boolean, for a literal type.
    fn read_literal(&mut self, kind: Option<i64>, reading: Reading) -> Value {
        if kind == Some(TEXT) {
            let heap = self.int(Type::I8, REGION_HEAP);
            return self.read_with("rt_json_read_text", reading, &[heap]);
        }
        self.read_with("rt_json_read_scalar", reading, &[]);
        if kind == Some(NUMBER) {
            return self.last_number(reading);
        }
        let (word, zero) = (self.reader_word(reading, VALUE), self.int(Type::I64, 0));
        self.compare(IntCond::Ne, word, zero)
    }

    /// Goes on when `status` says that the value was read, and notes `found` and goes to `done` when it was not.
    fn go_on_when_read(&mut self, status: Value, reading: Reading, (found, done): (Found<'_>, BlockId)) -> Lower<()> {
        let wrong = self.when_equal(status, READ);
        self.leave_from(wrong, reading, (found, done), false)
    }

    /// `value` after what the brands of its type ask, with the changes that they say.
    fn refined_in_text(&mut self, goal: Goal<'_>, value: Value, reading: Reading, mark: Value) -> Lower<Value> {
        let Goal { asked, span, .. } = goal;
        if asked.refinements.is_empty() {
            return Ok(value);
        }
        let before = self.length(reading.parts);
        let depth = self.int(Type::I64, 0);
        let walk = Walk { notes: Some((reading.parts, mark)), depth, refine: Some(reading.refine), work: None };
        let unknown = self.cx.unknown();
        let mut value = value;
        let mut held = self.convert(value, &unknown, span)?;
        if asked.kind == Kind::Text {
            held = self.refine_text((value, held), asked, walk, span)?;
            value = self.payload(held, &Type::Str);
        } else if matches!(asked.kind, Kind::Number | Kind::Native(_)) {
            let number = self.as_float(value);
            self.refine_number((number, held), asked, walk)?;
        }
        self.refined_by_program(asked, held, walk, before)?;
        Ok(value)
    }

    /// Runs the refinements of the program on `value` when nothing else was noted since there were `before` texts.
    fn refined_by_program(&mut self, asked: &Asked, value: Value, walk: Walk, before: Value) -> Lower<()> {
        let done = self.body.block();
        for name in &asked.refinements.custom {
            self.check_custom(value, name, (walk, Some(done)), Some(before))?;
        }
        self.body.jump(done);
        self.body.go_to(done);
        Ok(())
    }

    /// The end of the function of an object or an array: runs the refinements of the program and returns `made`.
    fn return_read(
        &mut self,
        goal: Goal<'_>,
        made: Value,
        reading: Reading,
        (mark, before): (Value, Value),
    ) -> Lower<()> {
        let made = self.convert(made, goal.target, goal.span)?;
        if !goal.asked.refinements.custom.is_empty() {
            let unknown = self.cx.unknown();
            let held = self.convert(made, &unknown, goal.span)?;
            let depth = self.int(Type::I64, 0);
            let walk = Walk { notes: Some((reading.parts, mark)), depth, refine: Some(reading.refine), work: None };
            self.refined_by_program(goal.asked, held, walk, before)?;
        }
        self.body.end(Op::Return(Some(made)));
        Ok(())
    }

    /// The end of the function of a type for a value that is none of it: notes `found`, goes over the value and returns
    /// an empty one.
    fn give_nothing(&mut self, goal: Goal<'_>, reading: Reading, found: Found<'_>) -> Lower<()> {
        self.note_found(reading, found)?;
        self.read_with("rt_json_read_skip", reading, &[]);
        let none = self.empty_value(goal.target, goal.span)?;
        self.body.end(Op::Return(Some(none)));
        Ok(())
    }

    /// Enters the next value when it is of the kind `wanted`; the function ends when it is not. Gives the mark of the
    /// value and how many texts of issues there were before it.
    fn enter_in_text(&mut self, goal: Goal<'_>, wanted: i64, reading: Reading) -> Lower<(Value, Value)> {
        let mark = self.reader_word(reading, MARK);
        let before = self.length(reading.parts);
        let kind = self.read_with("rt_json_read_next", reading, &[]);
        let wrong = self.when_equal(kind, wanted);
        let here = self.body.at();
        self.body.go_to(wrong);
        let expected = shown(&goal.asked.kind);
        self.give_nothing(goal, reading, Found { mark, end: "", code: "type", expected, kind })?;
        self.body.go_to(here);
        self.read_with("rt_json_read_enter", reading, &[]);
        Ok((mark, before))
    }

    /// Goes to a new block when the container has another entry, and gives the block for when it ended.
    fn when_more(&mut self, reading: Reading) -> BlockId {
        let more = self.read_with("rt_json_read_more", reading, &[]);
        self.when_equal(more, HAS_MORE)
    }
}
