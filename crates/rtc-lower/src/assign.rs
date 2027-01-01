//! Assignments: to a binding, a property, an element of an array or a position of a tuple.

use rtc_ir::{Op, Type, Value};
use rtc_swc::ast::{
    AssignExpr, AssignOp, AssignTarget, AssignTargetPat, BinaryOp, Expr, Lit, MemberExpr, MemberProp, Pat,
    SimpleAssignTarget, SuperPropExpr, UpdateExpr, UpdateOp,
};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::{STRING_INDEX_KEY, TypeId, well_known};
use rtc_types::ir::SymbolId;
use rtc_types::is_number_name;

use crate::class_env::ClassRef;
use crate::context::{FunctionCx, Lower};
use crate::destructure::Mode;
use crate::dispatch::Holders;
use crate::exprs::bare;
use crate::indexed::Index;
use crate::keys::{Key, Named};
use crate::matches::is_of_match;
use crate::ssa::index;
use crate::symbols::DESCRIPTION;
use crate::types::is_unit;
use crate::union_places::Part;

/// A place the program can name, with the values that tell which one it is.
#[derive(Clone, Debug)]
pub(crate) enum Reference {
    Binding(SymbolId),
    Property {
        object: Value,
        receivers: Vec<TypeId>,
        name: String,
    },
    /// A static member of a class.
    Static {
        class: ClassRef,
        name: String,
    },
    /// An element of an array, with the index as a `number` and the type of the elements.
    Element {
        array: Value,
        at: Value,
        element: Type,
    },
    /// An element of a typed array, with the index as a `number`.
    View {
        view: Value,
        at: Value,
        holders: Holders,
    },
    /// A place of a value whose type has an index signature by number, with the index as a `number`.
    Indexed {
        object: Value,
        receivers: Vec<TypeId>,
        at: Value,
    },
    /// What an object with the groups of a match has by the string `name`.
    Named {
        object: Value,
        receivers: Vec<TypeId>,
        name: Value,
    },
    /// A position of a tuple.
    Position {
        tuple: Value,
        field: u32,
        ty: Type,
    },
    /// A UTF-16 unit of a string, with the index as a `number`.
    Unit {
        text: Value,
        at: Value,
    },
    /// The element of a tuple at an index that only runs tell, as a `number`.
    PositionAt {
        tuple: Value,
        at: Value,
    },
    /// A member of a value held in one of several ways, each with its own place.
    OfUnion {
        value: Value,
        /// The types of the value.
        receivers: Vec<TypeId>,
        part: Part,
    },
    /// A property of a function, in the object that goes with it.
    OfFunction {
        function: Value,
        receivers: Vec<TypeId>,
        name: String,
    },
    /// `super.name`, whose setter is the one of the superclass.
    OfSuper(SuperPropExpr),
    /// One of several members, which the value of a key tells.
    Keyed {
        key: Value,
        keys: Vec<Key>,
        places: Vec<Reference>,
    },
    /// The name of the member of an enum whose value is `at`, from the object of the enum.
    EnumName {
        object: Value,
        holder: TypeId,
        at: Value,
    },
    /// A property of what a pattern found, an array of `element` that has it behind.
    OfMatch {
        list: Value,
        element: Type,
        name: String,
    },
    /// The length of an array.
    Length(Value),
    /// The texts of a template as they are written, from the array of its texts.
    Raw(Value),
    /// The length of a string.
    TextLength(Value),
    /// The length of a tuple.
    Size(usize),
}

/// The name a member access writes, in either form.
pub(crate) fn written_name(prop: &MemberProp) -> Option<String> {
    let MemberProp::Computed(computed) = prop else { return rtc_analysis::model::member_name(prop) };
    match bare(&computed.expr) {
        Expr::Lit(Lit::Str(text)) => text.value.as_str().map(ToOwned::to_owned),
        Expr::Lit(Lit::Num(number)) => Some(rtc_types::number_text(number.value)),
        _ => None,
    }
}

impl FunctionCx<'_, '_> {
    /// The place `expr` names.
    pub fn reference(&mut self, expr: &Expr) -> Lower<Reference> {
        if let Some(symbol) = self.cx.named(expr).filter(|s| self.cx.shared.model.class_of(*s).is_none()) {
            return Ok(Reference::Binding(symbol));
        }
        match expr {
            Expr::Paren(inner) => self.reference(&inner.expr),
            Expr::Member(member) => {
                if let Some(class) = self.class_with_statics(&member.obj)? {
                    return self.keyed(member, |_, name| Ok(Reference::Static { class, name }));
                }
                let object = self.receiver(&member.obj)?;
                self.member_reference(member, object)
            }
            Expr::SuperProp(prop) => Ok(Reference::OfSuper(prop.clone())),
            _ => self.fail(expr.span(), "an assignment to this"),
        }
    }

    /// The value of `expr`, the object of a member access; `this` is seen as an instance of its class, so its members
    /// need no search among the shapes of its type.
    pub fn receiver(&mut self, expr: &Expr) -> Lower<Value> {
        match (bare(expr), self.this_object()) {
            (Expr::This(_), Some(this)) if self.ty(this).is_object() => Ok(this),
            (Expr::Ident(name), _) => {
                let value = self.expr(expr)?;
                let model = self.cx.shared.model;
                if model.symbol(self.cx.file, name).is_some_and(|symbol| model.is_literal_object(symbol)) {
                    self.no_lists.insert(value);
                }
                Ok(value)
            }
            _ => self.expr(expr),
        }
    }

    /// The place `member` names in `object`.
    pub fn member_reference(&mut self, member: &MemberExpr, object: Value) -> Lower<Reference> {
        let span = member.span;
        let written = written_name(&member.prop);
        let object = self.never_a_list(object, "a member of an `Iterable` that may be a list", span);
        let ty = self.ty(object);
        if let Some(class) = self.cx.class_of(&ty) {
            let receivers = vec![self.cx.instance_type(class)];
            if let Some(element) = self.element_reference(member, object, &receivers)? {
                return Ok(element);
            }
            return self
                .keyed(member, |_, name| Ok(Reference::Property { object, receivers: receivers.clone(), name }));
        }
        match ty {
            Type::Array(_) if written.as_deref() == Some("length") => Ok(Reference::Length(object)),
            Type::Array(_) if written.as_deref() == Some("raw") => Ok(Reference::Raw(object)),
            Type::Array(element) => {
                if let Some(name) = written.filter(|name| is_of_match(name)) {
                    return Ok(Reference::OfMatch { list: object, element: *element, name });
                }
                let at = self.position(member, "this member of an array")?;
                Ok(Reference::Element { array: object, at, element: *element })
            }
            Type::Str if written.as_deref() == Some("length") => Ok(Reference::TextLength(object)),
            Type::Symbol if written.as_deref() == Some(DESCRIPTION) => Ok(self.description(object)),
            Type::Str => {
                let at = self.position(member, "this member of a string")?;
                Ok(Reference::Unit { text: object, at })
            }
            Type::Struct(shape) => self.member_of_tuple(member, object, shape),
            Type::Ptr => self.member_of_object(member, object),
            Type::Closure(_) => self.member_of_function(member, object),
            Type::Union(_) => self.member_of_union(member, object),
            ty => self.fail(span, format!("a member of a value of type {ty}")),
        }
    }

    /// The place `member` names in `object`, which is no instance of a known class.
    fn member_of_object(&mut self, member: &MemberExpr, object: Value) -> Lower<Reference> {
        if let Some(place) = self.enum_name(member, object)? {
            return Ok(place);
        }
        let receivers = vec![self.checked(&member.obj)?];
        if let Some(element) = self.element_reference(member, object, &receivers)? {
            return Ok(element);
        }
        if let Some(name) = self.name_of_any(member, &receivers)? {
            return Ok(Reference::Named { object, receivers, name });
        }
        self.keyed(member, |_, name| Ok(Reference::Property { object, receivers: receivers.clone(), name }))
    }

    /// The place `member` names in the properties of the function `object`.
    fn member_of_function(&mut self, member: &MemberExpr, object: Value) -> Lower<Reference> {
        let of = self.checked(&member.obj)?;
        let receivers = self.cx.functions_among(of);
        let place = |name| Reference::OfFunction { function: object, receivers: receivers.clone(), name };
        self.keyed(member, |_, name| Ok(place(name)))
    }

    /// The place `member` names in the tuple `object`, laid out as `shape`.
    fn member_of_tuple(&mut self, member: &MemberExpr, object: Value, shape: u32) -> Lower<Reference> {
        let (span, written) = (member.span, written_name(&member.prop));
        let fields = &self.cx.out.shapes[shape as usize].fields;
        if written.as_deref() == Some("length") {
            return Ok(Reference::Size(fields.len()));
        }
        let fields = fields.clone();
        if written.is_none() && self.cx.is_position(member) {
            let at = self.position(member, "this member of a tuple")?;
            return Ok(Reference::PositionAt { tuple: object, at });
        }
        self.keyed(member, |f, name| {
            let found = fields.iter().position(|field| field.name == name);
            let Some(field) = found else { return f.fail(span, "this member of a tuple") };
            Ok(Reference::Position { tuple: object, field: index(field), ty: fields[field].ty.clone() })
        })
    }

    /// The string that names a property of `receivers`, whose type has an index signature by string; none when the
    /// program writes the name or the type has no such signature.
    pub fn name_of_any(&mut self, member: &MemberExpr, receivers: &[TypeId]) -> Lower<Option<Value>> {
        let MemberProp::Computed(computed) = &member.prop else { return Ok(None) };
        let is_open = !self.cx.properties(receivers, STRING_INDEX_KEY).is_empty();
        if !is_open || !self.cx.keys(&computed.expr).is_empty() || written_name(&member.prop).is_some() {
            return Ok(None);
        }
        let name = self.expr(&computed.expr)?;
        Ok(if self.ty(name) == Type::Str { Some(name) } else { None })
    }

    /// The index `member` reads, as a `number`; `named` says what a member that is no index is.
    pub fn position(&mut self, member: &MemberExpr, named: &str) -> Lower<Value> {
        // The name of a place, as in `list["1"]`, is its number, and `list["NaN"]` is `list.NaN`.
        let number = written_name(&member.prop).filter(|name| is_number_name(name)).and_then(|name| name.parse().ok());
        if let Some(number) = number {
            return Ok(self.number(number));
        }
        let MemberProp::Computed(computed) = &member.prop else {
            return self.fail(member.span, named);
        };
        let at = self.expr(&computed.expr)?;
        let at = self.as_float(at);
        if self.ty(at) != Type::F64 {
            return self.fail(member.span, "an index that is not a `number`");
        }
        Ok(at)
    }

    /// The place `place` gives for the name of `member`, or the ones for each name its key may be.
    pub fn keyed(
        &mut self,
        member: &MemberExpr,
        place: impl Fn(&Self, String) -> Lower<Reference>,
    ) -> Lower<Reference> {
        match self.named_member(&member.prop)? {
            Some(Named::One(name)) => place(self, name),
            Some(Named::OneOf(key, keys)) => {
                let places = keys.iter().map(|key| place(self, key.name())).collect::<Lower<_>>()?;
                Ok(Reference::Keyed { key, keys, places })
            }
            None => self.fail(member.span, "a member whose name is not known"),
        }
    }

    /// The value the place holds, of the type it is declared with.
    pub fn load(&mut self, reference: &Reference, span: Span) -> Lower<Value> {
        match reference {
            Reference::Binding(symbol) => self.binding(*symbol, span),
            Reference::Property { object, receivers, name } => self.read_property(*object, receivers, name, span),
            Reference::Static { class, name } => self.read_static(*class, name, span),
            Reference::Element { array, at, element } => self.read_element(*array, *at, element, span),
            Reference::View { view, at, holders } => self.read_view(*view, *at, holders, span),
            Reference::Indexed { object, receivers, at } => {
                self.read_indexed(*object, receivers, &Index { at: *at, name: None }, span)
            }
            Reference::Position { tuple, field, ty } => Ok(self.load_field(*tuple, *field, ty.clone())),
            Reference::Length(array) => {
                let length = self.length(*array);
                Ok(self.whole_number(length))
            }
            Reference::EnumName { object, holder, at } => self.read_enum_name(*object, *holder, *at, span),
            Reference::Raw(texts) => Ok(self.raw_texts(*texts)),
            Reference::Named { object, receivers, name } => self.read_named(*object, receivers, *name, span),
            Reference::OfMatch { list, element, name } => self.read_of_match(*list, element, name, span),
            Reference::TextLength(text) => {
                let length = self.text_length(*text);
                Ok(self.whole_number(length))
            }
            Reference::Unit { text, at } => self.read_unit(*text, *at, span),
            Reference::Keyed { key, keys, places } => {
                self.choose((*key, keys), span, |f, position| f.load(&places[position], span))
            }
            Reference::PositionAt { tuple, at } => self.read_position(*tuple, *at, span),
            Reference::OfUnion { value, receivers, part } => self.load_of_union(*value, receivers, part, span),
            Reference::OfFunction { function, receivers, name } => {
                self.read_of_function(*function, (receivers, name, span))
            }
            Reference::OfSuper(prop) => self.super_member(prop),
            Reference::Size(size) => Ok(self.number(f64::from(index(*size)))),
        }
    }

    pub fn store(&mut self, reference: &Reference, value: Value, span: Span) -> Lower<()> {
        match reference {
            Reference::Binding(symbol) => self.write(*symbol, value, span),
            Reference::Property { object, receivers, name } => {
                self.write_property(*object, receivers, name, value, span)
            }
            Reference::Static { class, name } => self.write_static(*class, name, value, span),
            Reference::Element { array, at, element } => {
                let value = self.fitted(value, element, span)?;
                self.write_element(*array, *at, value);
                Ok(())
            }
            Reference::View { view, at, holders } => self.write_view((*view, *at), holders, value, span),
            Reference::Position { tuple, field, ty } => {
                let value = self.fitted(value, ty, span)?;
                self.cx.note_tuple_write(self.body.type_of(*tuple), span);
                self.store_position(*tuple, *field, value);
                Ok(())
            }
            Reference::Length(array) => {
                let value = self.fitted(value, &Type::F64, span)?;
                self.write_length(*array, value);
                Ok(())
            }
            Reference::Keyed { key, keys, places } => {
                self.choose((*key, keys), span, |f, position| {
                    f.store(&places[position], value, span)?;
                    Ok(f.undefined())
                })?;
                Ok(())
            }
            Reference::OfUnion { value: object, receivers, part } => {
                self.store_of_union((*object, receivers, part), value, span)
            }
            Reference::OfFunction { function, receivers, name } => {
                self.write_of_function(*function, (receivers, name, span), value)
            }
            Reference::OfSuper(prop) => self.write_super(prop, value),
            Reference::PositionAt { .. } => self.fail(span, "a write of a tuple at any index"),
            Reference::Indexed { .. } => self.fail(span, "a write at an index of an object that may be a list"),
            Reference::EnumName { .. } => self.fail(span, "a write into an enum"),
            Reference::OfMatch { .. } | Reference::Named { .. } => self.fail(span, "a write of a property of a match"),
            Reference::Raw(_) => self.fail(span, "a write of the texts of a template"),
            Reference::Size(_) => self.fail(span, "a write of the `length` of a tuple"),
            Reference::TextLength(_) | Reference::Unit { .. } => self.fail(span, "a write into a string"),
        }
    }

    /// The value of `expr`, a member access, of its type after narrowing.
    pub fn member(&mut self, expr: &Expr, member: &MemberExpr) -> Lower<Value> {
        if let Some(value) = self.import_meta(member)? {
            return Ok(value);
        }
        if let Some(value) = self.function_constant(member)? {
            return Ok(value);
        }
        if let Some(symbol) = self.known_symbol(member) {
            return Ok(symbol);
        }
        // `shapes.Circle` of `import * as shapes` is the class, as its name is.
        if let Some(of) = self.class_value(expr)? {
            return self.constructor_value(of, member.span);
        }
        // Nothing narrows a function of a module, and a generic one has here the type arguments the place gives it.
        if let Some(symbol) = self.cx.named(expr).filter(|symbol| self.cx.is_function(*symbol)) {
            return self.function_value(symbol, member.span);
        }
        let reference = self.reference(expr)?;
        let value = self.load(&reference, member.span)?;
        self.narrowed(expr, value)
    }

    /// The place on the left of an assignment, and whether a `!` asserts that it holds a value.
    fn target(&mut self, target: &SimpleAssignTarget) -> Lower<(Reference, bool)> {
        let reference = match target {
            SimpleAssignTarget::Ident(ident) => self.reference(&Expr::Ident(ident.id.clone()))?,
            SimpleAssignTarget::Member(member) => self.reference(&Expr::Member(member.clone()))?,
            SimpleAssignTarget::Paren(paren) => self.reference(&paren.expr)?,
            SimpleAssignTarget::SuperProp(prop) => Reference::OfSuper(prop.clone()),
            SimpleAssignTarget::TsNonNull(inner) => return Ok((self.reference(&inner.expr)?, true)),
            _ => return self.fail(target.span(), "an assignment to this"),
        };
        Ok((reference, false))
    }

    /// The type of what an operator reads from a place.
    fn target_type(&self, target: &SimpleAssignTarget) -> Lower<TypeId> {
        match target {
            SimpleAssignTarget::Ident(ident) => self.checked(&Expr::Ident(ident.id.clone())),
            SimpleAssignTarget::Member(member) => self.checked(&Expr::Member(member.clone())),
            SimpleAssignTarget::Paren(paren) => self.checked(&paren.expr),
            SimpleAssignTarget::SuperProp(prop) => self.checked(&Expr::SuperProp(prop.clone())),
            SimpleAssignTarget::TsNonNull(inner) => self.checked(&inner.expr),
            _ => self.fail(target.span(), "an assignment to this"),
        }
    }

    /// The value an operator reads from a place. The checker refuses one that can be `null` or `undefined` there, unless
    /// a `!` asserts it is not.
    fn operand(&mut self, reference: &Reference, asserted: bool, span: Span) -> Lower<Value> {
        let value = self.load(reference, span)?;
        self.only_as_read(value, span)?;
        if asserted { self.assert_present(value, span) } else { self.present(value, span) }
    }

    /// `value` as the list of `place` when it is a new one without a type: what the assignment gives is the same list.
    fn made_for(&mut self, value: Value, place: &Reference, span: Span) -> Lower<Value> {
        if !self.fresh.contains_key(&value) {
            return Ok(value);
        }
        let ty = match place {
            Reference::Binding(symbol) => Some(self.cx.symbol_type(*symbol, span)?),
            Reference::Property { receivers, name, .. } => self.property_type(receivers, name, span)?,
            Reference::Element { element: ty, .. } | Reference::Position { ty, .. } => Some(ty.clone()),
            _ => None,
        };
        let Some(ty) = ty else { return Ok(value) };
        Ok(self.fresh_as(value, &ty, span)?.unwrap_or(value))
    }

    pub fn assign(&mut self, expr: &Expr, assign: &AssignExpr) -> Lower<Value> {
        let simple = match &assign.left {
            AssignTarget::Simple(simple) => simple,
            AssignTarget::Pat(pat) => {
                let pat = match pat {
                    AssignTargetPat::Array(array) => Pat::Array(array.clone()),
                    AssignTargetPat::Object(object) => Pat::Object(object.clone()),
                    AssignTargetPat::Invalid(invalid) => return self.fail(invalid.span, "an assignment to this"),
                };
                let value = self.expr(&assign.right)?;
                let ty = self.checked(&assign.right)?;
                self.bind_to(&pat, (value, &assign.right), ty, Mode::Assign)?;
                return Ok(value);
            }
        };
        let span = simple.span();
        let (reference, asserted) = self.target(simple)?;
        let op = match assign.op {
            AssignOp::Assign => {
                let value = self.expr(&assign.right)?;
                let value = self.made_for(value, &reference, span)?;
                self.store(&reference, value, span)?;
                self.fresh.remove(&value);
                return Ok(value);
            }
            AssignOp::AndAssign => return self.assign_if(expr, &reference, BinaryOp::LogicalAnd, assign),
            AssignOp::OrAssign => return self.assign_if(expr, &reference, BinaryOp::LogicalOr, assign),
            AssignOp::NullishAssign => return self.assign_if(expr, &reference, BinaryOp::NullishCoalescing, assign),
            op => compound(op),
        };
        let left = self.operand(&reference, asserted, span)?;
        let right = self.expr(&assign.right)?;
        let types = [self.target_type(simple)?, self.checked(&assign.right)?];
        // An earlier assignment may tell which of its types the place holds.
        let held = self.cx.value_type(types[0], span)?;
        let left = if types[0] == well_known::ERROR { left } else { self.convert(left, &held, span)? };
        let value = match self.stepped_whole(&reference, op, [left, right]) {
            Some(value) => value,
            None => self.operator(op, [left, right], types, assign.span)?,
        };
        self.store(&reference, value, span)?;
        Ok(value)
    }

    /// `x &&= y`, `x ||= y` or `x ??= y`, which writes `x` only when it evaluates `y`.
    fn assign_if(&mut self, expr: &Expr, target: &Reference, op: BinaryOp, assign: &AssignExpr) -> Lower<Value> {
        let span = assign.left.span();
        let left = self.load(target, span)?;
        self.only_as_read(left, span)?;
        let ty = self.type_at(expr)?;
        let (go_on, stay) = (self.body.block(), self.body.block());
        let (join, out) = self.join(ty.clone());
        let go = match op {
            BinaryOp::NullishCoalescing => self.holds(left, is_unit),
            _ => self.truthy(left, span)?,
        };
        let (then, otherwise) = if op == BinaryOp::LogicalOr { (stay, go_on) } else { (go_on, stay) };
        self.body.branch(go, then, otherwise);
        self.body.go_to(stay);
        self.keep(left, &ty, join, span)?;
        self.body.go_to(go_on);
        let value = self.expr(&assign.right)?;
        self.store(target, value, span)?;
        let value = self.convert(value, &ty, span)?;
        self.body.jump_with(join, value);
        self.body.go_to(join);
        Ok(out)
    }

    pub fn update(&mut self, update: &UpdateExpr) -> Lower<Value> {
        let (arg, asserted) = match &*update.arg {
            Expr::TsNonNull(inner) => (&*inner.expr, true),
            arg => (arg, false),
        };
        let reference = self.reference(arg)?;
        let old = self.operand(&reference, asserted, bare(arg).span())?;
        let op = if update.op == UpdateOp::PlusPlus { BinaryOp::Add } else { BinaryOp::Sub };
        if self.may_be_big(old) {
            let new = self.stepped_either(op, old, update.span)?;
            self.store(&reference, new, arg.span())?;
            return Ok(if update.prefix { new } else { old });
        }
        let (old, one) = if self.ty(old) == Type::BigInt {
            (old, self.body.emit(Op::Bigconst("1".to_owned()), Type::BigInt))
        } else if let Some(one) = self.native_one(old) {
            (old, one)
        } else {
            (self.convert(old, &Type::F64, arg.span())?, self.number(1.0))
        };
        let new = match self.stepped_whole(&reference, op, [old, one]) {
            Some(new) => new,
            None => self.operator(op, [old, one], [well_known::NUMBER; 2], update.span)?,
        };
        self.store(&reference, new, arg.span())?;
        Ok(if update.prefix { new } else { old })
    }

    /// `old`, which holds a number or a `bigint`, with one of its kind added or taken.
    fn stepped_either(&mut self, op: BinaryOp, old: Value, span: Span) -> Lower<Value> {
        let out = self.cx.union(&[Type::F64, Type::BigInt]);
        self.per_member(old, &out, |f, inner, member| {
            let one = if *member == Type::BigInt {
                f.body.emit(Op::Bigconst("1".to_owned()), Type::BigInt)
            } else {
                f.number(1.0)
            };
            let new = f.operator(op, [inner, one], [well_known::NUMBER; 2], span)?;
            f.convert(new, &out, span).map(Some)
        })
    }

    /// Goes to `join` with `left` as a `ty`. When the checker saw that the left side always goes on to the right one, it
    /// throws `ERR_BAD_CAST`: the place holds another value by now.
    pub fn keep(&mut self, left: Value, ty: &Type, join: rtc_ir::BlockId, span: Span) -> Lower<()> {
        let from = self.ty(left);
        // A function goes where one with other parameters is kept, through an adapter.
        if self.cx.members(&from).iter().any(|member| self.cx.fits(member, ty)) {
            let value = self.convert(left, ty, span)?;
            self.body.jump_with(join, value);
        } else {
            self.is_none_of(ty);
        }
        Ok(())
    }
}

/// The operator of a compound assignment.
fn compound(op: AssignOp) -> BinaryOp {
    match op {
        AssignOp::SubAssign => BinaryOp::Sub,
        AssignOp::MulAssign => BinaryOp::Mul,
        AssignOp::DivAssign => BinaryOp::Div,
        AssignOp::ModAssign => BinaryOp::Mod,
        AssignOp::ExpAssign => BinaryOp::Exp,
        AssignOp::LShiftAssign => BinaryOp::LShift,
        AssignOp::RShiftAssign => BinaryOp::RShift,
        AssignOp::ZeroFillRShiftAssign => BinaryOp::ZeroFillRShift,
        AssignOp::BitOrAssign => BinaryOp::BitOr,
        AssignOp::BitXorAssign => BinaryOp::BitXor,
        AssignOp::BitAndAssign => BinaryOp::BitAnd,
        _ => BinaryOp::Add,
    }
}
