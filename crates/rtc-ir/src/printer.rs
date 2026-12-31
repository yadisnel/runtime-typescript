//! The printer of the text format (`contracts/ir-text-format.md`).

use std::fmt::{Display, Write as _};

use crate::constant::Item;
use crate::func::{Function, InlinedCall, Local, Module, Param, Shape, Span, Suspends, Vtable};
use crate::inst::{BIG, Edge, Inst, OR_NULL, Op, Value};
use crate::text::{hex, name, quote};
use crate::types::{RECEIVER, REST, SIMPLE_TYPES, Signature, Type};

impl Display for Suspends {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.promise {
            Some(promise) => write!(f, "async.{}.{}", promise.suffix(), self.state.suffix()),
            None => write!(f, "generator.{}", self.state.suffix()),
        }
    }
}

impl Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "v{}", self.0)
    }
}

impl Display for crate::BlockId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "block{}", self.0)
    }
}

impl Display for Type {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Type::Struct(id) => write!(f, "struct<{id}>"),
            Type::Union(id) => write!(f, "union<{id}>"),
            Type::Array(element) => write!(f, "array<{element}>"),
            Type::Promise(value) => write!(f, "promise<{value}>"),
            Type::Closure(signature) => write!(f, "closure<{signature}>"),
            simple => {
                let named = SIMPLE_TYPES.iter().filter(|(_, ty)| ty == simple);
                named.map(|(text, _)| *text).try_for_each(|text| f.write_str(text))
            }
        }
    }
}

impl Display for Signature {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (plain, rest) = self.params.split_at(self.plain());
        let (this, plain) = plain.split_at(usize::from(self.receiver));
        let this = this.iter().map(|ty| format!("{RECEIVER} {ty}"));
        let plain = plain.iter().map(ToString::to_string).chain(rest.iter().map(|ty| format!("{REST} {ty}")));
        let plain = this.chain(plain);
        write!(f, "({}) -> {}", plain.collect::<Vec<_>>().join(", "), self.ret)
    }
}

impl Display for Edge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.block)?;
        if self.args.is_empty() { Ok(()) } else { write!(f, "({})", values(&self.args)) }
    }
}

/// The items separated by commas.
fn list<T>(items: &[T], text: impl Fn(&T) -> String) -> String {
    items.iter().map(text).collect::<Vec<_>>().join(", ")
}

fn values(values: &[Value]) -> String {
    list(values, ToString::to_string)
}

/// `, v` when there is a value.
fn tail(value: Option<Value>) -> String {
    value.map_or_else(String::new, |v| format!(", {v}"))
}

/// The text of `module`.
#[must_use]
pub fn print(module: &Module) -> String {
    let throws = if module.reads_throw { " reads_throw" } else { "" };
    let mut out = format!("module {}{throws}\n", quoted(&module.name));
    for file in &module.files {
        line(&mut out, format_args!("file {}", quoted(file)));
    }
    for (id, shape) in module.shapes.iter().enumerate() {
        line(&mut out, format_args!("shape {id} {}", print_shape(shape)));
    }
    for (id, members) in module.unions.iter().enumerate() {
        let members: Vec<String> = members.iter().map(ToString::to_string).collect();
        line(&mut out, format_args!("union {id} = {}", members.join(" | ")));
    }
    for (id, vtable) in module.vtables.iter().enumerate() {
        line(&mut out, format_args!("vtable {id}{}", print_vtable(vtable)));
    }
    for (id, constant) in module.constants.iter().enumerate() {
        let objects = list(&constant.objects, |object| format!("{}({})", object.ty, list(&object.items, print_item)));
        line(&mut out, format_args!("constant {id} {{ {objects} }}"));
    }
    for (id, global) in module.globals.iter().enumerate() {
        let external = if global.external { "extern " } else { "" };
        line(&mut out, format_args!("global {id} {external}@{}: {}", name(&global.name), global.ty));
    }
    for declaration in &module.declarations {
        line(&mut out, format_args!("declare @{}{}", name(&declaration.name), declaration.signature));
    }
    for function in &module.runtime {
        let safepoint = if function.safepoint { " safepoint" } else { "" };
        let nothrow = if function.nothrow { " nothrow" } else { "" };
        line(&mut out, format_args!("runtime {}{}{safepoint}{nothrow}", name(&function.name), function.signature));
    }
    for function in &module.functions {
        out.push('\n');
        out.push_str(&print_function(module, function));
    }
    out
}

/// Adds a line; writing to a string never fails.
fn line(out: &mut String, text: std::fmt::Arguments<'_>) {
    let _ = writeln!(out, "{text}");
}

fn quoted(text: &str) -> String {
    quote(text.chars().map(u32::from))
}

fn print_shape(shape: &Shape) -> String {
    let extends = shape.extends.map_or_else(String::new, |id| format!(" extends {id}"));
    let vtable = shape.vtable.map_or_else(String::new, |id| format!(" vtable {id}"));
    let fields = list(&shape.fields, |field| {
        format!("{}{}: {}", name(&field.name), if field.optional { "?" } else { "" }, field.ty)
    });
    format!("{}{extends}{vtable} {{ {fields} }}", name(&shape.name))
}

fn print_vtable(vtable: &Vtable) -> String {
    let extends = vtable.extends.map_or_else(String::new, |id| format!(" extends {id}"));
    let slots = list(&vtable.slots, |slot| {
        let function = slot.function.as_ref().map_or_else(|| "abstract".to_owned(), |f| format!("@{}", name(f)));
        format!("{}{} = {function}", name(&slot.name), slot.signature)
    });
    format!("{extends} {{ {slots} }}")
}

fn params(params: &[Param]) -> String {
    list(params, |p| format!("{}: {}", p.value, p.ty))
}

/// The text of `function`, a function of `module`.
#[must_use]
pub fn print_function(module: &Module, function: &Function) -> String {
    let file = |span: Span| {
        let file = module.files.get(span.file as usize).map_or("", String::as_str);
        format!("{}:{}:{}{}", name(file), span.line, span.column, inside(span.call))
    };
    let suspends = function.suspends.map_or_else(String::new, |suspends| format!(" {suspends}"));
    let mut out = format!(
        "fn @{}({}) -> {}{suspends} span({}) {{\n",
        name(&function.name),
        params(&function.params),
        function.ret,
        file(function.span)
    );
    for InlinedCall { function, span, at } in &function.inlined {
        line(&mut out, format_args!("    inlined @{} span({}) at({})", name(function), file(*span), file(*at)));
    }
    for local in &function.locals {
        line(&mut out, format_args!("    local {} {}{}", name(&local.name), print_place(local), inside(local.call)));
    }
    let mut last = function.span;
    for (id, block) in function.numbered_blocks() {
        let params = if block.params.is_empty() { String::new() } else { format!("({})", params(&block.params)) };
        line(&mut out, format_args!("{id}{params}:"));
        for inst in &block.insts {
            let span = match inst.span {
                span if span == last => String::new(),
                span if span.file == function.span.file => {
                    format!(" span({}:{}{})", span.line, span.column, inside(span.call))
                }
                span => format!(" span({})", file(span)),
            };
            last = inst.span;
            line(&mut out, format_args!("    {}{span}", print_inst(inst)));
        }
    }
    out.push_str("}\n");
    out
}

/// ` in N` for what the inlined call `N` brought.
fn inside(call: u32) -> String {
    if call == 0 { String::new() } else { format!(" in {call}") }
}

/// A part of an object of a constant.
pub(crate) fn print_item(item: &Item) -> String {
    match item {
        Item::Absent => "absent".to_owned(),
        Item::Null => "null".to_owned(),
        Item::Undefined => "undefined".to_owned(),
        Item::Int(value) => value.to_string(),
        Item::F32(bits) => format!("f32 {}", print_float(&Type::F32, u64::from(*bits))),
        Item::F64(bits) => format!("f64 {}", print_float(&Type::F64, *bits)),
        Item::Str(text) => format!("str {}", quote(text.code_points())),
        Item::BigInt(digits) => format!("bigint {digits}"),
        Item::Decimal(bits) => format!("decimal {bits:032x}"),
        Item::Object(id) => format!("object {id}"),
        Item::Member(member, value) => format!("member {member} {}", print_item(value)),
    }
}

/// The value of a variable and the fields that lead to it.
pub(crate) fn print_place(local: &Local) -> String {
    let path = local.path.iter().map(ToString::to_string);
    [local.value.to_string()].into_iter().chain(path).collect::<Vec<_>>().join(", ")
}

/// The text of `inst`, without its span.
#[must_use]
pub fn print_inst(inst: &Inst) -> String {
    let result = inst.result.map_or_else(String::new, |v| format!("{v} = "));
    let unwind = inst.unwind.as_ref().map_or_else(String::new, |edge| format!(" unwind {edge}"));
    format!("{result}{}{unwind}", print_op(&inst.op))
}

fn print_op(op: &Op) -> String {
    match op {
        Op::Iconst { ty, value } => format!("iconst.{ty} {value}"),
        Op::Fconst { ty, bits } => format!("fconst.{ty} {}", print_float(ty, *bits)),
        Op::Strconst(text) => format!("strconst {}", quote(text.code_points())),
        Op::Bigconst(digits) => format!("bigconst {digits}"),
        Op::Bytesconst(bytes) => format!("bytesconst {}", quote(hex(bytes).chars().map(u32::from))),
        Op::LoadConstant(id) => format!("load_constant {id}"),
        Op::Null => "null".to_owned(),
        Op::Undefined => "undefined".to_owned(),
        Op::Int { op, overflow, unsigned, args } => {
            let unsigned = if *unsigned { ".unsigned" } else { "" };
            format!("{}.{}{unsigned} {}", op.name(), overflow.name(), values(args))
        }
        Op::IntOrNull { union, op, unsigned, args } => {
            let unsigned = if *unsigned { ".unsigned" } else { "" };
            format!("{}.{OR_NULL}{unsigned} {union}, {}", op.name(), values(args))
        }
        Op::Binary { op, args } => format!("{} {}", op.name(), values(args)),
        Op::Unary { op, arg } => format!("{} {arg}", op.name()),
        Op::Convert { op, ty, arg } => format!("{}.{ty} {arg}", op.name()),
        Op::Icmp { cond, args } => format!("icmp.{} {}", cond.name(), values(args)),
        Op::Fcmp { cond, args } => format!("fcmp.{} {}", cond.name(), values(args)),
        Op::Alloc { region, ty, capacity } => format!("{} {ty}{}", region.name(), tail(*capacity)),
        Op::FrameSpace(types) => {
            format!("frame_space {}", types.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "))
        }
        Op::MakeUnion { union, member, value } => format!("make_union {union}, {member}, {value}"),
        Op::UnionPayload { value, member } => format!("union_payload {value}, {member}"),
        Op::InstanceOf { value, shape } => format!("instance_of {value}, struct<{shape}>"),
        Op::ShapeIndex { value, shapes } => format!("shape_index {value}, [{}]", structs(shapes)),
        Op::CheckedCast { value, shape } => format!("checked_cast {value}, struct<{shape}>"),
        Op::MakeClosure { function, env } => format!("make_closure @{}{}", name(function), tail(*env)),
        Op::BindClosure { closure, object } => format!("bind_closure {closure}, {object}"),
        Op::Call { function, args } => format!("call @{}({})", name(function), values(args)),
        Op::CallIndirect { closure, args } => format!("call_indirect {closure}({})", values(args)),
        Op::CallVirtual { object, slot, args } => format!("call_virtual {object}, {slot}({})", values(args)),
        Op::CallRuntime { function, args } => format!("call_runtime {}({})", name(function), values(args)),
        Op::PromiseNew { region, ty } => format!("promise_new.{} {ty}", region.suffix()),
        Op::PromiseWait { promise, state, resume } => format!("promise_wait {promise}, {state}, @{}", name(resume)),
        Op::PromiseOwn => "promise_own".to_owned(),
        Op::PromiseOf { promise, value: None } => format!("promise_of {promise}"),
        Op::PromiseOf { promise, value: Some(value) } => format!("promise_of {promise}, {}", name(value)),
        Op::ArrayOf { object, element } => format!("array_of {object}, {}", name(element)),
        Op::PromiseResolve { promise, value } => format!("promise_resolve {promise}{}", tail(*value)),
        Op::PromiseReject { promise, error } => format!("promise_reject {promise}, {error}"),
        Op::PreemptCheck => "preempt_check".to_owned(),
        Op::Safepoint => "safepoint".to_owned(),
        Op::Breakpoint => "breakpoint".to_owned(),
        op => print_memory(op).unwrap_or_else(|| print_terminator(op)),
    }
}

/// The types of the objects with `shapes`.
fn structs(shapes: &[u32]) -> String {
    shapes.iter().map(|shape| format!("struct<{shape}>")).collect::<Vec<_>>().join(", ")
}

fn print_memory(op: &Op) -> Option<String> {
    let mark = |barrier: bool| if barrier { ".barrier" } else { "" };
    let order = |big: bool| if big { format!(".{BIG}") } else { String::new() };
    Some(match op {
        Op::LoadField { object, field } => format!("load_field {object}, {field}"),
        Op::StoreField { object, field, value, barrier } => {
            format!("store_field{} {object}, {field}, {value}", mark(*barrier))
        }
        Op::HasField { object, field } => format!("has_field {object}, {field}"),
        Op::LoadElem { array, index } => format!("load_elem {array}, {index}"),
        Op::StoreElem { array, index, value, barrier } => {
            format!("store_elem{} {array}, {index}, {value}", mark(*barrier))
        }
        Op::LoadBytes { ty, big, array, at } => format!("load_bytes{}.{ty} {array}, {at}", order(*big)),
        Op::StoreBytes { big, array, at, value } => format!("store_bytes{} {array}, {at}, {value}", order(*big)),
        Op::ArrayPush { array, value, barrier } => format!("array_push{} {array}, {value}", mark(*barrier)),
        Op::ArrayTruncate { array, length } => format!("array_truncate {array}, {length}"),
        Op::LoadGlobal(global) => format!("load_global {global}"),
        Op::StoreGlobal { global, value } => format!("store_global {global}, {value}"),
        _ => return None,
    })
}

fn print_terminator(op: &Op) -> String {
    match op {
        Op::Jump(edge) => format!("jump {edge}"),
        Op::Branch { cond, then, otherwise } => format!("branch {cond}, {then}, {otherwise}"),
        Op::Switch { value, default, cases } => {
            format!("switch {value}, {default} [{}]", list(cases, |(case, edge)| format!("{case}: {edge}")))
        }
        Op::Return(None) => "return".to_owned(),
        Op::Return(Some(value)) => format!("return {value}"),
        Op::Throw(value) => format!("throw {value}"),
        Op::Begin { then } => format!("begin {then}"),
        Op::Yield { value, tell: None, then } => format!("yield {value}, {then}"),
        Op::Yield { value, tell: Some(tell), then } => format!("yield {value} to {tell}, {then}"),
        Op::Suspend { promise, then } => format!("suspend {promise}, {then}"),
        _ => "unreachable".to_owned(),
    }
}

/// The shortest decimal that reads back the same float; a NaN whose bits are not those of `f32::NAN` or `f64::NAN`
/// keeps them in hexadecimal.
fn print_float(ty: &Type, bits: u64) -> String {
    if *ty == Type::F32 {
        let low = u32::try_from(bits & u64::from(u32::MAX)).unwrap_or_default();
        let value = f32::from_bits(low);
        return match value {
            v if !v.is_nan() => format!("{v:?}"),
            _ if low == f32::NAN.to_bits() => "nan".to_owned(),
            _ => format!("nan_{low:x}"),
        };
    }
    match f64::from_bits(bits) {
        v if !v.is_nan() => format!("{v:?}"),
        _ if bits == f64::NAN.to_bits() => "nan".to_owned(),
        _ => format!("nan_{bits:x}"),
    }
}
