//! The functions of a class (009 FR-009): its constructor, its methods and accessors, and the bridges of its vtable.

use rtc_analysis::collect::constructor_param;
use rtc_analysis::model::{ClassId, FunctionId, Param};
use rtc_analysis::subst::Env;
use rtc_ir::{Op, Value};
use rtc_swc::ast::{Class, ClassMember, Constructor, Pat};
use rtc_swc::common::Span;
use rtc_types::intern::TypeId;

use crate::class_env::ClassRef;
use crate::classes::{Callable, Member};
use crate::context::{FunctionCx, Lower, ModuleCx, Receiver, Scope};
use crate::functions::{Source, emit};
use crate::instances::ClassKey;

/// The constructor `class` writes.
pub(crate) fn written_constructor(class: &Class) -> Option<&Constructor> {
    class.body.iter().find_map(|m| match m {
        ClassMember::Constructor(c) if c.body.is_some() => Some(c),
        _ => None,
    })
}

impl<'a> ModuleCx<'a> {
    /// Lowers the constructor, the methods, the accessors and the bridges of the class `key`, a class of the module.
    pub fn class_functions(&mut self, key: ClassKey) {
        let instance = self.instance(key);
        let Some(info) = &self.shared.model.classes[instance.class] else { return };
        let span = info.ast.span;
        self.env.clone_from(&instance.env);
        let constructor = self.constructor_function(key, info.ast);
        self.unsupported.extend(constructor.err());
        for method in info.methods.iter().filter(|m| !m.is_static) {
            let Some(id) = method.function else { continue };
            self.each_method(instance.class, id, instance.env.len(), &instance.env);
        }
        self.env.clone_from(&instance.env);
        if self.shapes().shapes[instance.shape].layout.vtable {
            for (first, name, kind) in self.slot_members(key) {
                let done = self.bridge(key, first, Member { name: &name, kind, args: &[], called: &[] }, span);
                self.unsupported.extend(done.err());
            }
        }
    }

    /// Lowers the static methods and accessors of `class`, a class of the module.
    pub fn static_functions(&mut self, class: ClassId) {
        let Some(info) = &self.shared.model.classes[class] else { return };
        for id in info.methods.iter().filter(|m| m.is_static).filter_map(|m| m.function) {
            self.each_method(class, id, 0, &Vec::new());
        }
    }

    /// Lowers the method `id` of `class` with each list of type arguments whose first ones, `taken` of them, are those
    /// of `outside`.
    fn each_method(&mut self, class: ClassId, id: FunctionId, taken: usize, outside: &Env) {
        let instances = self.shared.instances.functions.get(&id);
        for (env, _) in instances.into_iter().flatten().filter(|(env, _)| env[..taken] == outside[..]) {
            self.env.clone_from(env);
            let done = self.method(class, id);
            self.unsupported.extend(done.err());
        }
        self.env.clear();
    }

    /// Lowers the method `id` of `class` with the type arguments in force, and its copies when it is static.
    fn method(&mut self, class: ClassId, id: FunctionId) -> Lower<()> {
        let info = &self.shared.model.functions[id];
        let Some(source) = self.method_source(class, id) else { return Ok(()) };
        self.runs_through(&source)?;
        let own = self.env.len() - info.type_params.len();
        let args: Vec<TypeId> = self.env[own..].iter().map(|(_, ty)| *ty).collect();
        let member = Member { name: &info.name, kind: info.kind, args: &args, called: &[] };
        if info.is_static {
            for this in [class].into_iter().chain(self.copies(class, member)) {
                let Some(function) = self.static_function((this, class), member, source.span)? else { continue };
                let scope = Scope { class: this, home: class, key: None, is_static: true };
                self.method_code(&source, function.callable, scope)?;
            }
            return Ok(());
        }
        let Some(key) = self.shared.instances.key(class, &self.env[..own].to_vec()) else { return Ok(()) };
        let callable = self.member(key, member, source.span)?;
        self.method_code(&source, callable, Scope { class, home: class, key: Some(key), is_static: false })
    }

    fn method_code(&mut self, source: &Source<'_>, callable: Callable, scope: Scope) -> Lower<()> {
        let Callable { name, signature, types, .. } = callable;
        let taken = signature.params.len() - types.len();
        emit(self, name, source.span, &signature, None, |f, params| {
            f.enter_class(scope, params[..taken].first().copied(), source.span)?;
            f.code(source, &params[taken..], &types)
        })
    }

    /// The function of `class` in the source whose function is `id`.
    fn method_source(&self, class: ClassId, id: FunctionId) -> Option<Source<'a>> {
        let node = self.shared.model.functions[id].node;
        let functions = self.class_ast(class)?.body.iter().filter_map(|member| match member {
            ClassMember::Method(m) => Some(&*m.function),
            ClassMember::PrivateMethod(m) => Some(&*m.function),
            _ => None,
        });
        let mut found = functions.filter(|f| (f.span.lo.0, f.span.hi.0) == (node.lo, node.hi));
        found.next().and_then(Source::function)
    }

    /// The function that fills the slot of a method of the class `key` whose signature is not the one of the slot: it
    /// converts the arguments and the result.
    fn bridge(&mut self, key: ClassKey, first: ClassKey, member: Member<'_>, span: Span) -> Lower<()> {
        if self.owner(key, member) != Some(key) {
            return Ok(());
        }
        let slot = self.slot(key, first, member, span)?;
        let own = self.member(key, member, span)?;
        let name = self.bridge_name(&own.name, first);
        if slot.function.as_ref() != Some(&name) {
            return Ok(());
        }
        emit(self, name, span, &slot.signature, None, |f, params| {
            let args = f.passed(params, &own.signature.params, span)?;
            let value = f.call_op(Op::Call { function: own.name, args }, own.signature.ret);
            f.return_value(value, span)
        })
    }

    fn constructor_function(&mut self, key: ClassKey, ast: &Class) -> Lower<()> {
        let callable = self.constructor(key, ast.span)?;
        if !callable.is_live {
            return Ok(());
        }
        let Callable { name, signature, types, .. } = callable;
        let class = self.instance(key).class;
        let taken = signature.params.len() - types.len();
        emit(self, name, ast.span, &signature, None, |f, params| {
            let environment = params[1..taken].first().copied();
            f.enter_constructor(
                Scope { class, home: class, key: Some(key), is_static: false },
                params[0],
                environment,
            )?;
            let values = &params[taken..];
            match written_constructor(ast) {
                Some(written) => f.written_code(key, ast, written, (values, &types)),
                None => f.implicit_code(key, ast, values),
            }
        })
    }
}

impl FunctionCx<'_, '_> {
    /// The code of a constructor the class does not write: it passes its arguments to the superclass.
    fn implicit_code(&mut self, key: ClassKey, ast: &Class, values: &[Value]) -> Lower<()> {
        if let Some(base) = self.cx.instance(key).base {
            let parent = self.cx.constructor(base, ast.span)?;
            let args = self.passed(values, parent.own_params(), ast.span)?;
            self.construct_base(parent, args, ast.span)?;
        }
        self.initialize(key)?;
        self.end_of_code(ast.span)
    }

    fn written_code(
        &mut self,
        key: ClassKey,
        ast: &Class,
        written: &Constructor,
        (values, types): (&[Value], &[TypeId]),
    ) -> Lower<()> {
        let pats = written.params.iter().map(constructor_param).map(|param| match param {
            Param::Pattern(pat) => pat.clone(),
            Param::Field(binding) => Pat::Ident(binding.clone()),
            Param::FieldDefault(assign) => Pat::Assign(assign.clone()),
        });
        let pats: Vec<Pat> = pats.collect();
        self.parameters(&pats.iter().collect::<Vec<_>>(), values, types)?;
        if self.cx.instance(key).base.is_none() {
            self.initialize(key)?;
        }
        self.block(written.body.as_ref().map_or(&[], |body| &body.stmts))?;
        self.end_of_code(ast.span)
    }

    /// Puts the function in the scope of a class: `this` is `receiver`, the object or, in a static member of a class
    /// declared in a function, the environment of the class.
    fn enter_class(&mut self, scope: Scope, receiver: Option<Value>, span: Span) -> Lower<()> {
        self.scope = Some(scope);
        self.this = receiver.map(Receiver::Value);
        let Some(receiver) = receiver.filter(|_| self.cx.is_local_class(scope.home)) else { return Ok(()) };
        let environment = if scope.is_static {
            let of = ClassRef { class: scope.class, environment: Some(receiver) };
            self.ancestor(of, scope.home, span)?.environment.unwrap_or(receiver)
        } else {
            self.environment_of_object(receiver, scope.home)
        };
        self.open_environment(scope.home, environment)
    }

    /// The same for a constructor, which gives the object `this` the environment of its class.
    fn enter_constructor(&mut self, scope: Scope, this: Value, environment: Option<Value>) -> Lower<()> {
        self.scope = Some(scope);
        self.this = Some(Receiver::Value(this));
        let Some(environment) = environment else { return Ok(()) };
        self.keep_environment(this, scope.class, environment);
        self.open_environment(scope.class, environment)
    }
}
