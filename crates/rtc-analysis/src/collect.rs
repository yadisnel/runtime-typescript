//! Builds the [`Model`]: one walk over each module gives its functions, its classes and what each function uses. The
//! other passes read these lists and walk again only the bodies they need in order.

use std::collections::{BTreeMap, HashMap, HashSet};

use rtc_swc::ast::{
    ArrowExpr, ArrowFunctionBody, AssignOp, AssignPat, AssignTarget, AssignTargetPat, BinaryOp, BindingIdent, Class,
    ClassMember, Decl, DefaultDecl, Expr, ForHead, Function, Ident, JSXElement, JSXElementName, JSXObject, MemberExpr,
    MetaPropKind, MethodKind, ModuleDecl, ModuleItem, ObjectLit, ObjectPat, ObjectPatProp, OptChainBase,
    ParamOrTsParamProp, Pat, Prop, PropName, PropOrSpread, SimpleAssignTarget, Stmt, TsParamPropParam, TsType, VarDecl,
    VarDeclOrExpr, VarDeclarator,
};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::{Type, TypeId};
use rtc_types::ir::{Program, SymbolId};
use rtc_types::walk::{Visit, walk_decl, walk_expr, walk_item, walk_jsx, walk_pat, walk_stmt};

use crate::model::{
    Body, ClassId, ClassInfo, FunctionId, FunctionInfo, FunctionKind, Known, MethodInfo, Model, Named, Node, Param,
    key_name, pattern_names, peel,
};
use crate::uses::{CallForm, CallSite, LoopSite, MemberUse, MemberUseKind, NameUse, Uses};

/// Where what the walk meets is recorded.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Unit {
    Function(FunctionId),
    Binding(SymbolId),
}

struct Collector<'p> {
    model: Model<'p>,
    file: usize,
    function: FunctionId,
    unit: Unit,
    loops: u32,
    /// How many statements are around, those that are the items of a module apart.
    statements: u32,
    class_ids: HashMap<Node, ClassId>,
    /// The functions declared without a body so far, by the function they are in and their name: overloads.
    overloads: HashMap<(FunctionId, String), Vec<SymbolId>>,
    /// The functions, classes and objects a binding is declared with.
    literals: Vec<(SymbolId, Literal<'p>)>,
}

enum Literal<'p> {
    Function(FunctionId),
    Class(ClassId),
    /// An object made by `new` of what this symbol names.
    Instance(SymbolId),
    /// The object of a literal of a file.
    Object(usize, &'p Expr),
}

/// The model of `program`.
pub(crate) fn collect(program: &Program) -> Model<'_> {
    // A symbol that no name declares, as that of an `export * as`, stands for itself alone.
    let declared = program.symbols.iter().enumerate().filter(|(_, symbol)| symbol.decl != rtc_swc::common::DUMMY_SP);
    let by_decl = declared.map(|(id, symbol)| (Node::new(symbol.file, symbol.decl), id)).collect();
    let class_ids = program.classes.iter().enumerate().map(|(id, c)| (Node::new(c.file, c.decl), id)).collect();
    let model = Model {
        program,
        functions: Vec::new(),
        uses: Vec::new(),
        binding_uses: BTreeMap::new(),
        classes: program.classes.iter().map(|_| None).collect(),
        modules: HashMap::new(),
        by_node: HashMap::new(),
        by_symbol: HashMap::new(),
        class_symbols: HashMap::new(),
        made: HashMap::new(),
        objects: HashMap::new(),
        by_decl,
        owners: HashMap::new(),
        assigned: HashSet::new(),
        updated: HashSet::new(),
        known: Known::of(program.classes.len(), program.types.count()),
    };
    let mut collector = Collector {
        model,
        file: 0,
        function: 0,
        unit: Unit::Function(0),
        loops: 0,
        statements: 0,
        class_ids,
        overloads: HashMap::new(),
        literals: Vec::new(),
    };
    for module in &program.modules {
        collector.module(module);
    }
    collector.bind_literals();
    collector.model
}

/// Whether the top level of a module waits: an `await`, a `for await` or an `await using` outside every function.
fn waits(module: &rtc_swc::ast::Module) -> bool {
    struct Waits(bool);
    impl<'a> Visit<'a> for Waits {
        fn function(&mut self, _: &'a Function) {}

        fn constructor(&mut self, _: &'a rtc_swc::ast::Constructor) {}

        fn expr(&mut self, expr: &'a Expr) {
            match expr {
                Expr::Arrow(_) => {}
                Expr::Await(_) => self.0 = true,
                _ => walk_expr(self, expr),
            }
        }

        fn stmt(&mut self, stmt: &'a Stmt) {
            self.0 |= match stmt {
                Stmt::ForOf(each) => each.is_await || matches!(&each.left, ForHead::UsingDecl(using) if using.is_await),
                Stmt::For(looping) => {
                    matches!(&looping.init, Some(VarDeclOrExpr::UsingDecl(using)) if using.is_await)
                }
                _ => false,
            };
            walk_stmt(self, stmt);
        }

        fn decl(&mut self, decl: &'a Decl) {
            self.0 |= matches!(decl, Decl::Using(using) if using.is_await);
            walk_decl(self, decl);
        }
    }
    let mut found = Waits(false);
    rtc_types::walk::walk_module(&mut found, module);
    found.0
}

impl<'p> Collector<'p> {
    fn module(&mut self, module: &'p rtc_types::ir::ModuleIr) {
        self.file = module.file;
        let info = FunctionInfo {
            node: Node::new(module.file, module.ast.span),
            name: module.name.clone(),
            kind: FunctionKind::Module,
            parent: None,
            class: None,
            is_static: false,
            is_async: waits(&module.ast),
            is_generator: false,
            params: Vec::new(),
            body: Body::Module(&module.ast),
            type_params: Vec::new(),
            size: 0,
        };
        let id = self.add(info);
        self.model.modules.insert(module.file, id);
        self.function = id;
        self.unit = Unit::Function(id);
        for item in &module.ast.body {
            self.item(item);
        }
    }

    fn add(&mut self, info: FunctionInfo<'p>) -> FunctionId {
        let id = self.model.functions.len();
        self.model.by_node.insert(info.node, id);
        self.model.functions.push(info);
        self.model.uses.push(Uses::default());
        id
    }

    /// Adds a function written in the current one and walks its inside with `walk`.
    fn nested(&mut self, info: FunctionInfo<'p>, walk: impl FnOnce(&mut Self)) -> FunctionId {
        let id = self.add(info);
        let outer = (self.function, self.unit, self.loops);
        (self.function, self.unit, self.loops) = (id, Unit::Function(id), 0);
        walk(self);
        (self.function, self.unit, self.loops) = outer;
        id
    }

    fn uses(&mut self) -> &mut Uses<'p> {
        match self.unit {
            Unit::Function(id) => &mut self.model.uses[id],
            Unit::Binding(symbol) => self.model.binding_uses.entry(symbol).or_default(),
        }
    }

    /// The bindings that hold one function or one class for ever stand for it.
    fn bind_literals(&mut self) {
        let mut made = Vec::new();
        for (symbol, literal) in std::mem::take(&mut self.literals) {
            if self.model.assigned.contains(&symbol) {
                continue;
            }
            match literal {
                Literal::Function(id) => drop(self.model.by_symbol.insert(symbol, id)),
                Literal::Class(id) => drop(self.model.class_symbols.insert(symbol, id)),
                Literal::Instance(class) => made.push((symbol, class)),
                Literal::Object(file, literal) => drop(self.model.objects.insert(symbol, (file, literal))),
            }
        }
        // A class may be declared after what makes its objects.
        for (symbol, class) in made {
            if let Some(class) = self.model.class_symbols.get(&class) {
                self.model.made.insert(symbol, *class);
            }
        }
    }

    fn describe(&self, span: Span, name: String, kind: FunctionKind) -> FunctionInfo<'p> {
        FunctionInfo {
            node: Node::new(self.file, span),
            name,
            kind,
            parent: Some(self.function),
            class: None,
            is_static: false,
            is_async: false,
            is_generator: false,
            params: Vec::new(),
            body: Body::Block(&[]),
            type_params: Vec::new(),
            size: 0,
        }
    }

    /// Adds `f` and walks it; none when it has no body.
    fn function_node(
        &mut self,
        f: &'p Function,
        name: String,
        kind: FunctionKind,
        class: Option<(ClassId, bool)>,
    ) -> Option<FunctionId> {
        f.decorators.iter().for_each(|d| self.expr(&d.expr));
        let body = f.body.as_ref()?;
        let info = FunctionInfo {
            class: class.map(|(id, _)| id),
            is_static: class.is_some_and(|(_, is_static)| is_static),
            is_async: f.is_async,
            is_generator: f.is_generator,
            params: f.params.iter().map(|p| Param::Pattern(&p.pat)).collect(),
            body: Body::Block(&body.stmts),
            type_params: type_param_names(f.type_params.as_deref()),
            ..self.describe(f.span, name, kind)
        };
        Some(self.nested(info, |c| {
            f.params.iter().for_each(|p| c.pat(&p.pat));
            body.stmts.iter().for_each(|s| c.stmt(s));
        }))
    }

    fn arrow(&mut self, arrow: &'p ArrowExpr, name: String) -> FunctionId {
        let body = match arrow.body.as_ref() {
            ArrowFunctionBody::FunctionBody(block) => Body::Block(&block.stmts),
            ArrowFunctionBody::Expr(expr) => Body::Expr(expr),
        };
        let info = FunctionInfo {
            is_async: arrow.is_async,
            params: arrow.params.iter().map(Param::Pattern).collect(),
            body,
            type_params: type_param_names(arrow.type_params.as_deref()),
            ..self.describe(arrow.span, name, FunctionKind::Arrow)
        };
        self.nested(info, |c| {
            arrow.params.iter().for_each(|p| c.pat(p));
            match body {
                Body::Expr(expr) => c.expr(expr),
                Body::Block(stmts) => stmts.iter().for_each(|s| c.stmt(s)),
                Body::Module(_) | Body::Class(_) => {}
            }
        })
    }

    /// A function or a class written as a value, called `name` by what holds it; whether `expr` is one.
    fn literal(&mut self, expr: &'p Expr, name: &str) -> Option<Literal<'p>> {
        match peel(expr) {
            Expr::Arrow(arrow) => {
                let id = self.arrow(arrow, name.to_owned());
                self.uses().functions.push(id);
                Some(Literal::Function(id))
            }
            Expr::Fn(f) => {
                let own = f.ident.as_ref();
                let id = self.function_node(
                    &f.function,
                    own.map_or(name.to_owned(), |i| i.sym.to_string()),
                    FunctionKind::Function,
                    None,
                )?;
                if let Some(symbol) = own.and_then(|i| self.model.declared(self.file, i)) {
                    self.model.by_symbol.insert(symbol, id);
                    self.model.owners.insert(symbol, self.function);
                }
                self.uses().functions.push(id);
                Some(Literal::Function(id))
            }
            Expr::Class(c) => {
                let id = self.class_node(&c.class, c.ident.as_ref(), name)?;
                Some(Literal::Class(id))
            }
            _ => None,
        }
    }

    fn name(&mut self, ident: &'p Ident, how: NameUse) {
        let Some(symbol) = self.model.symbol(self.file, ident) else { return };
        if how == NameUse::Written {
            self.model.assigned.insert(symbol);
        }
        // The object of a member may be a function too: `f.bind(…)`.
        if matches!(how, NameUse::Value | NameUse::Object) {
            self.uses().values.push((symbol, ident.span));
        }
        self.uses().names.push((symbol, how));
    }

    /// Records that `to` gets the value of `from`, if that is a name.
    fn copy(&mut self, from: &'p Expr, to: &'p Ident) {
        let Expr::Ident(from) = peel(from) else { return };
        let to = self.model.declared(self.file, to).or_else(|| self.model.symbol(self.file, to));
        let copy = self.model.symbol(self.file, from).zip(to);
        self.uses().copies.extend(copy);
    }

    /// Records that `ident` declares a binding here, or that a pattern assigns to it.
    fn binding(&mut self, ident: &'p Ident) {
        match self.model.declared(self.file, ident) {
            Some(symbol) => drop(self.model.owners.insert(symbol, self.function)),
            None => self.name(ident, NameUse::Written),
        }
    }

    fn pattern_names(&mut self, pattern: &'p ObjectPat, node: Node) {
        for prop in &pattern.props {
            let names = match prop {
                ObjectPatProp::Assign(assign) => {
                    self.binding(&assign.key.id);
                    vec![assign.key.id.sym.to_string()]
                }
                ObjectPatProp::KeyValue(kv) => pattern_names(&self.model, self.file, &kv.key),
                ObjectPatProp::Rest(_) => Vec::new(),
            };
            for name in names {
                let read = MemberUse {
                    node,
                    name,
                    receiver: None,
                    binding: None,
                    kind: MemberUseKind::Read,
                    on_super: false,
                    on_instance: false,
                    on_this: false,
                    export: None,
                };
                self.uses().members.push(read);
            }
        }
    }

    fn member(&mut self, member: &'p MemberExpr, kind: MemberUseKind) {
        let node = Node::new(self.file, member.span);
        let receiver = self.model.program.type_of(self.file, &member.obj);
        let namespace = match self.model.named(self.file, &member.obj) {
            Some(Named::Namespace(module)) => Some(module),
            _ => None,
        };
        let is_this = matches!(peel(&member.obj), Expr::This(_));
        let on_instance =
            is_this && receiver.is_some_and(|ty| self.model.program.classes.iter().any(|c| c.instance == ty));
        let binding = match peel(&member.obj) {
            Expr::Ident(ident) => self.model.symbol(self.file, ident),
            _ => None,
        };
        let names = self.model.member_names(self.file, &member.prop);
        if kind == MemberUseKind::Written && names.is_empty() && !self.is_element(member, receiver) {
            self.uses().writes_any = true;
        }
        for name in names {
            let export = namespace.and_then(|module| self.model.export(module, &name));
            if let Some(symbol) = export.filter(|_| kind == MemberUseKind::Read) {
                self.exported_value(symbol, member.span);
            }
            let on_this = is_this;
            let used = MemberUse { node, name, receiver, binding, kind, on_super: false, on_instance, on_this, export };
            self.uses().members.push(used);
        }
        match peel(&member.obj) {
            Expr::Ident(ident) => self.name(ident, NameUse::Object),
            _ => self.expr(&member.obj),
        }
        if let rtc_swc::ast::MemberProp::Computed(computed) = &member.prop {
            self.expr(&computed.expr);
        }
    }

    /// Records that `shapes.Circle`, at `span`, reads what a module exports as a value, as its name does.
    fn exported_value(&mut self, symbol: SymbolId, span: Span) {
        self.uses().values.push((symbol, span));
        self.uses().names.push((symbol, NameUse::Value));
    }

    /// Whether `member`, read from a value of the type `receiver`, is an element at a position.
    fn is_element(&self, member: &MemberExpr, receiver: Option<TypeId>) -> bool {
        let types = &self.model.program.types;
        let is_list = |ty| matches!(types.get(ty), Type::Array { .. } | Type::Tuple { .. });
        let is_number = |ty| matches!(types.get(ty), Type::Number | Type::Native(_) | Type::NumberLiteral(_));
        let rtc_swc::ast::MemberProp::Computed(computed) = &member.prop else { return false };
        let key = self.model.program.type_of(self.file, &computed.expr);
        receiver.is_some_and(is_list) || key.is_some_and(is_number)
    }

    fn callee(&mut self, callee: &'p Expr) {
        match peel(callee) {
            Expr::Ident(ident) => self.name(ident, NameUse::Called),
            Expr::Member(member) => {
                self.size(1);
                self.member(member, MemberUseKind::Called);
            }
            Expr::OptChain(chain) => match chain.base.as_ref() {
                OptChainBase::Member(member) => self.member(member, MemberUseKind::Called),
                OptChainBase::Call(_) => self.expr(callee),
            },
            Expr::SuperProp(property) => self.super_member(property, MemberUseKind::Called),
            _ => self.expr(callee),
        }
    }

    fn super_member(&mut self, property: &'p rtc_swc::ast::SuperPropExpr, kind: MemberUseKind) {
        self.uses().uses_this = true;
        let node = Node::new(self.file, property.span);
        // `super` is the instance of the class the function is a member of, itself or through the arrows around it.
        let functions = &self.model.functions;
        let around = std::iter::successors(Some(self.function), |f| functions[*f].parent);
        let class = around.into_iter().find_map(|f| functions[f].class);
        let receiver = class.map(|c| self.model.program.classes[c].instance);
        if let Some(name) = self.model.super_name(self.file, &property.prop) {
            self.uses().members.push(MemberUse {
                node,
                name,
                receiver,
                binding: None,
                kind,
                on_super: true,
                on_instance: true,
                on_this: true,
                export: None,
            });
        }
    }

    fn call(&mut self, span: Span, form: CallForm<'p>) {
        let site = CallSite { node: Node::new(self.file, span), form, loops: self.loops };
        self.uses().calls.push(site);
        for kind in self.model.program.kinds_at(self.file, span) {
            self.uses().names.extend(kind.symbol.map(|symbol| (symbol, NameUse::Called)));
        }
        if let Some(callee) = site.callee() {
            self.callee(callee);
        }
        site.arguments().into_iter().for_each(|a| self.expr(a));
    }

    fn size(&mut self, instructions: u32) {
        self.model.functions[self.function].size += instructions;
    }

    fn object(&mut self, expr: &'p Expr, object: &'p ObjectLit) {
        let file = self.file;
        self.uses().objects.push((file, expr, object));
        for prop in &object.props {
            match prop {
                PropOrSpread::Spread(spread) => self.expr(&spread.expr),
                PropOrSpread::Prop(prop) => self.object_member(prop),
            }
        }
    }

    fn object_member(&mut self, prop: &'p Prop) {
        let (key, function, kind) = match prop {
            Prop::Shorthand(ident) => return self.name(ident, NameUse::Value),
            Prop::Assign(assign) => return self.expr(&assign.value),
            Prop::KeyValue(kv) => {
                self.computed_key(&kv.key);
                let name = key_name(&self.model, self.file, &kv.key).unwrap_or_default();
                self.value(&kv.value, &name);
                return;
            }
            Prop::Method(m) => (&m.key, &m.function, FunctionKind::Method),
            Prop::Getter(g) => (&g.key, &g.function, FunctionKind::Getter),
            Prop::Setter(s) => (&s.key, &s.function, FunctionKind::Setter),
        };
        self.computed_key(key);
        let name = key_name(&self.model, self.file, key).unwrap_or_default();
        if let Some(id) = self.function_node(function, name, kind, None) {
            self.uses().functions.push(id);
        }
    }

    fn computed_key(&mut self, key: &'p PropName) {
        if let PropName::Computed(computed) = key {
            self.expr(&computed.expr);
        }
    }

    /// `expr`, a value held under `name`.
    fn value(&mut self, expr: &'p Expr, name: &str) -> Option<Literal<'p>> {
        if matches!(peel(expr), Expr::Arrow(_) | Expr::Fn(_) | Expr::Class(_)) {
            self.size(1);
            return self.literal(expr, name);
        }
        self.expr(expr);
        None
    }

    fn declarator(&mut self, declarator: &'p VarDeclarator, at_top: bool) {
        self.pat(&declarator.name);
        let Some(init) = declarator.init.as_deref() else { return };
        let Pat::Ident(name) = &declarator.name else { return self.expr(init) };
        let Some(symbol) = self.model.declared(self.file, &name.id) else { return self.expr(init) };
        let outer = self.unit;
        if at_top && outer == Unit::Function(self.model.modules[&self.file]) && is_inert(init) {
            self.model.binding_uses.entry(symbol).or_default();
            self.unit = Unit::Binding(symbol);
        }
        self.copy(init, &name.id);
        let literal = self.value(init, &name.id.sym);
        self.unit = outer;
        if let Expr::New(new) = peel(init)
            && let Expr::Ident(class) = peel(&new.callee)
            && let Some(class) = self.model.symbol(self.file, class)
        {
            self.literals.push((symbol, Literal::Instance(class)));
        }
        if matches!(peel(init), Expr::Object(_)) {
            self.literals.push((symbol, Literal::Object(self.file, peel(init))));
        }
        self.literals.extend(literal.map(|l| (symbol, l)));
    }

    fn function_declaration(&mut self, ident: &'p Ident, f: &'p Function) {
        let name = ident.sym.to_string();
        let own = self.model.declared(self.file, ident);
        let key = (self.function, name.clone());
        if f.body.is_none() {
            self.overloads.entry(key).or_default().extend(own);
            return;
        }
        let symbols: Vec<SymbolId> = own.into_iter().chain(self.overloads.remove(&key).unwrap_or_default()).collect();
        for symbol in &symbols {
            self.model.owners.insert(*symbol, self.function);
        }
        if let Some(id) = self.function_node(f, name, FunctionKind::Function, None) {
            for symbol in symbols {
                self.model.by_symbol.insert(symbol, id);
            }
        }
    }

    /// The class `class`: its constructor, methods and accessors as functions, its statics in the current one.
    /// Without a name of its own it is called `held`, as what holds it.
    fn class_node(&mut self, class: &'p Class, ident: Option<&'p Ident>, held: &str) -> Option<ClassId> {
        let decl = Node::new(self.file, ident.map_or(class.span, |i| i.span));
        let id = self.class_ids.get(&decl).copied()?;
        let name = ident.map_or_else(|| held.to_owned(), |i| i.sym.to_string());
        if let Some(symbol) = ident.and_then(|i| self.model.declared(self.file, i)) {
            self.model.class_symbols.insert(symbol, id);
            self.model.owners.insert(symbol, self.function);
        }
        self.uses().classes.push(id);
        class.decorators.iter().for_each(|d| self.expr(&d.expr));
        match class.super_class.as_deref().map(peel) {
            Some(Expr::Ident(base)) => self.name(base, NameUse::Class),
            Some(base) => self.expr(base),
            None => {}
        }
        let constructor = self.constructor(class, id, &name);
        let methods = one_of_each(class.body.iter().filter_map(|m| self.class_member(m, id)));
        self.model.classes[id] = Some(ClassInfo {
            ast: class,
            name,
            file: self.file,
            parent: self.function,
            base: self.model.program.classes[id].base,
            constructor,
            methods,
            type_params: type_param_names(class.type_params.as_deref()),
            is_local: self.statements > 0 || self.model.functions[self.function].kind != FunctionKind::Module,
        });
        Some(id)
    }

    fn constructor(&mut self, class: &'p Class, id: ClassId, name: &str) -> FunctionId {
        let written = class.body.iter().find_map(|m| match m {
            ClassMember::Constructor(c) if c.body.is_some() => Some(c),
            _ => None,
        });
        let info = FunctionInfo {
            class: Some(id),
            params: written.iter().flat_map(|c| &c.params).map(constructor_param).collect(),
            body: Body::Class(class),
            ..self.describe(class.span, name.to_owned(), FunctionKind::Constructor)
        };
        self.nested(info, |c| {
            for value in class.body.iter().filter_map(instance_initializer) {
                c.size(1);
                c.value(value, "");
            }
            let Some(written) = written else { return };
            for param in &written.params {
                match constructor_param(param) {
                    Param::Pattern(pat) => c.pat(pat),
                    Param::Field(binding) => c.binding(&binding.id),
                    Param::FieldDefault(assign) => {
                        c.pat(&assign.left);
                        c.expr(&assign.right);
                    }
                }
            }
            written.body.iter().flat_map(|b| &b.stmts).for_each(|s| c.stmt(s));
        })
    }

    fn class_member(&mut self, member: &'p ClassMember, class: ClassId) -> Option<MethodInfo> {
        let (name, function, kind, is_static) = match member {
            ClassMember::Method(m) => {
                self.computed_key(&m.key);
                // `close?(): void;` declares what a subclass may have: this class has no such method.
                if m.is_optional && m.function.body.is_none() {
                    return None;
                }
                (key_name(&self.model, self.file, &m.key)?, &m.function, m.kind, m.is_static)
            }
            ClassMember::PrivateMethod(m) => (format!("#{}", m.key.name), &m.function, m.kind, m.is_static),
            other => {
                self.static_part(other);
                return None;
            }
        };
        let kind = match kind {
            MethodKind::Method => FunctionKind::Method,
            MethodKind::Getter => FunctionKind::Getter,
            MethodKind::Setter => FunctionKind::Setter,
        };
        let function = self.function_node(function, name.clone(), kind, Some((class, is_static)));
        Some(MethodInfo { name, function, kind, is_static })
    }

    /// The parts of a member that run when the class is defined.
    fn static_part(&mut self, member: &'p ClassMember) {
        let (decorators, value) = match member {
            ClassMember::ClassProp(p) => {
                self.computed_key(&p.key);
                (&p.decorators, p.value.as_deref().filter(|_| p.is_static))
            }
            ClassMember::PrivateProp(p) => (&p.decorators, p.value.as_deref().filter(|_| p.is_static)),
            ClassMember::AutoAccessor(a) => (&a.decorators, a.value.as_deref().filter(|_| a.is_static)),
            ClassMember::StaticBlock(block) => return block.body.stmts.iter().for_each(|s| self.stmt(s)),
            _ => return,
        };
        for decorator in decorators {
            self.expr(&decorator.expr);
        }
        if let Some(value) = value {
            self.value(value, "");
        }
    }

    fn assignment(&mut self, target: &'p AssignTarget) {
        match target {
            AssignTarget::Simple(SimpleAssignTarget::Ident(name)) => self.name(&name.id, NameUse::Written),
            AssignTarget::Simple(SimpleAssignTarget::Member(member)) => self.member(member, MemberUseKind::Written),
            AssignTarget::Simple(SimpleAssignTarget::SuperProp(p)) => self.super_member(p, MemberUseKind::Written),
            AssignTarget::Simple(SimpleAssignTarget::Paren(e)) => self.written(&e.expr),
            AssignTarget::Simple(SimpleAssignTarget::TsAs(e)) => self.written(&e.expr),
            AssignTarget::Simple(SimpleAssignTarget::TsTypeAssertion(e)) => self.written(&e.expr),
            AssignTarget::Simple(SimpleAssignTarget::TsNonNull(e)) => self.written(&e.expr),
            AssignTarget::Simple(SimpleAssignTarget::TsSatisfies(e)) => self.written(&e.expr),
            AssignTarget::Pat(AssignTargetPat::Array(array)) => {
                array.elems.iter().flatten().for_each(|p| self.pat(p));
            }
            AssignTarget::Pat(AssignTargetPat::Object(object)) => self.object_pattern(object),
            _ => {}
        }
    }

    fn object_pattern(&mut self, object: &'p ObjectPat) {
        self.pattern_names(object, Node::new(self.file, object.span));
        for prop in &object.props {
            match prop {
                ObjectPatProp::KeyValue(kv) => {
                    self.computed_key(&kv.key);
                    self.pat(&kv.value);
                }
                ObjectPatProp::Assign(assign) => assign.value.iter().for_each(|e| self.expr(e)),
                ObjectPatProp::Rest(rest) => {
                    let file = self.file;
                    self.uses().rests.push((file, rest));
                    self.pat(&rest.arg);
                }
            }
        }
    }

    /// Runs `write`, which notes an assignment that reads the old value of the binding.
    fn updating(&mut self, write: impl FnOnce(&mut Self)) {
        let before = self.uses().names.len();
        write(self);
        let names = self.uses().names[before..].iter().filter(|(_, how)| *how == NameUse::Written);
        let updated: Vec<SymbolId> = names.map(|(symbol, _)| *symbol).collect();
        self.model.updated.extend(updated);
    }

    /// An expression written to: a name or a member.
    fn written(&mut self, expr: &'p Expr) {
        match peel(expr) {
            Expr::Ident(ident) => self.name(ident, NameUse::Written),
            Expr::Member(member) => self.member(member, MemberUseKind::Written),
            other => self.expr(other),
        }
    }
}

impl<'p> Visit<'p> for Collector<'p> {
    fn item(&mut self, item: &'p ModuleItem) {
        match item {
            ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => self.top_decl(&export.decl),
            ModuleItem::Stmt(Stmt::Decl(decl)) => self.top_decl(decl),
            ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultExpr(export)) => {
                self.value(&export.expr, "default");
            }
            ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export)) => match &export.decl {
                DefaultDecl::Class(class) => drop(self.class_node(&class.class, class.ident.as_ref(), "default")),
                DefaultDecl::Fn(f) => {
                    if let Some(ident) = &f.ident {
                        self.function_declaration(ident, &f.function);
                    } else {
                        let id = self.function_node(&f.function, "default".to_owned(), FunctionKind::Function, None);
                        self.uses().functions.extend(id);
                    }
                }
                DefaultDecl::TsInterfaceDecl(_) => {}
            },
            _ => walk_item(self, item),
        }
    }

    fn stmt(&mut self, stmt: &'p Stmt) {
        let is_loop =
            matches!(stmt, Stmt::While(_) | Stmt::DoWhile(_) | Stmt::For(_) | Stmt::ForOf(_) | Stmt::ForIn(_));
        if !matches!(stmt, Stmt::Block(_) | Stmt::Expr(_) | Stmt::Decl(_) | Stmt::Empty(_)) {
            self.size(1);
        }
        if is_loop {
            let node = Node::new(self.file, stmt.span());
            self.uses().loops.push(LoopSite { node, stmt });
            self.loops += 1;
        }
        if let Stmt::Expr(stmt) = stmt
            && let Expr::Assign(assign) = peel(&stmt.expr)
            && let AssignTarget::Simple(SimpleAssignTarget::Ident(name)) = &assign.left
            && assign.op == AssignOp::Assign
        {
            self.copy(&assign.right, &name.id);
        }
        self.statements += 1;
        walk_stmt(self, stmt);
        self.statements -= 1;
        self.loops -= u32::from(is_loop);
    }

    fn decl(&mut self, decl: &'p Decl) {
        match decl {
            Decl::Var(var) => self.variables(var, false),
            Decl::Using(using) => using.decls.iter().for_each(|d| self.declarator(d, false)),
            Decl::Fn(f) => self.function_declaration(&f.ident, &f.function),
            Decl::Class(c) => drop(self.class_node(&c.class, Some(&c.ident), "")),
            Decl::TsEnum(e) => {
                self.binding(&e.id);
                walk_decl(self, decl);
            }
            _ => {}
        }
    }

    fn pat(&mut self, pat: &'p Pat) {
        match pat {
            Pat::Ident(name) => self.binding(&name.id),
            Pat::Object(object) => self.object_pattern(object),
            Pat::Expr(expr) => self.written(expr),
            _ => walk_pat(self, pat),
        }
    }

    fn jsx(&mut self, element: &'p JSXElement) {
        self.size(1);
        match &element.opening.name {
            JSXElementName::Ident(name) => {
                self.name(name, NameUse::Called);
                let component = self.model.symbol(self.file, name);
                self.uses().components.extend(component);
            }
            JSXElementName::JSXMemberExpr(member) => {
                let mut object = &member.obj;
                while let JSXObject::JSXMemberExpr(inner) = object {
                    object = &inner.obj;
                }
                if let JSXObject::Ident(name) = object {
                    self.name(name, NameUse::Value);
                }
            }
            JSXElementName::JSXNamespacedName(_) => {}
        }
        walk_jsx(self, element);
    }

    fn ts_type(&mut self, _: &'p TsType) {}

    fn expr(&mut self, expr: &'p Expr) {
        if !matches!(expr, Expr::Ident(_) | Expr::This(_) | Expr::JSXElement(_)) && std::ptr::eq(peel(expr), expr) {
            self.size(1);
        }
        match expr {
            Expr::Ident(ident) => self.name(ident, NameUse::Value),
            Expr::This(_) => self.uses().uses_this = true,
            // The object says its class.
            Expr::MetaProp(meta) if meta.kind == MetaPropKind::NewTarget => self.uses().uses_this = true,
            Expr::Lit(rtc_swc::ast::Lit::Str(text)) => {
                let node = Node::new(self.file, text.span);
                self.uses().strings.push((node, text.value.to_string_lossy().into_owned()));
            }
            Expr::Arrow(_) | Expr::Fn(_) | Expr::Class(_) => drop(self.literal(expr, "")),
            Expr::Object(object) => self.object(expr, object),
            Expr::Member(member) => self.member(member, MemberUseKind::Read),
            Expr::SuperProp(property) => self.super_member(property, MemberUseKind::Read),
            Expr::Call(call) => self.call(call.span, CallForm::Call(call)),
            Expr::New(new) => self.call(new.span, CallForm::New(new)),
            Expr::TaggedTpl(tagged) => self.call(tagged.span, CallForm::Tagged(tagged)),
            Expr::OptChain(chain) => match chain.base.as_ref() {
                OptChainBase::Member(member) => self.member(member, MemberUseKind::Read),
                OptChainBase::Call(call) => self.call(chain.span, CallForm::Optional(call)),
            },
            Expr::Assign(assign) if assign.op != AssignOp::Assign => {
                self.updating(|this| this.assignment(&assign.left));
                self.expr(&assign.right);
            }
            Expr::Assign(assign) => {
                self.assignment(&assign.left);
                self.expr(&assign.right);
            }
            Expr::Update(update) => self.updating(|this| this.written(&update.arg)),
            Expr::Bin(binary) if binary.op == BinaryOp::InstanceOf => {
                self.expr(&binary.left);
                match peel(&binary.right) {
                    Expr::Ident(class) => self.name(class, NameUse::Class),
                    other => self.expr(other),
                }
            }
            _ => walk_expr(self, expr),
        }
    }
}

impl<'p> Collector<'p> {
    fn top_decl(&mut self, decl: &'p Decl) {
        match decl {
            Decl::Var(var) => self.variables(var, true),
            _ => self.decl(decl),
        }
    }

    fn variables(&mut self, var: &'p VarDecl, at_top: bool) {
        var.decls.iter().for_each(|d| self.declarator(d, at_top));
    }
}

/// The parameter of a constructor `param` is.
#[must_use]
pub fn constructor_param(param: &ParamOrTsParamProp) -> Param<'_> {
    match param {
        ParamOrTsParamProp::Param(param) => Param::Pattern(&param.pat),
        ParamOrTsParamProp::TsParamProp(prop) => match &prop.param {
            TsParamPropParam::Ident(binding) => Param::Field(binding),
            TsParamPropParam::Assign(assign) => Param::FieldDefault(assign),
        },
    }
}

/// The initializer of an instance field.
#[must_use]
pub fn instance_initializer(member: &ClassMember) -> Option<&Expr> {
    match member {
        ClassMember::ClassProp(p) if !p.is_static => p.value.as_deref(),
        ClassMember::PrivateProp(p) if !p.is_static => p.value.as_deref(),
        ClassMember::AutoAccessor(a) if !a.is_static => a.value.as_deref(),
        _ => None,
    }
}

/// The name of a parameter that declares a field.
#[must_use]
pub fn field_name<'p>(param: &Param<'p>) -> Option<&'p BindingIdent> {
    match param {
        Param::Field(binding) => Some(binding),
        Param::FieldDefault(AssignPat { left, .. }) => match left.as_ref() {
            Pat::Ident(binding) => Some(binding),
            _ => None,
        },
        Param::Pattern(_) => None,
    }
}

fn type_param_names(decl: Option<&rtc_swc::ast::TsTypeParamDecl>) -> Vec<String> {
    decl.iter().flat_map(|d| &d.params).map(|p| p.name.sym.to_string()).collect()
}

/// Whether evaluating `expr` only makes a value: it runs no code of the program and cannot throw.
fn is_inert(expr: &Expr) -> bool {
    match expr {
        Expr::Lit(_) | Expr::Arrow(_) | Expr::Fn(_) | Expr::Ident(_) => true,
        Expr::Paren(e) => is_inert(&e.expr),
        Expr::TsConstAssertion(e) => is_inert(&e.expr),
        Expr::TsSatisfies(e) => is_inert(&e.expr),
        Expr::Tpl(template) => template.exprs.is_empty(),
        Expr::Unary(unary) => matches!(unary.arg.as_ref(), Expr::Lit(_)),
        Expr::Array(array) => array.elems.iter().flatten().all(|e| e.spread.is_none() && is_inert(&e.expr)),
        Expr::Object(object) => object.props.iter().all(|prop| match prop {
            PropOrSpread::Spread(_) => false,
            PropOrSpread::Prop(prop) => match prop.as_ref() {
                Prop::KeyValue(kv) => !matches!(kv.key, PropName::Computed(_)) && is_inert(&kv.value),
                Prop::Shorthand(_) => true,
                Prop::Method(m) => !matches!(m.key, PropName::Computed(_)),
                Prop::Assign(_) | Prop::Getter(_) | Prop::Setter(_) => false,
            },
        }),
        _ => false,
    }
}

/// The members of a class with one for each name: the implementation of a method with overloads, whose signatures are
/// declarations of the same method.
fn one_of_each(declared: impl Iterator<Item = MethodInfo>) -> Vec<MethodInfo> {
    let mut methods: Vec<MethodInfo> = Vec::new();
    for method in declared {
        let key = (&method.name, method.kind, method.is_static);
        match methods.iter_mut().find(|other| (&other.name, other.kind, other.is_static) == key) {
            Some(other) if other.function.is_none() => other.function = method.function,
            _ => methods.push(method),
        }
    }
    methods
}
