//! The objects of a class (009 FR-009): `new`, `super(…)`, the initializers of the fields and `instanceof`.

use rtc_analysis::collect::{constructor_param, field_name, instance_initializer};
use rtc_analysis::escape::Region;
use rtc_analysis::escape::ops::AllocationKind;
use rtc_analysis::layout::Absence;
use rtc_analysis::model::ClassId;
use rtc_ir::{Op, Signature, Type, Value};
use rtc_swc::ast::{BinExpr, BinaryOp, ClassMember, Expr, Key, MemberExpr, MemberProp, NewExpr};
use rtc_swc::common::{Span, Spanned};

use crate::calls::Arguments;
use crate::class_code::written_constructor;
use crate::class_env::ClassRef;
use crate::classes::Callable;
use crate::context::{FunctionCx, Lower, Receiver};
use crate::exprs::bare;
use crate::instances::ClassKey;
use crate::new_target::is_new_target;
use crate::types::generic_class;

/// What an expression that gives the class of an object reads it of.
enum Constructed<'e> {
    /// `value.constructor`.
    Of(&'e Expr),
    /// `new.target`: the object of the constructor.
    Here(Span),
}

fn constructed(expr: &Expr) -> Option<Constructed<'_>> {
    match bare(expr) {
        Expr::Member(MemberExpr { obj, prop: MemberProp::Ident(name), .. }) if &*name.sym == "constructor" => {
            Some(Constructed::Of(obj))
        }
        expr if is_new_target(expr) => Some(Constructed::Here(expr.span())),
        _ => None,
    }
}

impl FunctionCx<'_, '_> {
    /// The object the function runs on, seen as one of its class; in a static member of a class declared in a
    /// function, the environment of the class.
    pub fn this_object(&mut self) -> Option<Value> {
        match self.this? {
            Receiver::Value(value) => Some(value),
            Receiver::Captured(field) => Some(self.captured(field)),
        }
    }

    /// `new C(…)`.
    pub fn new_object(&mut self, new: &NewExpr) -> Lower<Value> {
        let arguments =
            Arguments { args: new.args.as_deref().unwrap_or_default(), span: new.span, by_native: false, texts: None };
        let Some(of) = self.class_value(&new.callee)? else {
            if self.cx.named(&new.callee).is_none() && !matches!(bare(&new.callee), Expr::Ident(_) | Expr::This(_)) {
                return self.fail(new.span, "a `new` of this value");
            }
            if self.cx.is_generic_class(self.checked(&new.callee)?) {
                return self.fail(new.span, "a `new` of a generic class that is a value");
            }
            let constructor = self.expr(&new.callee)?;
            return self.call_value(constructor, &new.callee, &arguments);
        };
        self.keep_literal(new);
        self.object_of(of, &arguments)
    }

    /// An object of the class `of`, made with `arguments`.
    pub fn object_of(&mut self, of: ClassRef, arguments: &Arguments<'_>) -> Lower<Value> {
        let Some(key) = self.cx.key_at(of.class, arguments.span) else {
            return self.fail(arguments.span, "a `new` of a class the analysis did not find");
        };
        let region = self.cx.region_of(AllocationKind::Instance, arguments.span)?;
        let (object, constructor) = self.empty_object(key, region, arguments.span)?;
        let args = self.args(arguments, constructor.rest, constructor.own_params())?;
        self.construct(object, constructor, of.environment, args);
        let object = self.cast(object, &Type::Ptr);
        self.exact.insert(object, key);
        Ok(object)
    }

    /// An object of the class `key` whose constructor has not run, and the constructor.
    pub fn empty_object(&mut self, key: ClassKey, region: Region, span: Span) -> Lower<(Value, Callable)> {
        let ty = self.cx.class_type(key, span)?;
        let object = self.alloc(ty, region);
        let absences = self.cx.absences(self.cx.instance(key).shape);
        self.start_fields(object, &absences, |absence| absence != Absence::Bit, span)?;
        Ok((object, self.cx.constructor(key, span)?))
    }

    /// Runs `constructor` on `object`, with the environment of its class if it has one.
    pub fn construct(&mut self, object: Value, constructor: Callable, environment: Option<Value>, args: Vec<Value>) {
        let this = self.cast(object, &constructor.signature.params[0]);
        let args = [this].into_iter().chain(environment).chain(args).collect();
        self.call_op(Op::Call { function: constructor.name, args }, Type::Void);
    }

    /// The class whose code this is, with its environment, in a constructor or a method.
    fn own_class(&mut self, class: ClassId, span: Span) -> Lower<(ClassRef, Value)> {
        let Some(this) = self.this_object() else { return self.fail(span, "`super` here") };
        let is_local = self.cx.is_local_class(class);
        let environment = is_local.then(|| self.environment_of_object(this, class));
        Ok((ClassRef { class, environment }, this))
    }

    /// Runs the constructor of `base`, the superclass, on the object of the function.
    pub fn construct_base(&mut self, parent: Callable, args: Vec<Value>, span: Span) -> Lower<()> {
        let Some(scope) = self.scope else { return self.fail(span, "`super` here") };
        let (own, this) = self.own_class(scope.home, span)?;
        let base = self.base_of(own, span)?;
        self.construct(this, parent, base.environment, args);
        Ok(())
    }

    /// The class whose code this is, with its environment, in any member.
    pub fn class_around(&mut self, span: Span) -> Lower<ClassRef> {
        let Some(scope) = self.scope else { return self.fail(span, "a private name here") };
        if !scope.is_static {
            return Ok(self.own_class(scope.home, span)?.0);
        }
        let of = ClassRef { class: scope.class, environment: self.this_object() };
        self.ancestor(of, scope.home, span)
    }

    /// `super(…)`, after which the fields of the class get their values.
    pub fn super_constructor(&mut self, arguments: &Arguments<'_>) -> Lower<Value> {
        let key = self.scope.and_then(|s| s.key);
        let (Some(key), Some(base)) = (key, key.and_then(|key| self.cx.instance(key).base)) else {
            return self.fail(arguments.span, "`super` of this class");
        };
        let parent = self.cx.constructor(base, arguments.span)?;
        let args = self.args(arguments, parent.rest, parent.own_params())?;
        self.construct_base(parent, args, arguments.span)?;
        self.initialize(key)?;
        Ok(self.undefined())
    }

    /// Gives the fields of the class `key` the values of their initializers, and of the parameters that declare them.
    pub fn initialize(&mut self, key: ClassKey) -> Lower<()> {
        let class = self.cx.instance(key).class;
        let Some(ast) = self.cx.class_ast(class) else { return Ok(()) };
        let instance = [self.cx.instance_type(key)];
        for member in &ast.body {
            let Some(initializer) = instance_initializer(member) else { continue };
            let name = match member {
                ClassMember::ClassProp(p) => self.cx.key_name(class, &p.key),
                ClassMember::PrivateProp(p) => Some(format!("#{}", p.key.name)),
                ClassMember::AutoAccessor(a) => match &a.key {
                    Key::Private(name) => Some(format!("#{}", name.name)),
                    Key::Public(key) => self.cx.key_name(class, key),
                },
                _ => None,
            };
            let Some(name) = name else { return self.fail(member.span(), "a computed key") };
            let value = self.expr(initializer)?;
            let Some(this) = self.this_object() else { return self.fail(member.span(), "`this` here") };
            self.write_property(this, &instance, &name, value, member.span())?;
        }
        let params = written_constructor(ast).into_iter().flat_map(|c| &c.params).map(constructor_param);
        for param in params {
            let Some(binding) = field_name(&param) else { continue };
            let symbol = self.cx.declared(&binding.id)?;
            let value = self.read(symbol, binding.id.span)?;
            let Some(this) = self.this_object() else { return self.fail(binding.id.span, "`this` here") };
            self.write_property(this, &instance, &binding.id.sym, value, binding.id.span)?;
        }
        Ok(())
    }

    /// `left instanceof C`, where `value` is the one of `left`.
    pub fn instance_of(&mut self, value: Value, left: &Expr, class: &Expr) -> Lower<Value> {
        let Some(of) = self.class_value(class)? else {
            return self.instance_of_library(value, left, class);
        };
        self.instance_of_class(value, of, class.span())
    }

    /// `value.constructor === C`, `new.target === C`, or `!==`: whether the object is of `C` itself
    /// and of no class that extends it. None for any other expression.
    pub fn constructor_test(&mut self, bin: &BinExpr) -> Lower<Option<Value>> {
        let is_negated = match bin.op {
            BinaryOp::EqEqEq => false,
            BinaryOp::NotEqEq => true,
            _ => return Ok(None),
        };
        let (object, class) = match (constructed(&bin.left), constructed(&bin.right)) {
            (Some(object), None) => (object, &bin.right),
            (None, Some(object)) => (object, &bin.left),
            _ => return Ok(None),
        };
        let Some(of) = self.class_value(class)? else { return Ok(None) };
        let value = match object {
            Constructed::Of(object) => self.expr(object)?,
            Constructed::Here(span) => self.constructed_here(span)?,
        };
        let classes = &self.cx.program().classes;
        let derived: Vec<ClassId> = (0..classes.len()).filter(|id| classes[*id].base == Some(of.class)).collect();
        let (join, out) = self.join(Type::I1);
        for class in derived {
            let held = self.instance_of_class(value, ClassRef { class, environment: None }, bin.span)?;
            let (yes, next) = (self.body.block(), self.body.block());
            self.body.branch(held, yes, next);
            self.body.go_to(yes);
            let no = self.boolean(false);
            self.body.jump_with(join, no);
            self.body.go_to(next);
        }
        let held = self.instance_of_class(value, of, bin.span)?;
        self.body.jump_with(join, held);
        self.body.go_to(join);
        Ok(Some(if is_negated { self.not(out) } else { out }))
    }

    pub fn instance_of_class(&mut self, value: Value, of: ClassRef, span: Span) -> Lower<Value> {
        let classes = &self.cx.shared.instances.classes;
        // The program may make no object of the class, or of several instantiations of it.
        let keys: Vec<ClassKey> = (0..classes.len()).filter(|key| classes[*key].class == of.class).collect();
        let ty = self.ty(value);
        if let Type::Union(_) = ty {
            return self.per_member(value, &Type::I1, |f, inner, member| {
                let member = member.clone();
                f.is_instance((inner, &member), of, &keys, span).map(Some)
            });
        }
        self.is_instance((value, &ty), of, &keys, span)
    }

    fn is_instance(
        &mut self,
        (value, ty): (Value, &Type),
        of: ClassRef,
        keys: &[ClassKey],
        span: Span,
    ) -> Lower<Value> {
        if *ty != Type::Ptr && !self.cx.is_view(ty) {
            return Ok(self.boolean(false));
        }
        let value = self.seen_through(value);
        if self.ty(value) != Type::Ptr {
            return self.per_member(value, &Type::I1, |f, inner, member| {
                let member = member.clone();
                f.is_instance((inner, &member), of, keys, span).map(Some)
            });
        }
        if let ([only], None) = (keys, of.environment)
            && let Type::Struct(shape) = self.cx.class_type(*only, span)?
        {
            return Ok(self.body.emit(Op::InstanceOf { value, shape }, Type::I1));
        }
        let (join, out) = self.join(Type::I1);
        for key in keys {
            let class = self.cx.class_type(*key, span)?;
            let Type::Struct(shape) = class else { continue };
            let (yes, next) = (self.body.block(), self.body.block());
            let held = self.body.emit(Op::InstanceOf { value, shape }, Type::I1);
            self.body.branch(held, yes, next);
            self.body.go_to(yes);
            let same = match of.environment {
                Some(environment) => {
                    let object = self.cast(value, &class);
                    self.is_of(object, of.class, environment)
                }
                None => self.boolean(true),
            };
            self.body.jump_with(join, same);
            self.body.go_to(next);
        }
        let no = self.boolean(false);
        self.body.jump_with(join, no);
        self.body.go_to(join);
        Ok(out)
    }

    /// The class whose members `super` names here, its environment, and whether they are its statics.
    pub fn super_class(&mut self, span: Span) -> Lower<(ClassRef, bool)> {
        let Some(scope) = self.scope else { return self.fail(span, "`super` here") };
        if !scope.is_static {
            let (own, _) = self.own_class(scope.home, span)?;
            return Ok((self.base_of(own, span)?, false));
        }
        let home = self.class_around(span)?;
        Ok((self.base_of(home, span)?, true))
    }

    /// A class as a value: a function that makes an object of it.
    pub fn constructor_value(&mut self, of: ClassRef, span: Span) -> Lower<Value> {
        let Some(key) = self.cx.key_at(of.class, span) else { return self.generic_class_value(of, span) };
        let params = self.cx.constructor(key, span)?.own_params().to_vec();
        let name = format!("{}.@new", self.cx.instance(key).name);
        let is_local = of.environment.is_some();
        self.closure_of(name, (Signature::new(params, Type::Ptr), of.environment), span, |f, params| {
            // What the analysis does not know the class of holds its arguments for as long as the core lives.
            let (object, constructor) = f.empty_object(key, Region::Heap, span)?;
            let environment = f.env.filter(|_| is_local);
            f.construct(object, constructor, environment, params.to_vec());
            let object = f.cast(object, &Type::Ptr);
            f.return_value(object, span)
        })
    }

    /// A generic class as a value of its own type, which has its static members and makes no objects.
    fn generic_class_value(&mut self, of: ClassRef, span: Span) -> Lower<Value> {
        let class = &self.cx.program().classes[of.class];
        let (value, name) = (class.value, format!("{}.@generic", class.name));
        if !self.cx.is_generic_class(value) {
            return self.fail(span, "a class as a value that the analysis did not find");
        }
        self.closure_of(name, (generic_class(), of.environment), span, |f, _| {
            f.fail_cast(value, &Type::Null);
            Ok(())
        })
    }
}
