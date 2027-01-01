//! What is only known when the program runs: the objects that `JSON.parse` makes, whose keys no shape has, the arrays of
//! an `unknown`, and the operator `in`. An object of any keys gets to a type through the narrowing of an `unknown`, so
//! only a type whose properties are `unknown` can have one.

use rtc_analysis::compat::admits;
use rtc_analysis::layout::Absence;
use rtc_analysis::model::ClassId;
use rtc_ir::inst::{BinaryOp as Bin, IntCond};
use rtc_ir::{BlockId, Op, Type, Value};
use rtc_swc::ast::{BinExpr, Expr, Lit, PrivateName};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::{STRING_INDEX_KEY, TypeId};

use crate::alloc::REGION_HEAP;
use crate::class_env::ClassRef;
use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::integers::native_of;
use crate::objects::{At, Slot};

/// The function of the runtime that gives the elements of any array as `unknown`, in a copy when they are not.
pub(crate) const UNKNOWN_LIST: &str = "rt_unknown_list";
/// What `rt_dynamic_find` gives for an object that `JSON.parse` did not make.
const NOT_DYNAMIC: i64 = -2;
/// The members that every object has (ECMA-262 §20.1.3).
pub(crate) const OF_EVERY_OBJECT: [&str; 12] = [
    "constructor",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "toString",
    "valueOf",
    "__defineGetter__",
    "__defineSetter__",
    "__lookupGetter__",
    "__lookupSetter__",
    "__proto__",
];
/// The members that every array has besides its elements (ECMA-262 §23.1.3).
pub(crate) const OF_EVERY_ARRAY: [&str; 40] = [
    "length",
    "at",
    "concat",
    "copyWithin",
    "entries",
    "every",
    "fill",
    "filter",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "flat",
    "flatMap",
    "forEach",
    "includes",
    "indexOf",
    "join",
    "keys",
    "lastIndexOf",
    "map",
    "pop",
    "push",
    "reduce",
    "reduceRight",
    "reverse",
    "shift",
    "slice",
    "some",
    "sort",
    "splice",
    "toReversed",
    "toSorted",
    "toSpliced",
    "unshift",
    "values",
    "with",
    "toLocaleString",
    "[Symbol.iterator]",
    "[Symbol.unscopables]",
];
/// The members that every function has (ECMA-262 §20.2.3 and §20.2.4).
const OF_EVERY_FUNCTION: [&str; 7] = ["length", "name", "apply", "bind", "call", "arguments", "caller"];

/// The members that every promise has besides those of every object (ECMA-262 §27.2.5).
pub(crate) const OF_EVERY_PROMISE: [&str; 4] = ["then", "catch", "finally", "[Symbol.toStringTag]"];

/// The key on the left of `in`.
enum Key {
    /// One that the program writes.
    Written(String),
    /// A symbol, by the name of its members.
    Symbol(String),
    /// The text of any other.
    Text(Value),
}

impl Key {
    /// Whether a list may have an element with this key: a name that the program writes, as `"cause"`, is no index.
    fn may_be_index(&self) -> bool {
        match self {
            Self::Written(name) => name.parse::<u32>().is_ok_and(|index| index.to_string() == *name),
            Self::Text(_) => true,
            Self::Symbol(_) => false,
        }
    }
}

impl ModuleCx<'_> {
    /// Whether an object that `JSON.parse` made may be of one of the types `receivers`.
    pub fn admits_dynamic(&self, receivers: &[TypeId]) -> bool {
        let is_open = |ty: &TypeId| admits(&self.shared.types.borrow(), *ty).dynamic();
        self.shared.parses && receivers.iter().any(is_open)
    }
}

impl FunctionCx<'_, '_> {
    /// Whether `object`, of one of the types `receivers`, may be one that `JSON.parse` made.
    pub fn may_be_dynamic(&self, object: Value, receivers: &[TypeId]) -> bool {
        let is_classless = !self.exact.contains_key(&object) && self.cx.class_of(self.body.type_of(object)).is_none();
        is_classless && self.cx.admits_dynamic(receivers)
    }

    /// The place of the property `key` in `object`, or below 0 as `rt_dynamic_find` says.
    pub fn dynamic_place(&mut self, object: Value, key: Value) -> Value {
        let object = self.cast(object, &Type::Ptr);
        self.call_runtime("rt_dynamic_find", vec![object, key])
    }

    /// The array of the values of `object`, which `JSON.parse` made.
    pub fn dynamic_values(&mut self, object: Value) -> Value {
        let ty = Type::array(self.cx.unknown());
        let object = self.cast(object, &Type::Ptr);
        let values = self.call_runtime("rt_dynamic_values", vec![object]);
        self.cast(values, &ty)
    }

    /// Lowers `each` for the property `name` of an object that `JSON.parse` made, and `known` for any other, and joins
    /// the results, of type `result`.
    pub fn per_kind_of_object<E: FnMut(&mut Self, Option<&Slot>) -> Lower<Option<Value>>>(
        &mut self,
        object: Value,
        (receivers, name, span): (&[TypeId], &str, Span),
        result: &Type,
        each: &mut E,
        known: impl FnOnce(&mut Self, &mut E) -> Lower<Value>,
    ) -> Lower<Value> {
        let (join, out) = self.join(result.clone());
        let (made, other) = (self.body.block(), self.body.block());
        let (held, missing) = (self.body.block(), self.body.block());
        let key = self.string(name);
        let at = self.dynamic_place(object, key);
        let not_dynamic = self.int(Type::I64, NOT_DYNAMIC);
        let is_other = self.compare(IntCond::Eq, at, not_dynamic);
        self.body.branch(is_other, other, made);
        self.body.go_to(made);
        let zero = self.int(Type::I64, 0);
        let is_held = self.compare(IntCond::Sge, at, zero);
        self.body.branch(is_held, held, missing);

        self.body.go_to(held);
        let values = self.dynamic_values(object);
        let ty = self.property_type(receivers, name, span)?;
        let ty = ty.unwrap_or_else(|| self.cx.unknown());
        let slot =
            Slot { object: values, field: 0, ty, absence: Absence::Never, is_accessor: false, at: At::Dynamic(at) };
        let value = each(self, Some(&slot))?;
        self.finish_path(join, value);

        self.body.go_to(missing);
        let value = each(self, None)?;
        if value.is_none() {
            self.wrong_property(name);
        }
        self.finish_path(join, value);

        self.body.go_to(other);
        let value = known(self, each)?;
        self.body.jump_with(join, value);
        self.body.go_to(join);
        Ok(out)
    }

    /// The type of what `receivers` have by any name, which are the groups of a match: one may be missing.
    pub fn named_type(&mut self, receivers: &[TypeId], span: Span) -> Lower<Option<Type>> {
        let named = self.cx.properties(receivers, STRING_INDEX_KEY);
        let held = named.iter().map(|p| self.cx.value_type(p.ty, span)).collect::<Lower<Vec<_>>>()?;
        if held.is_empty() {
            return Ok(None);
        }
        Ok(Some(self.cx.union(&held.into_iter().chain([Type::Undefined]).collect::<Vec<_>>())))
    }

    /// The property of `object` that the string `key` names, for the same types.
    pub fn read_named(&mut self, object: Value, receivers: &[TypeId], key: Value, span: Span) -> Lower<Value> {
        let Some(ty) = self.named_type(receivers, span)? else {
            return self.fail(span, "a member whose name is not known");
        };
        self.dynamic_or(object, key, (&ty, span), |f| {
            let missing = f.undefined();
            f.convert(missing, &ty, span)
        })
    }

    /// The value at `at` among those of an object that `JSON.parse` made, as the type of its property. A property whose
    /// type is not `unknown` is one that the program did not look at: any other value throws.
    pub fn dynamic_value(&mut self, slot: &Slot, at: Value) -> Value {
        let unknown = self.cx.unknown();
        let value = self.element(slot.object, at, &unknown);
        if slot.ty == unknown {
            return value;
        }
        let members = self.cx.members(&slot.ty);
        if members.iter().any(|ty| self.cx.is_tuple(ty) || native_of(ty).is_some()) {
            // The places of a group in a match, and a number that may be one of a native type.
            return self.fitted_back(value, &slot.ty, Span::default()).unwrap_or(value);
        }
        let is_simple = |ty: &Type| matches!(ty, Type::I1 | Type::F64 | Type::Str | Type::Null | Type::Undefined);
        let (fits, wrong) = (self.body.block(), self.body.block());
        let is_right = self.holds(value, |ty| is_simple(ty) && members.contains(ty));
        self.body.branch(is_right, fits, wrong);
        self.body.go_to(wrong);
        self.wrong_property("");
        self.body.end(Op::Unreachable);
        self.body.go_to(fits);
        let kept: Vec<Type> = members.into_iter().filter(is_simple).collect();
        let kept = self.cx.union(&kept);
        self.convert(value, &kept, Span::default()).unwrap_or(value)
    }

    /// Runs `made` with the arrays of the keys and of the values of `object` when `JSON.parse` made it, and `known` when
    /// it is any other.
    pub fn with_dynamic(
        &mut self,
        object: Value,
        made: impl FnOnce(&mut Self, Value, Value) -> Lower<()>,
        known: impl FnOnce(&mut Self) -> Lower<()>,
    ) -> Lower<()> {
        let (inside, other, next) = (self.body.block(), self.body.block(), self.body.block());
        let (key, not_dynamic) = (self.string(""), self.int(Type::I64, NOT_DYNAMIC));
        let at = self.dynamic_place(object, key);
        let is_other = self.compare(IntCond::Eq, at, not_dynamic);
        self.body.branch(is_other, other, inside);
        self.body.go_to(inside);
        let plain = self.cast(object, &Type::Ptr);
        let keys = self.call_runtime("rt_dynamic_keys", vec![plain]);
        let keys = self.cast(keys, &Type::array(Type::Str));
        let values = self.dynamic_values(object);
        made(self, keys, values)?;
        self.body.jump(next);
        self.body.go_to(other);
        known(self)?;
        self.body.jump(next);
        self.body.go_to(next);
        Ok(())
    }

    /// The property `key` of `object` as a `ty` when `JSON.parse` made it, `undefined` when it has none, and what `known`
    /// gives for any other object.
    pub fn dynamic_or(
        &mut self,
        object: Value,
        key: Value,
        (ty, span): (&Type, Span),
        known: impl FnOnce(&mut Self) -> Lower<Value>,
    ) -> Lower<Value> {
        let (join, out) = self.join(ty.clone());
        let (made, other) = (self.body.block(), self.body.block());
        let (held, missing) = (self.body.block(), self.body.block());
        let at = self.dynamic_place(object, key);
        let not_dynamic = self.int(Type::I64, NOT_DYNAMIC);
        let is_other = self.compare(IntCond::Eq, at, not_dynamic);
        self.body.branch(is_other, other, made);
        self.body.go_to(made);
        let zero = self.int(Type::I64, 0);
        let is_held = self.compare(IntCond::Sge, at, zero);
        self.body.branch(is_held, held, missing);
        self.body.go_to(held);
        let (values, unknown) = (self.dynamic_values(object), self.cx.unknown());
        let value = self.element(values, at, &unknown);
        let value = self.fitted_back(value, ty, span)?;
        self.body.jump_with(join, value);
        self.body.go_to(missing);
        let undefined = self.undefined();
        let undefined = self.convert(undefined, ty, span)?;
        self.body.jump_with(join, undefined);
        self.body.go_to(other);
        let value = known(self)?;
        self.body.jump_with(join, value);
        self.body.go_to(join);
        Ok(out)
    }

    /// Returns the property `key` of `object` when `JSON.parse` made it, as an `unknown`. The code goes on for any other.
    pub fn return_dynamic(&mut self, object: Value, key: Value, span: Span) -> Lower<()> {
        let (made, other) = (self.body.block(), self.body.block());
        let (held, missing) = (self.body.block(), self.body.block());
        let at = self.dynamic_place(object, key);
        let not_dynamic = self.int(Type::I64, NOT_DYNAMIC);
        let is_other = self.compare(IntCond::Eq, at, not_dynamic);
        self.body.branch(is_other, other, made);
        self.body.go_to(made);
        let zero = self.int(Type::I64, 0);
        let is_held = self.compare(IntCond::Sge, at, zero);
        self.body.branch(is_held, held, missing);
        self.body.go_to(held);
        let (values, unknown) = (self.dynamic_values(object), self.cx.unknown());
        let value = self.element(values, at, &unknown);
        self.body.end(Op::Return(Some(value)));
        self.body.go_to(missing);
        self.return_undefined(span)?;
        self.body.go_to(other);
        Ok(())
    }

    /// The elements of `object`, which the program found to be an array: itself when they are `unknown`, and else a copy.
    pub fn unknown_list(&mut self, object: Value) -> Value {
        self.cx.hold(&Type::Ptr);
        let ty = Type::array(self.cx.unknown());
        let list = self.call_runtime(UNKNOWN_LIST, vec![object]);
        self.cast(list, &ty)
    }

    /// Whether `object` is an array or a tuple.
    pub fn is_list_object(&mut self, object: Value) -> Value {
        let object = self.cast(object, &Type::Ptr);
        let (array, zero) = (self.call_runtime("rt_value_is_array", vec![object]), self.int(Type::I8, 0));
        self.compare(IntCond::Ne, array, zero)
    }

    /// `key in object`.
    pub fn has_property(&mut self, bin: &BinExpr) -> Lower<Value> {
        if let Expr::PrivateName(name) = &*bin.left {
            return self.has_private(name, &bin.right);
        }
        let key = match &*bin.left {
            Expr::Lit(Lit::Str(name)) => Key::Written(name.value.to_string_lossy().into_owned()),
            left if let Some(name) = self.cx.shared.model.symbol_key(self.cx.file, left) => Key::Symbol(name),
            left => {
                let types = [self.checked(left)?];
                let value = self.expr(left)?;
                if self.cx.members(&self.ty(value)).contains(&Type::Symbol) {
                    return self.fail(left.span(), "a symbol that only runs tell on the left of `in`");
                }
                Key::Text(self.text_of(value, &types, REGION_HEAP, left.span())?)
            }
        };
        let types = [self.checked(&bin.right)?];
        let object = self.expr(&bin.right)?;
        self.has_key(object, &key, (&types, bin.span))
    }

    /// `#name in value`: whether the value is an object of the class around that declares the name.
    fn has_private(&mut self, name: &PrivateName, value: &Expr) -> Lower<Value> {
        let Some(class) = self.declares_private(&name.name) else {
            return self.fail(name.span, "this private name on the left of `in`");
        };
        let of = match self.scope {
            _ if !self.cx.is_local_class(class) => ClassRef { class, environment: None },
            Some(scope) if scope.home == class => self.class_around(name.span)?,
            _ => return self.fail(name.span, "a private name of a class around this one, which a function declares,"),
        };
        let value = self.expr(value)?;
        self.instance_of_class(value, of, name.span)
    }

    /// The innermost class around whose objects have the private member `name`; none when it is a static one.
    fn declares_private(&self, name: &str) -> Option<ClassId> {
        // A member of a line of classes may have a name of its own, with the written one before an `@`.
        let written = |name: &str| name.split('@').next().map(str::to_owned);
        let wanted = written(&format!("#{name}"));
        let has = |names: &[String]| names.iter().any(|one| written(one) == wanted);
        let model = self.cx.shared.model;
        let classes = &self.cx.program().classes;
        let mut around = self.scope.map(|scope| scope.home);
        while let Some(class) = around {
            let own = &classes[class].own;
            if has(&own.instance) || has(&own.statics) {
                return has(&own.instance).then_some(class);
            }
            let within = model.classes[class].as_ref().map(|info| info.parent);
            around = std::iter::successors(within, |function| model.functions[*function].parent)
                .find_map(|function| model.functions[function].class);
        }
        None
    }

    fn has_key(&mut self, object: Value, key: &Key, of: (&[TypeId], Span)) -> Lower<Value> {
        if self.cx.is_view(&self.ty(object)) {
            // The question is of the list and not of its view.
            let seen = self.seen_through(object);
            return self.has_key(seen, key, of);
        }
        match self.ty(object) {
            Type::Union(_) => self.per_member(object, &Type::I1, |f, inner, member| {
                let has_keys = member.is_object() || matches!(member, Type::Closure(_) | Type::Str);
                if has_keys { f.has_key(inner, key, of).map(Some) } else { Ok(None) }
            }),
            Type::Array(_) => {
                let length = self.length(object);
                self.has_index(length, key, of.1)
            }
            Type::Struct(shape) if self.is_tuple(shape) => {
                let size = self.cx.out.shapes[shape as usize].fields.len();
                let size = self.int(Type::I64, i64::from(crate::ssa::index(size)));
                self.has_index(size, key, of.1)
            }
            Type::Struct(_) | Type::Ptr => self.object_has_key(object, key, of),
            Type::Promise(_) => Ok(self.has_known_key(key, &OF_EVERY_PROMISE)),
            Type::Closure(_) => Ok(self.has_known_key(key, &OF_EVERY_FUNCTION)),
            // Only an `Iterable` that is a text gets here, and `in` takes objects.
            Type::Str => {
                self.is_no("object");
                Ok(self.never(Type::I1))
            }
            ty => self.fail(of.1, format!("`in` on a value of type {ty}")),
        }
    }

    /// The text of `key`; none for a symbol.
    fn text_of_key(&mut self, key: &Key) -> Option<Value> {
        match key {
            Key::Written(name) => Some(self.string(name)),
            Key::Text(text) => Some(*text),
            Key::Symbol(_) => None,
        }
    }

    /// Whether `key` is one of `names` or a member of every object.
    fn has_known_key(&mut self, key: &Key, names: &[&str]) -> Value {
        let (join, out) = self.join(Type::I1);
        self.known_keys(key, names, join);
        self.known_keys(key, &OF_EVERY_OBJECT, join);
        let none = self.boolean(false);
        self.body.jump_with(join, none);
        self.body.go_to(join);
        out
    }

    /// Whether `key` is `name`; none when the program writes another one.
    fn is_named_key(&mut self, key: &Key, name: &str) -> Option<Value> {
        let is_symbol = self.cx.program().is_symbol_key(name);
        match key {
            Key::Symbol(written) => (is_symbol && written == name).then(|| self.boolean(true)),
            _ if is_symbol => None,
            Key::Written(written) => (written == name).then(|| self.boolean(true)),
            Key::Text(text) => {
                let name = self.string(name);
                Some(self.binary(Bin::Streq, *text, name, Type::I1))
            }
        }
    }

    /// Goes to `join` with `true` when `key` is one of `names`.
    fn known_keys(&mut self, key: &Key, names: &[&str], join: BlockId) {
        for name in names {
            let Some(is_name) = self.is_named_key(key, name) else { continue };
            let (yes, next) = (self.body.block(), self.body.block());
            self.body.branch(is_name, yes, next);
            self.body.go_to(yes);
            let found = self.boolean(true);
            self.body.jump_with(join, found);
            self.body.go_to(next);
        }
    }

    /// Whether a list of `length` elements has `key`: the index of one, or a member of every array.
    fn has_index(&mut self, length: Value, key: &Key, span: Span) -> Lower<Value> {
        if !key.may_be_index() {
            return Ok(self.has_known_key(key, &OF_EVERY_ARRAY));
        }
        let Some(text) = self.text_of_key(key) else { return Ok(self.boolean(false)) };
        let (join, out) = self.join(Type::I1);
        self.known_keys(key, &OF_EVERY_ARRAY, join);
        self.known_keys(key, &OF_EVERY_OBJECT, join);
        // An index is the text of a whole number below the length.
        let number = self.number_of(text, &[], span)?;
        let at = self.whole(number);
        let whole = self.as_number(at);
        let whole = self.text_of(whole, &[], REGION_HEAP, span)?;
        let is_index = self.binary(Bin::Streq, whole, text, Type::I1);
        let below = self.compare(IntCond::Ult, at, length);
        let found = self.binary(Bin::Band, is_index, below, Type::I1);
        self.body.jump_with(join, found);
        self.body.go_to(join);
        Ok(out)
    }

    fn object_has_key(&mut self, object: Value, key: &Key, of: (&[TypeId], Span)) -> Lower<Value> {
        let (join, out) = self.join(Type::I1);
        self.known_keys(key, &OF_EVERY_OBJECT, join);
        if self.may_be_dynamic(object, of.0)
            && let Some(text) = self.text_of_key(key)
        {
            let at = self.dynamic_place(object, text);
            let (made, other) = (self.body.block(), self.body.block());
            let (zero, not_dynamic) = (self.int(Type::I64, 0), self.int(Type::I64, NOT_DYNAMIC));
            let is_other = self.compare(IntCond::Eq, at, not_dynamic);
            self.body.branch(is_other, other, made);
            self.body.go_to(made);
            let found = self.compare(IntCond::Sge, at, zero);
            self.body.jump_with(join, found);
            self.body.go_to(other);
        }
        self.property_in_shapes(object, of, join, |f, name| f.is_named_key(key, name))?;
        if let Key::Written(name) | Key::Symbol(name) = key
            && let Some(has) = self.is_hidden(object, (of.0, name, of.1))?
        {
            let (hidden, other) = (self.body.block(), self.body.block());
            self.body.branch(has, hidden, other);
            self.body.go_to(hidden);
            let found = self.boolean(true);
            self.body.jump_with(join, found);
            self.body.go_to(other);
        }
        let found = self.library_object_has_key(object, key, of.1)?;
        self.body.jump_with(join, found);
        self.body.go_to(join);
        Ok(out)
    }

    /// Whether `object`, of no shape of the program, has the property `key`: it is a list, or one of the library.
    fn library_object_has_key(&mut self, object: Value, key: &Key, span: Span) -> Lower<Value> {
        let (join, out) = self.join(Type::I1);
        let (list, other) = (self.body.block(), self.body.block());
        let is_list = self.is_list_object(object);
        self.body.branch(is_list, list, other);
        self.body.go_to(list);
        let found = if key.may_be_index() {
            let object = self.cast(object, &Type::Ptr);
            let elements = self.unknown_list(object);
            let length = self.length(elements);
            self.has_index(length, key, span)?
        } else {
            self.has_known_key(key, &OF_EVERY_ARRAY)
        };
        self.body.jump_with(join, found);
        self.body.go_to(other);
        let (promise, neither) = (self.body.block(), self.body.block());
        let is_promise = self.is_promise(object)?;
        self.body.branch(is_promise, promise, neither);
        self.body.go_to(promise);
        let found = self.has_known_key(key, &OF_EVERY_PROMISE);
        self.body.jump_with(join, found);
        self.body.go_to(neither);
        let none = self.boolean(false);
        self.body.jump_with(join, none);
        self.body.go_to(join);
        Ok(out)
    }
}
