//! The result of a call of `comptime` as code of the program: a function that gives it, with its objects in
//! a constant. The objects are read from the memory of the program that made them.

use std::collections::HashMap;

use rt_abi::bigint::as_inline;
use rt_abi::error::out_of_memory;
use rt_abi::object::{NULL, UNDEFINED, kind};
use rtc_analysis::repr::Repr;
use rtc_codegen_common::backend::CodegenError;
use rtc_codegen_common::constants::copy_map;
use rtc_codegen_common::layout::{
    BuiltInLayout, PAYLOAD_OFFSET, Scalar, ShapeLayout, ValueLayout, is_unit, optional_tag, repr,
};
use rtc_codegen_common::type_tables::{TypeFragment, TypeTable, objects};
use rtc_codegen_harness::Program as Loaded;
use rtc_codegen_harness::memory::Object;
use rtc_ir::inst::ConvertOp;
use rtc_ir::text::Wtf8;
use rtc_ir::{
    Block, Constant, ConstantObject, Function, Inst, Item, Module, Op, Program, RuntimeFunction, Signature, Span, Type,
    Value, import,
};

use crate::worker::{ERROR, Evaluation, Reason, VALUE};

/// The runtime function that makes the objects of a constant again.
const COPY: &str = "rt_constant_copy";

/// Reads the objects of a loaded program.
pub struct Reader<'p> {
    program: &'p Program,
    loaded: &'p Loaded,
    /// The module and the type of the objects with each type id.
    types: HashMap<u32, (usize, Type)>,
}

impl<'p> Reader<'p> {
    /// The reader of `loaded`, which `program` was compiled to with the types of `fragments`.
    ///
    /// # Errors
    ///
    /// Two modules that disagree about a type.
    pub fn new<'f>(
        program: &'p Program,
        fragments: impl IntoIterator<Item = &'f TypeFragment>,
        loaded: &'p Loaded,
    ) -> Result<Self, CodegenError> {
        let table = TypeTable::join(fragments).map_err(|message| CodegenError::new("@program", message))?;
        let mut types = HashMap::from([(kind::ARRAY, (0, Type::array(Type::Str)))]);
        for (at, module) in program.modules.iter().enumerate() {
            let shapes = (0..).zip(&module.shapes).map(|(id, _)| (ShapeLayout::of(module, id).key, Type::Struct(id)));
            let arrays = objects(module).into_iter().filter_map(|ty| {
                let Type::Array(element) = &ty else { return None };
                Some((BuiltInLayout::array(module, element)?.key, ty))
            });
            for (key, ty) in shapes.chain(arrays) {
                if let Some(id) = table.id(&key) {
                    types.entry(id).or_insert((at, ty));
                }
            }
        }
        Ok(Self { program, loaded, types })
    }

    /// Whether the declarations ran, which left the object at `kept`.
    ///
    /// # Errors
    ///
    /// The error that one of them threw.
    pub fn started(&self, kept: u64) -> Result<(), Reason> {
        self.error(kept).map_or(Ok(()), Err)
    }

    /// The address of the promise that the object at `kept` has.
    ///
    /// # Errors
    ///
    /// The error that was thrown instead, or that there is none.
    pub fn promise(&self, kept: u64) -> Result<u64, Reason> {
        self.started(kept)?;
        let (bytes, layout, ..) = self.kept(kept).ok_or_else(|| Reason::Unfit("no promise".to_owned()))?;
        Ok(word(&bytes, layout.fields[VALUE as usize].offset as usize, Scalar::I64))
    }

    /// The bytes of the object at `kept` with the layout of its shape, and its module and shape.
    fn kept(&self, kept: u64) -> Option<(Vec<u8>, ShapeLayout, usize, u32)> {
        let Object::Shaped { type_id, bytes } = self.loaded.object(kept) else { return None };
        let (module, Type::Struct(shape)) = self.types.get(&type_id)? else { return None };
        Some((bytes, ShapeLayout::of(&self.program.modules[*module], *shape), *module, *shape))
    }

    /// What the error is that the object at `kept` has.
    fn error(&self, kept: u64) -> Option<Reason> {
        let (bytes, layout, ..) = self.kept(kept)?;
        let field = &layout.fields[ERROR as usize];
        let is_present = field.presence.is_some_and(|(byte, bit)| bytes[byte as usize] & bit != 0);
        if !is_present {
            return None;
        }
        let error = word(&bytes, field.offset as usize, Scalar::I64);
        let is_memory = error == out_of_memory().addr().get() as u64;
        Some(if is_memory { Reason::Memory } else { Reason::Threw(self.loaded.stack_of(error)) })
    }

    /// A module with a function that gives what that of `evaluation` gave, whose object is at `kept`.
    ///
    /// # Errors
    ///
    /// The error that it threw, or what its result has that no constant can hold.
    pub fn result(&self, evaluation: &Evaluation, kept: u64) -> Result<Module, Reason> {
        if let Some(thrown) = self.error(kept) {
            return Err(thrown);
        }
        let Some((bytes, layout, at, shape)) = self.kept(kept) else {
            return Err(Reason::Unfit("no result".to_owned()));
        };
        let from = &self.program.modules[at];
        let field = &from.shapes[shape as usize].fields[VALUE as usize];
        let mut writer = Writer {
            reader: self,
            out: Module { name: from.name.clone(), files: from.files.clone(), ..Module::default() },
            places: HashMap::new(),
            pending: Vec::new(),
        };
        let ty = import::ty(from, &mut writer.out, &field.ty);
        let place = layout.fields[VALUE as usize].offset as usize;
        if ty == Type::Decimal {
            // The program has it inside an object of the class `decimal`.
            return Err(Reason::Unfit("the digits of a `decimal` without their object".to_owned()));
        }
        let item = writer.value(&bytes, place, &ty).map_err(Reason::Unfit)?;
        let objects = writer.objects().map_err(Reason::Unfit)?;
        writer.constants(objects, evaluation.is_copied).map_err(Reason::Unfit)?;
        let span = from.functions.iter().find(|f| f.name == evaluation.function).map(|f| f.span);
        Ok(writer.function(&evaluation.function, (&item, ty), span))
    }
}

/// The scalar at `at`: an integer with its sign, and the bits of a float.
fn word(bytes: &[u8], at: usize, scalar: Scalar) -> u64 {
    fn read<const N: usize>(bytes: &[u8], at: usize) -> [u8; N] {
        bytes.get(at..at + N).and_then(|found| found.try_into().ok()).unwrap_or([0; N])
    }
    match scalar {
        Scalar::I8 => i64::from(i8::from_le_bytes(read(bytes, at))).cast_unsigned(),
        Scalar::I16 => i64::from(i16::from_le_bytes(read(bytes, at))).cast_unsigned(),
        Scalar::I32 => i64::from(i32::from_le_bytes(read(bytes, at))).cast_unsigned(),
        Scalar::F32 => u64::from(u32::from_le_bytes(read(bytes, at))),
        Scalar::I64 | Scalar::F64 => u64::from_le_bytes(read(bytes, at)),
    }
}

/// The module of a result on its way.
struct Writer<'r, 'p> {
    reader: &'r Reader<'p>,
    out: Module,
    /// The number of each object of the constant, by its address.
    places: HashMap<u64, u32>,
    /// The objects met, in the order of their numbers.
    pending: Vec<(u64, Type)>,
}

impl Writer<'_, '_> {
    /// The value of type `ty` at `at`.
    fn value(&mut self, bytes: &[u8], at: usize, ty: &Type) -> Result<Item, String> {
        let layout = ValueLayout::of(&self.out, ty);
        if let Type::Union(union) = ty {
            return self.member(bytes, at, *union, &layout);
        }
        let Some(part) = layout.parts.first() else { return Ok(Item::Undefined) };
        let bits = word(bytes, at, part.scalar);
        match ty {
            Type::Null => Ok(Item::Null),
            Type::Undefined => Ok(Item::Undefined),
            Type::F64 => Ok(Item::F64(bits)),
            Type::F32 => Ok(Item::F32(u32::try_from(bits).unwrap_or(0))),
            Type::I1 => Ok(Item::Int(i64::from(bits != 0))),
            Type::I8 | Type::I16 | Type::I32 | Type::U32 | Type::I64 | Type::U64 => Ok(Item::Int(bits.cast_signed())),
            Type::BigInt => self.bigint(bits),
            Type::Decimal => {
                let high = layout.parts.get(1).map_or(0, |part| word(bytes, at + part.offset as usize, part.scalar));
                Ok(Item::Decimal(u128::from(high) << u64::BITS | u128::from(bits)))
            }
            Type::Closure(_) | Type::Promise(_) | Type::Symbol | Type::RawPtr => {
                Err(format!("a value of type {}", self.out.identity(ty)))
            }
            _ => self.pointed(bits),
        }
    }

    fn bigint(&self, bits: u64) -> Result<Item, String> {
        if let Some(value) = as_inline(bits) {
            return Ok(Item::BigInt(value.to_string()));
        }
        match self.reader.loaded.object(bits) {
            Object::Digits(digits) => Ok(Item::BigInt(digits)),
            _ => Err("a `bigint` without digits".to_owned()),
        }
    }

    /// What a pointer points to.
    fn pointed(&mut self, address: u64) -> Result<Item, String> {
        match usize::try_from(address) {
            Ok(NULL) => return Ok(Item::Null),
            Ok(UNDEFINED) => return Ok(Item::Undefined),
            _ => {}
        }
        if let Some(place) = self.places.get(&address) {
            return Ok(Item::Object(*place));
        }
        let ty = match self.reader.loaded.object(address) {
            Object::Text(bytes) => return Ok(Item::Str(Wtf8::of_bytes(bytes))),
            Object::Array { is_buffer: true, .. } => Type::array(Type::I8),
            Object::Array { type_id, .. } | Object::Shaped { type_id, .. } => self.type_of(type_id)?,
            Object::Digits(_) | Object::Internal(_) => return Err("an object of the runtime".to_owned()),
        };
        let place = u32::try_from(self.pending.len()).map_err(|_| "too many objects".to_owned())?;
        self.places.insert(address, place);
        self.pending.push((address, ty));
        Ok(Item::Object(place))
    }

    fn type_of(&mut self, type_id: u32) -> Result<Type, String> {
        let known = self.reader.types.get(&type_id).ok_or_else(|| "an object of the runtime".to_owned())?;
        Ok(import::ty(&self.reader.program.modules[known.0], &mut self.out, &known.1))
    }

    /// The value of a union at `at`, held as `layout`.
    fn member(&mut self, bytes: &[u8], at: usize, union: u32, layout: &ValueLayout) -> Result<Item, String> {
        let members = self.out.unions[union as usize].clone();
        let tag = bytes.get(at).copied().unwrap_or(0);
        let held = |member: &Type| repr(&self.out, member);
        let (at, candidates): (usize, Vec<u32>) = match &layout.repr {
            Some(Repr::Optional(value)) => {
                let is_one = |member: &Type| {
                    if is_unit(member) {
                        optional_tag(member) == tag
                    } else {
                        tag == 0 && held(member) == Some((**value).clone())
                    }
                };
                (at + layout.parts[1].offset as usize, matching(&members, is_one))
            }
            Some(Repr::Union(reprs)) => {
                let of = reprs.get(usize::from(tag)).cloned();
                (at + PAYLOAD_OFFSET as usize, matching(&members, |member| held(member) == of))
            }
            Some(Repr::Any) => return Err("a value of a type that is not known".to_owned()),
            _ => (at, (0..).take(members.len()).collect()),
        };
        let [only] = candidates.as_slice() else {
            return self.among(word(bytes, at, Scalar::I64), &members, &candidates);
        };
        let value = self.value(bytes, at, &members[*only as usize])?;
        Ok(Item::Member(*only, Box::new(value)))
    }

    /// What `address` points to, as the one of the members `candidates` that it is.
    fn among(&mut self, bits: u64, members: &[Type], candidates: &[u32]) -> Result<Item, String> {
        if let Some(first) = candidates.first().filter(|first| members[**first as usize] == Type::BigInt) {
            return Ok(Item::Member(*first, Box::new(self.bigint(bits)?)));
        }
        let item = self.pointed(bits)?;
        let fits = |member: &Type| match (&item, member) {
            (Item::Null, Type::Null) | (Item::Undefined, Type::Undefined) | (Item::Str(_), Type::Str) => true,
            (Item::Object(place), member) => self.out.holds(&self.pending[*place as usize].1, member),
            _ => false,
        };
        let found = candidates.iter().copied().find(|at| fits(&members[*at as usize]));
        let member = found.ok_or_else(|| "a value that its union does not have".to_owned())?;
        Ok(Item::Member(member, Box::new(item)))
    }

    /// The objects met and those they refer to.
    fn objects(&mut self) -> Result<Vec<ConstantObject>, String> {
        let mut done = Vec::new();
        while let Some((address, ty)) = self.pending.get(done.len()).cloned() {
            let items = match (self.reader.loaded.object(address), &ty) {
                (Object::Array { length, elements, .. }, Type::Array(element)) => {
                    let size = ValueLayout::of(&self.out, element).size as usize;
                    (0..length).map(|at| self.value(&elements, at * size, element)).collect::<Result<_, _>>()?
                }
                (Object::Shaped { bytes, .. }, Type::Struct(shape)) => self.fields(&bytes, *shape)?,
                _ => return Err("an object of the runtime".to_owned()),
            };
            done.push(ConstantObject { ty, items });
        }
        Ok(done)
    }

    fn fields(&mut self, bytes: &[u8], shape: u32) -> Result<Vec<Item>, String> {
        let layout = ShapeLayout::of(&self.out, shape);
        let fields = self.out.shapes[shape as usize].fields.clone();
        let mut items = Vec::new();
        for (field, place) in fields.iter().zip(&layout.fields) {
            let is_absent = place.presence.is_some_and(|(byte, bit)| bytes[byte as usize] & bit == 0);
            items.push(if is_absent { Item::Absent } else { self.value(bytes, place.offset as usize, &field.ty)? });
        }
        Ok(items)
    }

    /// Puts `objects` in a constant, and when the program gets a copy of them, the map of that constant in another one.
    fn constants(&mut self, objects: Vec<ConstantObject>, is_copied: bool) -> Result<(), String> {
        if objects.is_empty() {
            return Ok(());
        }
        self.out.constants.push(Constant { objects });
        if is_copied {
            let map = copy_map(&self.out, 0, &self.out.constants[0])?;
            let items = map.into_iter().map(|word| Item::Int(word.cast_signed().into())).collect();
            self.out.constants.push(Constant { objects: vec![ConstantObject { ty: Type::array(Type::I32), items }] });
            let signature = Signature::new(vec![Type::Ptr, Type::Ptr], Type::Ptr);
            self.out.runtime.push(RuntimeFunction {
                name: COPY.to_owned(),
                signature,
                safepoint: true,
                nothrow: false,
            });
        }
        Ok(())
    }

    /// The module with the function `name`, which gives `item`, a value of type `ty`.
    fn function(mut self, name: &str, (item, ty): (&Item, Type), span: Option<Span>) -> Module {
        let span = span.unwrap_or(Span { file: 0, line: 1, column: 1, call: 0 });
        let mut code = Code { module: &self.out, span, insts: Vec::new() };
        let value = code.item(item, &ty);
        code.insts.push(Inst { result: None, op: Op::Return(Some(value)), unwind: None, js: None, span });
        let blocks = vec![Block { params: Vec::new(), insts: code.insts }];
        self.out.functions.push(Function {
            name: name.to_owned(),
            params: Vec::new(),
            ret: ty,
            suspends: None,
            span,
            inlined: Vec::new(),
            locals: Vec::new(),
            blocks,
        });
        self.out
    }
}

/// The numbers of the members for which `is_one` holds.
fn matching(members: &[Type], is_one: impl Fn(&Type) -> bool) -> Vec<u32> {
    (0..).zip(members).filter(|(_, member)| is_one(member)).map(|(at, _)| at).collect()
}

/// The instructions that give a value.
struct Code<'m> {
    module: &'m Module,
    span: Span,
    insts: Vec<Inst>,
}

impl Code<'_> {
    fn emit(&mut self, op: Op) -> Value {
        let value = Value(u32::try_from(self.insts.len()).unwrap_or(u32::MAX));
        self.insts.push(Inst { result: Some(value), op, unwind: None, js: None, span: self.span });
        value
    }

    fn cast(&mut self, value: Value, ty: &Type) -> Value {
        self.emit(Op::Convert { op: ConvertOp::Cast, ty: ty.clone(), arg: value })
    }

    fn item(&mut self, item: &Item, ty: &Type) -> Value {
        match (item, ty) {
            (Item::Member(member, value), Type::Union(union)) => {
                let value = self.item(value, &self.module.unions[*union as usize][*member as usize]);
                self.emit(Op::MakeUnion { union: *union, member: *member, value })
            }
            (Item::Null, _) => self.emit(Op::Null),
            (Item::Int(value), ty) => self.emit(Op::Iconst { ty: ty.clone(), value: *value }),
            (Item::F32(bits), _) => self.emit(Op::Fconst { ty: Type::F32, bits: u64::from(*bits) }),
            (Item::F64(bits), _) => self.emit(Op::Fconst { ty: Type::F64, bits: *bits }),
            (Item::Str(text), _) => self.emit(Op::Strconst(text.clone())),
            (Item::BigInt(digits), _) => self.emit(Op::Bigconst(digits.clone())),
            // Only the first object is not inside another one.
            (Item::Object(_), ty) => {
                let object = self.emit(Op::LoadConstant(0));
                if self.module.constants.len() > 1 {
                    let map = self.emit(Op::LoadConstant(1));
                    let args = [object, map].map(|object| self.cast(object, &Type::Ptr)).to_vec();
                    let copy = self.emit(Op::CallRuntime { function: COPY.to_owned(), args });
                    return self.cast(copy, ty);
                }
                let made = self.module.constants[0].objects.first().map(|object| &object.ty);
                if made == Some(ty) { object } else { self.cast(object, ty) }
            }
            (Item::Absent | Item::Undefined | Item::Decimal(_) | Item::Member(..), _) => self.emit(Op::Undefined),
        }
    }
}
