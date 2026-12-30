//! The constants of the top level of a module that nothing changes (003 FR-016): `… as const` and `Object.freeze({ … })` of
//! literals. They are made before the program runs, once for every core, in read-only memory.
//!
//! The types let a value with `readonly` properties be seen as one whose properties can be written, as in TypeScript. So
//! an object is one of these when the program writes no property with the name of one of its own.

use std::collections::{HashMap, HashSet};

use rtc_ir::inst::{ConvertOp, Region};
use rtc_ir::{BlockId, Constant, ConstantObject, Item, Op, Type, Value};
use rtc_swc::ast::{Callee, Expr, Lit, Pat, Prop, PropOrSpread, UnaryOp, VarDeclKind, VarDeclarator};
use rtc_types::intern::{Type as Checked, TypeId};

use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::exprs::bare;
use crate::ssa::index;

/// The module of `Object.freeze`.
const OBJECTS: &str = "rt:lang/object.ts";

/// The properties that the program writes, but for those of the instances of a class in its own code, which are of no
/// literal.
pub struct Written {
    pub names: HashSet<String>,
    /// Whether it writes one by a key whose names are not known.
    pub any: bool,
}

impl Written {
    fn has(&self, name: &str) -> bool {
        self.any || self.names.contains(name)
    }
}

/// What the code of a literal makes, by the value that has it.
#[derive(Default)]
struct Made {
    /// The type of each object and the values of its parts; none for a field that has no value yet.
    objects: Vec<(Type, Vec<Option<Item>>)>,
    values: HashMap<Value, Item>,
}

impl Made {
    fn of(&self, value: Value) -> Option<Item> {
        self.values.get(&value).cloned()
    }

    fn parts(&mut self, object: Value) -> Option<&mut Vec<Option<Item>>> {
        let Item::Object(id) = self.values.get(&object)? else { return None };
        self.objects.get_mut(*id as usize).map(|(_, parts)| parts)
    }

    /// Does what `op` does, which gives `result`; none for one that no literal has.
    fn step(&mut self, result: Option<Value>, op: &Op, cx: &ModuleCx<'_>) -> Option<()> {
        let item = match op {
            Op::Iconst { value, .. } => Item::Int(*value),
            Op::Fconst { ty: Type::F32, bits } => Item::F32(u32::try_from(*bits).ok()?),
            Op::Fconst { bits, .. } => Item::F64(*bits),
            Op::Strconst(text) => Item::Str(text.clone()),
            Op::Bigconst(digits) => Item::BigInt(digits.clone()),
            Op::Null => Item::Null,
            Op::Undefined => Item::Undefined,
            Op::MakeUnion { member, value, .. } => Item::Member(*member, Box::new(self.of(*value)?)),
            Op::Convert { op: ConvertOp::Cast, arg, .. } => match self.of(*arg)? {
                Item::Object(id) => Item::Object(id),
                _ => return None,
            },
            Op::Alloc { region: Region::Heap | Region::Arena | Region::Stack, ty, .. } => {
                let parts = match ty {
                    Type::Struct(shape) => {
                        let fields = &cx.out.shapes[*shape as usize].fields;
                        fields.iter().map(|field| field.optional.then_some(Item::Absent)).collect()
                    }
                    _ => return None,
                };
                self.objects.push((ty.clone(), parts));
                Item::Object(index(self.objects.len() - 1))
            }
            Op::StoreField { object, field, value, .. } => {
                let item = self.of(*value)?;
                *self.parts(*object)?.get_mut(*field as usize)? = Some(item);
                return Some(());
            }
            _ => return None,
        };
        self.values.insert(result?, item);
        Some(())
    }

    /// The constant whose first object is `value`.
    fn constant(mut self, value: Value) -> Option<Constant> {
        if self.of(value)? != Item::Object(0) {
            return None;
        }
        let whole = |(ty, parts): (Type, Vec<Option<Item>>)| {
            Some(ConstantObject { ty, items: parts.into_iter().collect::<Option<_>>()? })
        };
        let objects = std::mem::take(&mut self.objects).into_iter().map(whole).collect::<Option<_>>()?;
        Some(Constant { objects })
    }
}

/// Whether `expr` is a literal without parts, or parts that nothing can change.
fn is_plain(expr: &Expr) -> bool {
    match bare(expr) {
        Expr::Lit(lit) => !matches!(lit, Lit::Regex(_)),
        Expr::Unary(unary) => unary.op == UnaryOp::Minus && matches!(bare(&unary.arg), Expr::Lit(Lit::Num(_))),
        Expr::TsConstAssertion(_) => true,
        _ => false,
    }
}

impl ModuleCx<'_> {
    /// Whether the program writes a property with the name of one of `constant`.
    fn is_written(&self, constant: &Constant) -> bool {
        constant.objects.iter().any(|object| {
            let Type::Struct(shape) = object.ty else { return true };
            // The compiler refuses a tuple that can be written where one that is read-only is given.
            !self.is_tuple(&object.ty)
                && self.out.shapes[shape as usize].fields.iter().any(|field| self.shared.written.has(&field.name))
        })
    }

    /// Whether the program writes a property with the name of one that a value of type `ty`, or a part of it, has.
    pub fn has_written(&self, ty: TypeId) -> bool {
        let mut types = self.shared.types.borrow_mut();
        let (mut open, mut seen) = (vec![ty], HashSet::new());
        while let Some(ty) = open.pop() {
            let expanded = types.expand(ty);
            if !seen.insert(expanded) {
                continue;
            }
            match types.get(expanded).clone() {
                Checked::Instance { args, .. } => open.extend(args),
                Checked::Array { element, .. } => open.push(element),
                Checked::Tuple { elements, .. } => open.extend(elements),
                Checked::Union(members) | Checked::Intersection(members) => open.extend(members),
                Checked::Object { properties, .. } => {
                    if properties.iter().any(|property| self.shared.written.has(&property.name)) {
                        return true;
                    }
                    open.extend(properties.into_iter().map(|property| property.ty));
                }
                _ => {}
            }
        }
        false
    }

    /// The place of `constant` among those of the module.
    fn constant(&mut self, constant: Constant) -> u32 {
        let known = self.out.constants.iter().position(|known| *known == constant);
        index(known.unwrap_or_else(|| {
            self.out.constants.push(constant);
            self.out.constants.len() - 1
        }))
    }
}

impl FunctionCx<'_, '_> {
    /// The value of `init`, that of `declarator`, whose names are declared with `kind`.
    pub fn initial(&mut self, kind: VarDeclKind, declarator: &VarDeclarator, init: &Expr) -> Lower<Value> {
        let Some(literal) = self.fixed(kind, declarator, init)? else { return self.expr(init) };
        let from = self.body.here();
        let value = self.expr(literal)?;
        if let Some(constant) = self.constant_since(from, value) {
            let (ty, own) = (self.ty(value), constant.objects[0].ty.clone());
            self.body.cut(from);
            let id = self.cx.constant(constant);
            let made = self.body.emit(Op::LoadConstant(id), own);
            return Ok(self.cast(made, &ty));
        }
        if std::ptr::eq(literal, init) {
            return Ok(value);
        }
        self.body.cut(from);
        self.expr(init)
    }

    /// The literal that gives the value of `init`, when `declarator` is of the top level of the module and nothing can
    /// change it.
    fn fixed<'e>(&mut self, kind: VarDeclKind, declarator: &VarDeclarator, init: &'e Expr) -> Lower<Option<&'e Expr>> {
        let Pat::Ident(name) = &declarator.name else { return Ok(None) };
        let symbol = self.cx.declared(&name.id)?;
        if kind != VarDeclKind::Const || self.is_local(symbol) {
            return Ok(None);
        }
        let own = match bare(init) {
            Expr::TsSatisfies(satisfies) => bare(&satisfies.expr),
            own => own,
        };
        if matches!(own, Expr::TsConstAssertion(_)) {
            return Ok(Some(init));
        }
        Ok(self.frozen(own))
    }

    /// The object that `expr` gives to `Object.freeze`, when none of its parts can change.
    fn frozen<'e>(&self, expr: &'e Expr) -> Option<&'e Expr> {
        let Expr::Call(call) = expr else { return None };
        let (Callee::Expr(callee), [argument]) = (&call.callee, call.args.as_slice()) else { return None };
        let symbol = self.core_member(callee).filter(|_| argument.spread.is_none())?;
        let program = self.cx.program();
        let declared = &program.symbols[symbol];
        if &*declared.name != "freeze" || program.module(declared.file).is_none_or(|module| module.name != OBJECTS) {
            return None;
        }
        let Expr::Object(object) = bare(&argument.expr) else { return None };
        let is_fixed = |prop: &PropOrSpread| match prop {
            PropOrSpread::Prop(prop) => matches!(&**prop, Prop::KeyValue(pair) if is_plain(&pair.value)),
            PropOrSpread::Spread(_) => false,
        };
        object.props.iter().all(is_fixed).then_some(&*argument.expr)
    }

    /// What the instructions after `from` make, whose value is `value`, when they do nothing else and the program does not
    /// write it.
    fn constant_since(&self, from: (BlockId, usize), value: Value) -> Option<Constant> {
        let mut made = Made::default();
        for inst in self.body.since(from)? {
            made.step(inst.result, &inst.op, self.cx)?;
        }
        let constant = made.constant(value)?;
        (!self.cx.is_written(&constant) && constant.problems(&self.cx.out).is_empty()).then_some(constant)
    }
}
