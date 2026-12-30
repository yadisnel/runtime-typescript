//! What the HTTP routes of a project read and answer, from their types (062 FR-005): the calls of the context of the
//! request in a handler, in its middleware and in the functions of the project that they call.

use std::path::Path;

use rtc_analysis::model::{FunctionId, Model, Named, member_name, peel};
use rtc_analysis::uses::CallSite;
use rtc_resolve::router::{Handler, handlers};
use rtc_resolve::rules::Root;
use rtc_swc::ast::{
    Decl, ExportSpecifier, Expr, Lit, ModuleDecl, ModuleExportName, ModuleItem, Pat, Prop, PropName, PropOrSpread,
    Stmt, VarDeclarator,
};
use rtc_swc::common::Spanned as _;
use rtc_types::intern::{Interner, Type, TypeId};
use rtc_types::ir::Program;

use crate::analysis::{Analysis, analyse};
use crate::disk::Disk;
use crate::pool::Threads;
use crate::project::{Project, ProjectError};
use crate::request_data::{function_of, is_of, reached};

/// The folders of the classes of a request and of its errors.
const WEB: [&str; 2] = ["rt:http/", "rt:web/"];
const CONTEXT: &str = "Ctx";
const PARAMS: &str = "params";
const OK: u16 = 200;
const FOUND: u16 = 302;
const NOT_FOUND: u16 = 404;

/// What an answer has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Content {
    /// A value of a type, in JSON.
    Json(TypeId),
    /// A text.
    Text,
    /// A page.
    Html,
    /// The document of an error.
    Problem,
    /// Something that its type does not say.
    Unknown,
}

/// An answer that the code of an operation gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Answer {
    /// Its status; none when only the running program knows it.
    pub status: Option<u16>,
    /// What it has; none when it is empty.
    pub content: Option<Content>,
}

/// A method of a route.
#[derive(Clone, Debug)]
pub struct Operation {
    /// The host whose requests it is for; none for those of any host.
    pub host: Option<String>,
    /// The pattern of its path, such as `/users/:id`.
    pub pattern: String,
    /// The method.
    pub method: &'static str,
    /// The module of the graph that declares the handler.
    pub module: usize,
    /// The first byte of the declaration of the handler there.
    pub start: u32,
    /// The type of its parameters, when it says one.
    pub params: Option<TypeId>,
    /// The types of its query.
    pub queries: Vec<TypeId>,
    /// The types of its body.
    pub bodies: Vec<TypeId>,
    /// What it answers, each answer once, in the order in which the code has them.
    pub answers: Vec<Answer>,
}

/// The routes of a project with its checked program.
#[derive(Debug)]
pub struct Operations {
    /// The project.
    pub analysis: Analysis,
    /// Each method of each route, in the order of the routes.
    pub all: Vec<Operation>,
}

/// Reads the operations of a project.
///
/// # Errors
///
/// When a manifest is wrong.
pub fn operations(project: &Project) -> Result<Operations, ProjectError> {
    let mut analysis = analyse(project, &[], Threads::of(None), &Disk)?;
    read_again(&mut analysis);
    let routes = project.entries(&Disk, &project.context()?).routes;
    let handlers = handlers(&analysis.graph, &routes);
    let model = Model::new(&analysis.checked.program);
    let all = handlers.into_iter().filter_map(|handler| operation(&analysis, &model, handler)).collect();
    Ok(Operations { analysis, all })
}

/// Gives the modules of the project back their syntax trees, which the checker has taken out of the graph.
fn read_again(analysis: &mut Analysis) {
    for checked in &analysis.checked.program.modules {
        let module = analysis.typed.get(checked.file).map(|id| &mut analysis.graph.modules[*id]);
        if let Some(module) = module.filter(|module| module.root == Root::Project) {
            module.program = Some(checked.ast.clone());
        }
    }
}

impl Operations {
    /// The text and the path of the module `module` of the graph.
    #[must_use]
    pub fn module(&self, module: usize) -> (&str, &Path) {
        let source = &self.analysis.sources[module];
        (&source.text, Path::new(&self.analysis.graph.modules[module].path))
    }
}

/// The first byte of the declaration of what the module `module` of the graph exports as `name`, where its comment ends.
#[must_use]
pub fn start_of(analysis: &Analysis, module: usize, name: &str) -> u32 {
    let Some(program) = &analysis.graph.modules[module].program else { return 0 };
    let start = |item: &ModuleItem| item.span().lo.0.saturating_sub(1);
    let own = program.body.iter().find_map(|item| match item {
        ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(named)) => named.specifiers.iter().find_map(|specifier| {
            let ExportSpecifier::Named(one) = specifier else { return None };
            let exported = one.exported.as_ref().unwrap_or(&one.orig);
            (text_of(exported) == name).then(|| text_of(&one.orig))
        }),
        _ => None,
    });
    let name = own.as_deref().unwrap_or(name);
    program.body.iter().find(|item| declares(item, name)).map_or(0, start)
}

fn text_of(name: &ModuleExportName) -> String {
    match name {
        ModuleExportName::Ident(name) => name.sym.to_string(),
        ModuleExportName::Str(name) => name.value.to_string_lossy().into_owned(),
    }
}

fn declares(item: &ModuleItem, name: &str) -> bool {
    let declared = match item {
        ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => &export.decl,
        ModuleItem::Stmt(Stmt::Decl(declared)) => declared,
        _ => return false,
    };
    match declared {
        Decl::Fn(function) => function.ident.sym == *name,
        Decl::Var(var) => var.decls.iter().any(|one| matches!(&one.name, Pat::Ident(ident) if ident.sym == *name)),
        _ => false,
    }
}

/// The function that the module `module` of the graph exports as `name`.
fn exported(analysis: &Analysis, model: &Model<'_>, module: usize, name: &str) -> Option<FunctionId> {
    let file = analysis.typed.iter().position(|typed| *typed == module)?;
    model.function_of(model.export(file, name)?)
}

/// The functions of the middleware that the module `module` of the graph exports by default: that one, or those that
/// the call of `middleware` takes.
fn steps_of(analysis: &Analysis, model: &Model<'_>, module: usize) -> Vec<FunctionId> {
    if let Some(function) = exported(analysis, model, module, "default") {
        return vec![function];
    }
    let file = analysis.typed.iter().position(|typed| *typed == module);
    let Some((file, checked)) = file.and_then(|file| Some((file, model.program.module(file)?))) else {
        return Vec::new();
    };
    let given = checked.ast.body.iter().find_map(|item| match item {
        ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultExpr(export)) => Some(peel(&export.expr)),
        _ => None,
    });
    let made = match given {
        Some(Expr::Ident(name)) => checked.ast.body.iter().find_map(|item| value_of(item, &name.sym)),
        other => other,
    };
    let Some(Expr::Call(call)) = made.map(peel) else { return Vec::new() };
    call.args.iter().filter_map(|argument| function_of(model, file, &argument.expr)).collect()
}

/// What the variable `name` has when `item` declares it.
fn value_of<'a>(item: &'a ModuleItem, name: &str) -> Option<&'a Expr> {
    let declared = match item {
        ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => &export.decl,
        ModuleItem::Stmt(Stmt::Decl(declared)) => declared,
        _ => return None,
    };
    let Decl::Var(var) = declared else { return None };
    let is_it = |one: &&VarDeclarator| matches!(&one.name, Pat::Ident(ident) if ident.sym == *name);
    var.decls.iter().find(is_it)?.init.as_deref()
}

fn operation(analysis: &Analysis, model: &Model<'_>, handler: Handler) -> Option<Operation> {
    let Handler { host, pattern, method, file, module, middleware } = handler;
    let function = exported(analysis, model, file, method)?;
    let around = middleware.iter().flat_map(|module| steps_of(analysis, model, *module));
    let program = model.program;
    let mut types = program.types.clone();
    let mut operation = Operation {
        host,
        pattern,
        method,
        module,
        start: start_of(analysis, module, method),
        params: params_of(model, &mut types, function),
        queries: Vec::new(),
        bodies: Vec::new(),
        answers: Vec::new(),
    };
    for id in reached(model, std::iter::once(function).chain(around).collect()) {
        for call in &model.uses[id].calls {
            Reader { model, types: &mut types, operation: &mut operation }.call(call);
        }
    }
    Some(operation)
}

/// The type of the parameters in the context that a handler takes; none when its type does not name them.
fn params_of(model: &Model<'_>, types: &mut Interner, function: FunctionId) -> Option<TypeId> {
    let symbol = (0..model.program.symbols.len()).find(|symbol| model.function_of(*symbol) == Some(function))?;
    let ty = types.expand(model.program.symbols[symbol].ty);
    let Type::Object { calls, .. } = types.get(ty) else { return None };
    let context = calls.first()?.params.first()?.ty;
    let context = types.expand(context);
    let params = types.declared_properties(context).into_iter().find(|property| property.name == PARAMS)?.ty;
    let params = types.expand(params);
    (!types.declared_properties(params).is_empty()).then_some(params)
}

/// What reads the calls of an operation.
struct Reader<'m, 'p> {
    model: &'m Model<'p>,
    types: &'m mut Interner,
    operation: &'m mut Operation,
}

impl Reader<'_, '_> {
    fn call(&mut self, call: &CallSite<'_>) {
        let file = call.node.file;
        let Some(callee) = call.callee() else { return };
        if call.is_new() {
            return self.made(call, callee);
        }
        let Expr::Member(member) = peel(callee) else { return };
        let Some(name) = member_name(&member.prop) else { return };
        if self.model.program.type_of(file, &member.obj).is_some_and(|object| self.is_context(object)) {
            self.of_context(call, &name);
        }
    }

    /// An error or an answer that a `new` makes.
    fn made(&mut self, call: &CallSite<'_>, callee: &Expr) {
        let file = call.node.file;
        let arguments = call.arguments();
        match self.model.named(file, callee) {
            Some(Named::Class(class)) => {
                let program = self.model.program;
                if ["HttpError", "FnError"].contains(&program.classes[class].name.as_str())
                    && is_of(program, program.classes[class].file, &WEB)
                {
                    let status = arguments.first().and_then(|status| self.status(file, status));
                    self.answer(status, Some(Content::Problem));
                }
                if program.classes[class].name == "Response" && is_of(program, program.classes[class].file, &WEB) {
                    self.response(file, &arguments);
                }
            }
            Some(Named::Native(name)) if name == "Response" => self.response(file, &arguments),
            _ => {}
        }
    }

    fn response(&mut self, file: usize, arguments: &[&Expr]) {
        let is_empty = arguments.first().is_none_or(|body| matches!(peel(body), Expr::Lit(Lit::Null(_))));
        let status = self.status_of(file, arguments.get(1).copied(), OK);
        self.answer(status, (!is_empty).then_some(Content::Unknown));
    }

    /// A call of the member `name` of the context.
    fn of_context(&mut self, call: &CallSite<'_>, name: &str) {
        let file = call.node.file;
        let arguments = call.arguments();
        let given = self.model.program.type_arguments_at(file, call.span());
        let given =
            given.and_then(|given| given.arguments.first().copied()).filter(|ty| !self.types.mentions_param(*ty));
        let init = arguments.get(1).copied();
        match name {
            "query" => add(&mut self.operation.queries, given),
            "body" => add(&mut self.operation.bodies, given),
            "json" => {
                let status = self.status_of(file, init, OK);
                self.answer(status, Some(given.map_or(Content::Unknown, Content::Json)));
            }
            "text" | "html" => {
                let status = self.status_of(file, init, OK);
                self.answer(status, Some(if name == "text" { Content::Text } else { Content::Html }));
            }
            "stream" => {
                let status = self.status_of(file, init, OK);
                self.answer(status, Some(Content::Unknown));
            }
            "file" => self.answer(Some(OK), Some(Content::Unknown)),
            "notFound" => self.answer(Some(NOT_FOUND), Some(Content::Text)),
            "redirect" => {
                let status = init.map_or(Some(FOUND), |status| self.status(file, status));
                self.answer(status, None);
            }
            "status" => {
                let status = arguments.first().and_then(|status| self.status(file, status));
                self.answer(status, init.map(|_| Content::Text));
            }
            _ => {}
        }
    }

    fn answer(&mut self, status: Option<u16>, content: Option<Content>) {
        add(&mut self.operation.answers, Some(Answer { status, content }));
    }

    fn is_context(&mut self, object: TypeId) -> bool {
        let program = self.model.program;
        let object = self.types.expand(object);
        let class = self.types.class_place(object).map(|class| &program.classes[class]);
        class.is_some_and(|class| class.name == CONTEXT && is_of(program, class.file, &WEB))
    }

    /// The status in the options `init` of an answer; `usual` when they have none.
    fn status_of(&self, file: usize, init: Option<&Expr>, usual: u16) -> Option<u16> {
        let Some(init) = init else { return Some(usual) };
        let Expr::Object(object) = peel(init) else { return None };
        for prop in &object.props {
            match prop {
                PropOrSpread::Spread(_) => return None,
                PropOrSpread::Prop(prop) => match &**prop {
                    Prop::KeyValue(held) if is_status(&held.key) => return self.status(file, &held.value),
                    // The name of a variable.
                    Prop::Shorthand(name) if name.sym == *"status" => return None,
                    _ => {}
                },
            }
        }
        Some(usual)
    }

    /// The status that an expression always is.
    fn status(&self, file: usize, expr: &Expr) -> Option<u16> {
        let number = match peel(expr) {
            Expr::Lit(Lit::Num(number)) => number.value,
            other => {
                let program: &Program = self.model.program;
                match program.types.get(program.type_of(file, other)?) {
                    Type::NumberLiteral(bits) => f64::from_bits(*bits),
                    _ => return None,
                }
            }
        };
        (100..600).find(|status| f64::from(*status).to_bits() == number.to_bits())
    }
}

fn is_status(key: &PropName) -> bool {
    matches!(key, PropName::Ident(name) if name.sym == *"status")
}

/// Adds what a list does not have.
fn add<T: PartialEq>(list: &mut Vec<T>, one: Option<T>) {
    list.extend(one.filter(|one| !list.contains(one)));
}
