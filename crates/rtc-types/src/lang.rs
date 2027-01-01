//! The members of the language core that `std/lang/` has in TypeScript. Their modules join a program that
//! may use one of them, and when it has no errors each call of a member becomes a call of the member's function, with
//! the receiver as its first argument: what reads the program after the checker finds nothing but declared functions.

use std::collections::{BTreeSet, HashMap};
use std::ops::Range;

use rtc_swc::ast::{
    CallExpr, Callee, Decl, Expr, ExprOrSpread, Function, Ident, IdentName, Lit, MemberExpr, MemberProp, Module,
    ModuleDecl, ModuleItem, NewExpr, Number, OptChainBase, OptChainExpr, Pat, Prop, PropOrSpread, ReturnStmt, Stmt,
    TaggedTpl, Tpl, TplElement, TsEntityName, TsType,
};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::walk_mut::change_expressions;

use crate::File;
use crate::array_lengths::{filled, may_be_length};
use crate::comments;
use crate::intern::{Interner, Signature, Type, TypeId, well_known};
use crate::ir::{Program, SymbolId};
use crate::lang_classes::{Classes, is_of_intl, name_in_intl};
use crate::lang_constants::constants;
use crate::lang_generators::{self, GENERATOR};
use crate::lang_iterables::{self, ITERABLE};
use crate::lang_receivers::{elements_of_arrays, receiver};
use crate::lang_regexps;
use crate::lang_thenables;
use crate::lists::Lists;
use crate::web_standards;

/// The folder of the modules, which no file of a project can be in.
const FOLDER: &str = "rt:lang/";

/// The folder of the modules of the web standards.
const WEB: &str = "rt:web/";

/// The global whose members are the names of the global scope.
pub(crate) const GLOBAL: &str = "globalThis";

/// The namespace whose classes and functions one of the modules has.
pub(crate) const INTL: &str = "Intl";

/// The name and the text of each module, and the global whose members it has.
const MODULES: [(&str, &str, Option<&str>); 31] = [
    ("rt:lang/array.ts", include_str!("../../../std/lang/array.ts"), Some("Array")),
    ("rt:lang/array_async.ts", include_str!("../../../std/lang/array_async.ts"), Some("Array")),
    ("rt:lang/string.ts", include_str!("../../../std/lang/string.ts"), Some("String")),
    ("rt:lang/string_patterns.ts", include_str!("../../../std/lang/string_patterns.ts"), Some("String")),
    ("rt:lang/math.ts", include_str!("../../../std/lang/math.ts"), Some("Math")),
    ("rt:lang/number.ts", include_str!("../../../std/lang/number.ts"), Some("Number")),
    ("rt:lang/bigint.ts", include_str!("../../../std/lang/bigint.ts"), Some("BigInt")),
    ("rt:lang/symbol.ts", include_str!("../../../std/lang/symbol.ts"), Some("Symbol")),
    ("rt:lang/symbol_registry.ts", include_str!("../../../std/lang/symbol_registry.ts"), Some("Symbol")),
    ("rt:lang/boolean.ts", include_str!("../../../std/lang/boolean.ts"), Some("Boolean")),
    ("rt:lang/object.ts", include_str!("../../../std/lang/object.ts"), Some("Object")),
    ("rt:lang/promise.ts", include_str!("../../../std/lang/promise.ts"), Some("Promise")),
    ("rt:lang/iterator.ts", include_str!("../../../std/lang/iterator.ts"), Some(ITERABLE)),
    ("rt:lang/generator.ts", include_str!("../../../std/lang/generator.ts"), Some(GENERATOR)),
    ("rt:lang/collections.ts", include_str!("../../../std/lang/collections.ts"), None),
    ("rt:lang/weak.ts", include_str!("../../../std/lang/weak.ts"), None),
    ("rt:lang/array_buffer.ts", include_str!("../../../std/lang/array_buffer.ts"), None),
    ("rt:lang/typed_array.ts", include_str!("../../../std/lang/typed_array.ts"), None),
    ("rt:lang/typed_arrays.ts", include_str!("../../../std/lang/typed_arrays.ts"), None),
    ("rt:lang/data_view.ts", include_str!("../../../std/lang/data_view.ts"), None),
    ("rt:lang/date.ts", include_str!("../../../std/lang/date.ts"), None),
    ("rt:lang/regexp.ts", include_str!("../../../std/lang/regexp.ts"), None),
    ("rt:lang/intl.ts", include_str!("../../../std/lang/intl.ts"), Some(INTL)),
    ("rt:lang/json.ts", include_str!("../../../std/lang/json.ts"), Some("JSON")),
    ("rt:lang/inspect.ts", include_str!("../../../std/lang/inspect.ts"), None),
    ("rt:lang/console_format.ts", include_str!("../../../std/lang/console_format.ts"), None),
    ("rt:lang/console.ts", include_str!("../../../std/lang/console.ts"), Some("console")),
    ("rt:lang/globals.ts", include_str!("../../../std/lang/globals.ts"), Some(GLOBAL)),
    ("rt:lang/apart.ts", include_str!("../../../std/lang/apart.ts"), None),
    ("rt:lang/calls.ts", include_str!("../../../std/lang/calls.ts"), None),
    ("rt:lang/native.ts", include_str!("../../../std/lang/native.ts"), None),
];

/// The type parameter of a function of `std/lang/` that takes the type of the elements of what a call gives.
const MADE: &str = "Made";

/// The one that takes the second type of the pairs a call gives a list of, or the type of its elements when they are no
/// pairs. For a promise of a list, it is the type of the elements of the list.
const HELD: &str = "Held";

/// The one that takes the type of the argument written with it, whatever the declaration of the member infers.
const GIVEN: &str = "Self";

/// The one that takes what the promises of the list given as the first argument are fulfilled with, or its elements that
/// are no promises.
const SETTLED: &str = "Settled";

/// The one that takes the type of the elements that the iterable given as the first argument gives.
const YIELDED: &str = "Yielded";

/// The one that takes what the function given as the last argument returns, whatever the declaration of the member says.
const RETURNED: &str = "Returned";

/// The name of the member that `new` calls.
const NEW: &str = "new";

/// What ends the name of the function of a member that a program holds as a value. A call of the member has one function for
/// each number of arguments, and that of a value does not say how many it gives.
pub(crate) const FOR_VALUES: &str = "$value";

/// The classes whose objects wrap a value: `new String(value)` is `String(value)` (JD-138).
const WRAPPERS: [&str; 3] = ["Boolean", "Number", "String"];

/// The member that `Array.from` calls for something with a length that is not iterable.
const FROM_LENGTH: &str = "fromLength";
const FROM_ASYNC_LENGTH: &str = "fromAsyncLength";
/// The function that `new Array(n).fill(value)` calls.
const FILLED: &str = "filled";

/// The globals that are numbers, whose members are those of any number.
const NUMBERS: [&str; 2] = ["Infinity", "NaN"];

/// The parameter of a function of `std/lang/` that takes the receiver of its member.
const RECEIVER: &str = "self";

/// Whether `name` is the name of a module of the language core or of the web standards.
pub(crate) fn is_core(name: &str) -> bool {
    name.starts_with(FOLDER) || name.starts_with(WEB)
}

/// Whether `text` is that of a module of the language core, which has another name when `std/` is itself the project.
pub(crate) fn is_text_of_core(text: &str) -> bool {
    texts().any(|(_, module)| module == text)
}

/// The name and the text of each module of the language core and of the web standards.
fn texts() -> impl Iterator<Item = (&'static str, &'static str)> {
    MODULES.iter().map(|(name, text, _)| (*name, *text)).chain(web_standards::MODULES)
}

/// The text of the module `name` of the language core, of the web standards, of the application or of the error classes,
/// which a program has without a file.
#[must_use]
pub fn text_of(name: &str) -> &'static str {
    let application = (crate::APPLICATION, crate::application::TEXT);
    let mut texts = texts().chain([application]);
    texts.find(|(module, _)| *module == name).map_or(crate::ERRORS, |(_, text)| text)
}

/// The modules that join a program of `files`: none when it writes no name of a member and has no router. One that the
/// program reaches by its imports, as `rt:http` does with some of the web standards, is already there. The comments of
/// the files count for nothing.
pub(crate) fn modules_for(files: &[File<'_>], has_router: bool) -> Vec<File<'static>> {
    let is_there = |name: &str| files.iter().any(|file| file.name == name);
    let whole: Vec<&str> = files.iter().map(|file| file.text).collect();
    let mut joining = joining(&whole, has_router);
    // Only when a comment may have brought a module does it matter where the comments are.
    if joining != self::joining(&all(files, |file| comments::possible(file.text)), has_router) {
        joining = self::joining(&all(files, comments::of), has_router);
    }
    let modules = texts().filter(|(name, _)| joining.contains(name) && !is_there(name));
    modules.map(|(name, text)| File { name, text }).collect()
}

/// The texts of `files` without what `found` gives of each one.
fn all(files: &[File<'_>], found: impl Fn(&File<'_>) -> Vec<Range<usize>>) -> Vec<String> {
    files.iter().map(|file| comments::without(file.text, &found(file))).collect()
}

/// The names of the modules of the toolchain that a program with these texts may use.
fn joining(files: &[impl AsRef<str>], has_router: bool) -> BTreeSet<&'static str> {
    let has = |is_in: &dyn Fn(&str) -> bool| files.iter().any(|text| is_in(text.as_ref()));
    let web = web_standards::written(|name| has(&|text| is_written(text, name)), has_router);
    let is_used = has(&|text| {
        member_names().iter().any(|name| text.contains(name.as_str()))
            || lang_thenables::is_written(text)
            || lang_iterables::is_written(text)
            || lang_regexps::is_written(text)
            || lang_generators::is_written(text)
    });
    let joins = |name: &str| if name.starts_with(WEB) { web.contains(name) } else { is_used || !web.is_empty() };
    texts().map(|(name, _)| name).filter(|name| joins(name)).collect()
}

/// Whether `text` has the word `name`: it may be in a text, and then the modules join for nothing.
fn is_written(text: &str, name: &str) -> bool {
    let is_part = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$');
    text.match_indices(name)
        .any(|(at, _)| !text[..at].ends_with(is_part) && !text[at + name.len()..].starts_with(is_part))
}

/// `.at`, `.map`…: the members as a program writes them.
fn member_names() -> &'static [String] {
    static NAMES: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| {
        let modules = MODULES.iter().filter(|(.., global)| global.is_some());
        let mut names: Vec<String> = modules
            .flat_map(|(_, text, global)| {
                exported_names(text).map(move |name| match *global {
                    // A program writes the names of the global scope alone.
                    Some(GLOBAL) => name.to_owned(),
                    Some(global) if name == NEW => format!("new {global}"),
                    _ => format!(".{name}"),
                })
            })
            .chain(crate::lang_classes::names().map(str::to_owned))
            .collect();
        names.sort_unstable();
        names.dedup();
        names
    })
}

pub(crate) fn exported_names(text: &'static str) -> impl Iterator<Item = &'static str> {
    let written = text.lines().filter_map(|line| line.strip_prefix("export "));
    let written = written.filter_map(|line| {
        let line = line.strip_prefix("async ").unwrap_or(line);
        // A name that no function can have is given in the export: `export { made as new };`.
        let renamed = line.strip_prefix("{ ").and_then(|names| names.split_once(" as ")).map(|(_, name)| name);
        line.strip_prefix("function ").or_else(|| line.strip_prefix("const ")).or(renamed)
    });
    written.filter_map(|line| line.split(['<', '(', '$', ' ']).next())
}

/// The modules that the imports of the module `importer` lead to, by their specifiers; `places` has the file of each
/// module by its name.
pub(crate) fn imports(importer: &str, places: &HashMap<&str, usize>) -> HashMap<String, usize> {
    let is_web = importer.starts_with(WEB);
    let specifier = |name: &str| match name.strip_prefix(WEB) {
        Some(file) => format!("./{file}"),
        None => name.replacen(FOLDER, if is_web { "../lang/" } else { "./" }, 1),
    };
    // The language core imports none of the web standards.
    let modules = texts().filter(|(name, _)| is_web || !name.starts_with(WEB));
    modules.filter_map(|(name, _)| Some((specifier(name), *places.get(name)?))).collect()
}

/// A member: its function, and what each type parameter takes when a call does not say it.
pub(crate) struct Member {
    symbol: SymbolId,
    pub(crate) ty: TypeId,
    pub(crate) file: usize,
    parameters: Vec<Parameter>,
    /// The native function it only calls, with its own parameters.
    forwards: Option<Native>,
}

/// A function of `std/lang/native.ts`, with how many parameters it has.
pub(crate) struct Native {
    symbol: SymbolId,
    ty: TypeId,
    file: usize,
    parameters: usize,
}

/// A type parameter, with the parameter its default names and the arguments that have it as their type.
pub(crate) struct Parameter {
    name: String,
    default: Option<usize>,
    arguments: Vec<usize>,
}

/// The members of a program's core: those of the values of each global, and those of the global.
#[derive(Default)]
pub(crate) struct Members {
    pub(crate) of_values: HashMap<(&'static str, String), Member>,
    pub(crate) of_global: HashMap<(&'static str, String), Member>,
    constants: HashMap<(&'static str, String), f64>,
}

/// Makes each call of a member of the core a call of its function, in a program without errors, and takes out the
/// modules that nothing imports.
pub(crate) fn link(program: &mut Program) {
    // The class of a global that the program names may be in a module that nothing imports.
    program.join_unused();
    program.modules.iter_mut().for_each(|module| crate::literal_members::after_dots(&mut module.ast));
    let constants = crate::arities::constants(program);
    let mut modules = program.take_modules();
    crate::global_object::change(program, &mut modules);
    crate::global_values::change(program, &mut modules);
    crate::arities::change(program, &mut modules, &constants);
    crate::detached::change(program, &mut modules);
    crate::lazy_imports::change(program, &mut modules);
    crate::jsx_calls::change(program, &mut modules);
    crate::enum_objects::change(program, &mut modules);
    crate::function_properties::change(program, &mut modules);
    lang_regexps::name_lists(program);
    let members = Members::of(program, &modules);
    let classes = Classes::of(program, &mut modules);
    for module in &mut modules {
        let (file, lists) = (module.file, Lists::default());
        let mut calls = Calls { program, members: &members, classes: &classes, file, used: Vec::new(), lists };
        change_expressions(&mut module.ast, &mut |expr| {
            calls.change(expr);
            calls.delegate(expr);
        });
        // What is still a member of a global is a value, not what a call calls.
        change_expressions(&mut module.ast, &mut |expr| calls.change_value(expr));
        calls.instantiate_read(&mut module.ast);
        module.needs(calls.used);
    }
    lang_thenables::join(program, &mut modules);
    lang_generators::join(program, &mut modules);
    program.set_modules(modules);
}

impl Members {
    /// The function that stands for the member `name` of `global` read as a value: the one for values, as `parse$value`,
    /// which takes every argument, or the one of the name when it is not generic.
    fn held(&self, global: &'static str, name: &str) -> Option<&Member> {
        let all = &self.of_global;
        let named = || all.get(&(global, name.to_owned())).filter(|found| found.parameters.is_empty());
        all.get(&(global, format!("{name}{FOR_VALUES}"))).or_else(named)
    }

    fn of(program: &Program, modules: &[crate::ir::ModuleIr]) -> Self {
        let mut out = Self::default();
        for module in modules {
            let global = MODULES.iter().find(|(name, ..)| *name == module.name).and_then(|(.., global)| *global);
            let global = global.or_else(|| web_standards::has_functions(&module.name).then_some(GLOBAL));
            let Some(global) = global else { continue };
            let constants = constants(&module.ast);
            out.constants.extend(constants.into_iter().map(|(name, value)| ((global, name), value)));
            for (name, symbol) in &module.export_symbols {
                let symbol = program.target_of(*symbol);
                let info = &program.symbols[symbol];
                let Some(function) = declared(&module.ast, info.decl) else { continue };
                let member = Member {
                    symbol,
                    ty: info.ty,
                    file: module.file,
                    parameters: parameters(function),
                    forwards: forwarded(program, module.file, function),
                };
                let first = function.params.first().map(|param| &param.pat);
                let of_value = matches!(first, Some(Pat::Ident(first)) if &*first.id.sym == RECEIVER);
                let list = if of_value { &mut out.of_values } else { &mut out.of_global };
                list.insert((global, name.clone()), member);
            }
        }
        out
    }
}

/// The function whose name is at `span`.
fn declared(module: &Module, span: Span) -> Option<&Function> {
    module.body.iter().find_map(|item| match item {
        ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => match &export.decl {
            Decl::Fn(function) if function.ident.span == span => Some(&*function.function),
            _ => None,
        },
        ModuleItem::Stmt(Stmt::Decl(Decl::Fn(function))) if function.ident.span == span => Some(&*function.function),
        _ => None,
    })
}

fn parameters(function: &Function) -> Vec<Parameter> {
    let params = function.type_params.iter().flat_map(|list| &list.params);
    let names: Vec<String> = params.clone().map(|param| param.name.sym.to_string()).collect();
    let position = |ty: &TsType| match ty {
        TsType::TsTypeRef(reference) => match &reference.type_name {
            TsEntityName::Ident(name) => names.iter().position(|n| *n == *name.sym),
            TsEntityName::TsQualifiedName(_) => None,
        },
        _ => None,
    };
    let defaults = params.map(|param| param.default.as_deref().and_then(position));
    let types = function.params.iter().filter_map(|param| match &param.pat {
        Pat::Ident(name) if &*name.id.sym == RECEIVER => None,
        Pat::Ident(name) => Some(name.type_ann.as_deref().and_then(|ann| position(&ann.type_ann))),
        _ => Some(None),
    });
    let types: Vec<Option<usize>> = types.collect();
    let arguments = |of: usize| (0..types.len()).filter(|at| types[*at] == Some(of)).collect();
    let all = names.iter().cloned().zip(defaults).enumerate();
    all.map(|(i, (name, default))| Parameter { name, default, arguments: arguments(i) }).collect()
}

/// The native function that `function` of the module of `file` only calls, with its own parameters in their order.
fn forwarded(program: &Program, file: usize, function: &Function) -> Option<Native> {
    let [Stmt::Return(ReturnStmt { arg: Some(result), .. })] = &*function.body.as_ref()?.stmts else { return None };
    let Expr::Call(CallExpr { callee: Callee::Expr(callee), args, .. }) = &**result else { return None };
    let Expr::Ident(callee) = &**callee else { return None };
    let is_parameter = |(param, arg): (&rtc_swc::ast::Param, &ExprOrSpread)| {
        matches!((&param.pat, &*arg.expr), (Pat::Ident(param), Expr::Ident(arg))
            if param.id.sym == arg.sym && !param.id.optional && arg.sym != *RECEIVER)
    };
    if function.type_params.is_some()
        || args.len() != function.params.len()
        || !function.params.iter().zip(args).all(is_parameter)
    {
        return None;
    }
    let symbol = program.target_of(program.symbol_of(file, callee)?);
    let info = &program.symbols[symbol];
    let native = Native { symbol, ty: info.ty, file: info.file, parameters: args.len() };
    program.declares_natives(info.file).then_some(native)
}

/// The text of a template as it is written, with the end of each line as `\n`.
#[must_use]
pub fn written_text(raw: &str) -> String {
    raw.replace("\r\n", "\n").replace('\r', "\n")
}

/// The template of `tagged` with its texts as they are written, which is what `String.raw` gives.
fn as_written(tagged: &TaggedTpl) -> Tpl {
    let text = |quasi: &TplElement| TplElement { cooked: Some(written_text(&quasi.raw).into()), ..quasi.clone() };
    Tpl { span: tagged.span, exprs: tagged.tpl.exprs.clone(), quasis: tagged.tpl.quasis.iter().map(text).collect() }
}

pub(crate) struct Calls<'p> {
    pub(crate) program: &'p mut Program,
    pub(crate) members: &'p Members,
    pub(crate) classes: &'p Classes,
    pub(crate) file: usize,
    /// The files of the functions called.
    used: Vec<usize>,
    /// Which types take which, as far as a call asked for it.
    pub(crate) lists: Lists,
}

impl Calls<'_> {
    pub(crate) fn change(&mut self, expr: &mut Expr) {
        let given = self.program.type_of(self.file, expr);
        if let Some(change) = self.of_intl(expr, given) {
            *expr = change;
        }
        if let (Expr::Call(call), Some(given)) = (&*expr, given)
            && let Some(onto) = crate::assigned::onto(call, |object| self.global(object) == Some("Object"))
        {
            let own = self.program.type_of(self.file, onto);
            let is_apart = own.is_some_and(|own| crate::assigned::is_apart(&mut self.program.types, own, given));
            *expr = Expr::Object(crate::assigned::literal(call, onto, is_apart));
            self.program.set_type(self.file, expr, given);
        }
        match expr {
            Expr::Call(call) => self.call(call, given),
            Expr::OptChain(chain) => self.chain(chain, given),
            Expr::Lit(Lit::Regex(literal)) => {
                *expr = self.regexp_of(literal);
                if let Some(given) = given {
                    self.program.set_type(self.file, expr, given);
                }
            }
            Expr::TaggedTpl(tagged) if self.is_string_raw(&tagged.tag) => {
                let template = Expr::Tpl(as_written(tagged));
                self.program.set_type(self.file, &template, well_known::STRING);
                *expr = template;
            }
            Expr::New(new) if self.global(&new.callee).is_some_and(|name| WRAPPERS.contains(&name)) => {
                let (callee, args) = (Callee::Expr(new.callee.clone()), new.args.take().unwrap_or_default());
                let mut call = CallExpr { span: new.span, ctxt: new.ctxt, callee, args, type_args: None };
                self.call(&mut call, given);
                *expr = Expr::Call(call);
                if let Some(given) = given {
                    self.program.set_type(self.file, expr, given);
                }
            }
            Expr::New(new) => {
                if let Some(call) = self.construction(new, given) {
                    *expr = Expr::Call(call);
                    if let Some(given) = given {
                        self.program.set_type(self.file, expr, given);
                    }
                } else if let Some(call) = self.classes.of_length(self.program, self.file, new) {
                    *expr = Expr::Call(call);
                    if let Some(given) = given {
                        self.program.set_type(self.file, expr, given);
                    }
                }
            }
            _ => crate::instance_tests::call_has_instance(self.program, self.file, expr),
        }
    }

    /// `Intl.NumberFormat` as the name of the class, and `Intl.NumberFormat()` as `new Intl.NumberFormat()`; none for any
    /// other expression. `given` is its type.
    fn of_intl(&mut self, expr: &Expr, given: Option<TypeId>) -> Option<Expr> {
        let change = match expr {
            Expr::Member(MemberExpr { span, obj, prop: MemberProp::Ident(name) }) if self.global(obj) == Some(INTL) => {
                Expr::Ident(Ident::from((name_in_intl(&name.sym)?.into(), *span)))
            }
            Expr::Call(CallExpr { span, ctxt, callee: Callee::Expr(callee), args, .. })
                if self.global(callee).is_some_and(is_of_intl) =>
            {
                let (callee, args) = (callee.clone(), Some(args.clone()));
                Expr::New(NewExpr { span: *span, ctxt: *ctxt, callee, args, type_args: None })
            }
            _ => return None,
        };
        self.program.set_type(self.file, &change, given?);
        Some(change)
    }

    /// `new Promise(f)` as a call of the function that makes one; none for a class that `std/lang/` does not make.
    fn construction(&mut self, new: &NewExpr, given: Option<TypeId>) -> Option<CallExpr> {
        let global = self.global(&new.callee).and_then(known_global)?;
        let args = new.args.clone().unwrap_or_default();
        if let [only] = args.as_slice()
            && global == "Array"
        {
            // One with a length waits for the `fill` that it is in.
            let ty = self.program.type_of(self.file, &only.expr)?;
            if may_be_length(&mut self.program.types, ty, only.spread.is_some()) {
                return None;
            }
        }
        let members = self.members;
        let found = find(&members.of_global, global, NEW, &args, false)?;
        let name = Ident::from((NEW.into(), new.callee.span()));
        let name = self.name_of(found, name, (&args, Vec::new()), (new.span, given));
        let callee = Callee::Expr(Box::new(Expr::Ident(name)));
        Some(CallExpr { span: new.span, ctxt: new.ctxt, callee, args, type_args: None })
    }

    /// The function that makes the array of `new Array(n).fill(value)`, the call of `callee` with `args`, and its length.
    fn filled(
        &mut self,
        callee: &Expr,
        args: &[ExprOrSpread],
        (span, result): (Span, Option<TypeId>),
    ) -> Option<(Ident, ExprOrSpread)> {
        let (class, new) = filled(callee, args)?;
        let length = new.args.as_deref()?.first()?.clone();
        let ty = self.program.type_of(self.file, &length.expr)?;
        if self.global(class) != Some("Array") || !may_be_length(&mut self.program.types, ty, false) {
            return None;
        }
        let members = self.members;
        let found = members.of_global.get(&("Array", FILLED.to_owned()))?;
        let name = Ident::from((FILLED.into(), span));
        let given: Vec<ExprOrSpread> = [length.clone()].into_iter().chain(args.iter().cloned()).collect();
        Some((self.name_of(found, name, (&given, Vec::new()), (span, result)), length))
    }

    /// Whether `tag` is the function `raw` of the global `String`.
    fn is_string_raw(&self, tag: &Expr) -> bool {
        let Expr::Member(member) = unparenthesized(tag) else { return false };
        self.global(&member.obj) == Some("String")
            && matches!(&member.prop, MemberProp::Ident(name) if *name.sym == *"raw")
    }

    /// Changes a member of a global that is read: a constant, or a function that something else will call.
    fn change_value(&mut self, expr: &mut Expr) {
        match &*expr {
            Expr::Ident(name) => self.read_global(name),
            Expr::Object(object) => {
                for prop in &object.props {
                    if let PropOrSpread::Prop(prop) = prop
                        && let Prop::Shorthand(name) = &**prop
                    {
                        self.read_global(name);
                    }
                }
            }
            _ => {}
        }
        let Expr::Member(member) = &*expr else { return };
        let (Some(global), MemberProp::Ident(name)) = (self.global(&member.obj), &member.prop) else { return };
        let Some(global) = known_global(global) else { return };
        let key = (global, name.sym.to_string());
        if let Some(value) = self.members.constants.get(&key) {
            let literal = Expr::Lit(Lit::Num(Number { span: member.span, value: *value, raw: None }));
            self.program.set_type(self.file, &literal, well_known::NUMBER);
            *expr = literal;
        } else if let Some(found) = self.members.held(global, &name.sym) {
            let ident = Ident::from(name.clone());
            self.program.set_reference(self.file, &ident, (found.symbol, found.ty));
            self.used.push(found.file);
            *expr = Expr::Ident(ident);
        }
    }

    /// Makes `name`, read as a value, the function of the global scope with that name, if it is one that is not generic.
    fn read_global(&mut self, name: &Ident) {
        if self.program.symbol_of(self.file, name).is_some() {
            return;
        }
        let found = self.members.of_global.get(&(GLOBAL, name.sym.to_string()));
        if let Some(found) = found.filter(|found| found.parameters.is_empty()) {
            self.program.set_reference(self.file, name, (found.symbol, found.ty));
            self.used.push(found.file);
            return;
        }
        self.used.extend(self.classes.read(self.program, self.file, name));
    }

    /// Makes the callee of `Object.prototype.hasOwnProperty.call(value, name)` the function of `Object` that asks it.
    fn own_test(&self, call: &mut CallExpr) {
        let Callee::Expr(callee) = &mut call.callee else { return };
        let is_object = |object: &Expr| self.global(object) == Some("Object");
        let Some((method, name)) = crate::class_reads::own_test(callee, is_object) else { return };
        let span = method.span;
        let function = if name == "hasOwnProperty" { "hasOwn" } else { name };
        let named = |name: &str| IdentName { span, sym: name.into() };
        let prop = MemberProp::Ident(named(function));
        let member = MemberExpr { span, obj: Box::new(Expr::Ident(named("Object").into())), prop };
        **callee = Expr::Member(member);
    }

    fn call(&mut self, call: &mut CallExpr, given: Option<TypeId>) {
        self.regexp_call(call);
        crate::bound_callbacks::bind(self.program, self.file, call);
        let is_plain = call.args.iter().all(|arg| arg.spread.is_none());
        if let Callee::Expr(callee) = &mut call.callee {
            self.classes.choose_from(self.program, self.file, (callee, &call.args));
            self.choose_method(callee, is_plain.then_some(call.args.len()), (call.span, given));
        }
        self.own_test(call);
        let Callee::Expr(callee) = &call.callee else { return };
        if let Some((name, length)) = self.filled(callee, &call.args, (call.span, given)) {
            call.args.insert(0, length);
            call.callee = Callee::Expr(Box::new(Expr::Ident(name)));
            return;
        }
        let found = match unparenthesized(callee) {
            Expr::Member(member) => self.member(member, &call.args, (call.span, given)),
            Expr::Ident(name) if self.program.symbol_of(self.file, name).is_none() => {
                let members = self.members;
                let found = find(&members.of_global, GLOBAL, &name.sym, &call.args, false);
                found.map(|found| {
                    (self.name_of(found, name.clone(), (&call.args, Vec::new()), (call.span, given)), None)
                })
            }
            _ => None,
        };
        if let Some((name, receiver)) = found {
            call.args.splice(0..0, receiver);
            call.callee = Callee::Expr(Box::new(Expr::Ident(name)));
        } else if let Expr::Member(member) = unparenthesized(callee) {
            self.classes.call(self.program, self.file, (member, call.span));
        }
        if let Callee::Expr(callee) = &call.callee {
            self.instantiate_values(callee, &mut call.args, call.span);
        }
    }

    /// Makes `callee`, a method that the library declares with many signatures or without the rest parameter it has,
    /// the one that the class of `std/lang/` has for `count` arguments, in the call at `span` that gives a `result`.
    fn choose_method(&mut self, callee: &mut Expr, count: Option<usize>, (span, result): (Span, Option<TypeId>)) {
        let Some(ty) = self.program.type_of(self.file, callee) else { return };
        let ty = self.program.types.without_undefined(ty);
        let member = match callee {
            Expr::Member(member) => member,
            Expr::OptChain(OptChainExpr { base, .. }) => match &mut **base {
                OptChainBase::Member(member) => member,
                OptChainBase::Call(_) => return,
            },
            _ => return,
        };
        let MemberProp::Ident(name) = &mut member.prop else { return };
        let Type::Object { calls, .. } = self.program.types.get(ty) else { return };
        let is_many = calls.len() > 1;
        let of_class = self.classes.statics_of(self.program, self.file, &member.obj);
        let properties = if of_class.is_some() {
            of_class
        } else {
            let object = self.program.type_of(self.file, &member.obj);
            // What is missing goes to the end of a `?.`.
            let present = object.map(|object| crate::lang_receivers::present(&self.program.types, object));
            let object = present.map(|members| self.program.types.union(&members));
            object.and_then(|object| self.program.types.object_properties(object))
        };
        let Some(properties) = properties else { return };
        let exact = count.map(|count| format!("{}${count}", name.sym));
        let named = |name: &str| properties.iter().find(|property| property.name == name);
        let Some(method) = exact.and_then(|exact| named(&exact)).or_else(|| named(&name.sym)) else { return };
        let (ty, chosen) = (method.ty, method.name.clone());
        let has_rest = self.signature(ty).is_some_and(|signature| signature.params.iter().any(|param| param.rest));
        if !is_many && !has_rest {
            return;
        }
        name.sym = chosen.as_str().into();
        self.program.set_type(self.file, callee, ty);
        let (Some(result), Some(signature)) = (result, self.signature(ty)) else { return };
        let arguments = signature.type_params.iter().map(|param| self.taken_by(*param, signature.ret, result));
        if let Some(arguments) = arguments.collect::<Option<Vec<TypeId>>>().filter(|all| !all.is_empty()) {
            self.program.set_arguments(self.file, span, arguments);
        }
    }

    /// What the type parameter `param` of a method that returns a `declared` takes in a call that gives a `result`.
    fn taken_by(&mut self, param: u32, declared: TypeId, result: TypeId) -> Option<TypeId> {
        let types = &mut self.program.types;
        let is_it = |types: &Interner, ty: TypeId| matches!(types.get(ty), Type::Param(of) if *of == param);
        if is_it(types, declared) {
            return Some(result);
        }
        match (types.get(declared).clone(), types.get(result).clone()) {
            (Type::Instance { args, .. }, Type::Instance { args: given, .. }) => {
                let at = args.iter().position(|arg| is_it(types, *arg))?;
                given.get(at).copied()
            }
            (Type::Union(members), _) if members.iter().any(|member| is_it(types, *member)) => {
                Some(types.without_undefined(result))
            }
            _ => None,
        }
    }

    /// Gives the generic members among `args`, those of the call of `callee` at `span`, the type arguments that its
    /// parameters ask for: `xs.map(String)` over numbers takes the `String` of a number.
    fn instantiate_values(&mut self, callee: &Expr, args: &mut [ExprOrSpread], span: Span) {
        let is_named =
            |arg: &ExprOrSpread| arg.spread.is_none() && matches!(&*arg.expr, Expr::Ident(_) | Expr::Member(_));
        if !args.iter().any(is_named) {
            return;
        }
        let Some(ty) = self.program.type_of(self.file, callee) else { return };
        let Some(signature) = self.signature(ty) else { return };
        let given = self.program.type_arguments_at(self.file, span).map(|given| given.arguments.clone());
        let given: Vec<(u32, TypeId)> = signature.type_params.iter().copied().zip(given.unwrap_or_default()).collect();
        for (arg, param) in args.iter_mut().zip(&signature.params) {
            if arg.spread.is_some() || param.rest {
                break;
            }
            let (global, name) = match &*arg.expr {
                // The checker did it for the functions of the program.
                Expr::Ident(name) if self.program.symbol_of(self.file, name).is_none() => (GLOBAL, name.clone()),
                Expr::Member(MemberExpr { obj, prop: MemberProp::Ident(name), .. }) => {
                    let Some(global) = self.global(obj).and_then(known_global) else { continue };
                    (global, Ident::from(name.clone()))
                }
                _ => continue,
            };
            let expected = self.program.types.substitute(param.ty, &given);
            let expected = crate::lang_receivers::present(&self.program.types, expected);
            let expected = self.program.types.union(&expected);
            // One that takes the type of the function itself, as `id(Boolean)`, asks for no type arguments.
            let Some(expected) = self.signature(expected).filter(|asked| asked.type_params.is_empty()) else {
                continue;
            };
            if self.instantiate_value((global, &name), &expected).is_some() {
                *arg.expr = Expr::Ident(name);
            }
        }
    }

    /// Gives `name`, when it is a generic member of `global`, the type arguments with which it takes the parameters of
    /// `expected`. None when it is not one.
    pub(crate) fn instantiate_value(
        &mut self,
        (global, name): (&'static str, &Ident),
        expected: &Signature,
    ) -> Option<()> {
        let found = self.members.of_global.get(&(global, name.sym.to_string()))?;
        let (symbol, ty, file) = (found.symbol, found.ty, found.file);
        let signature = self.signature(ty).filter(|signature| !signature.type_params.is_empty())?;
        if expected.params.len() > signature.params.len()
            && let Some(whole) = self.members.of_global.get(&(global, format!("{}{FOR_VALUES}", name.sym)))
        {
            self.used.push(whole.file);
            self.program.set_reference(self.file, name, (whole.symbol, whole.ty));
            return Some(());
        }
        let arguments = signature.type_params.iter().map(|param| {
            let is_its = |ty: TypeId| matches!(self.program.types.get(ty), Type::Param(of) if of == param);
            let at = signature.params.iter().position(|own| is_its(own.ty))?;
            Some(expected.params.get(at).filter(|given| !given.rest)?.ty)
        });
        let arguments = arguments.collect::<Option<Vec<TypeId>>>()?;
        let map: Vec<(u32, TypeId)> = signature.type_params.iter().copied().zip(arguments.iter().copied()).collect();
        let concrete = Signature { type_params: Vec::new(), predicate: None, ..signature };
        let concrete = self.program.types.substitute_signature(&concrete, &map);
        let ty = self.program.types.intern(Type::Object { properties: Vec::new(), calls: vec![concrete] });
        self.used.push(file);
        self.program.set_reference(self.file, name, (symbol, ty));
        self.program.set_value_arguments(self.file, name, arguments);
        Some(())
    }

    /// The signature of a value of type `ty` that has only one.
    pub(crate) fn signature(&mut self, ty: TypeId) -> Option<Signature> {
        let ty = self.program.types.expand(ty);
        let ty = self.program.types.without_undefined(ty);
        match self.program.types.get(ty) {
            Type::Object { calls, .. } if calls.len() == 1 => calls.first().cloned(),
            _ => None,
        }
    }

    /// `a?.m(b)` keeps its `?.` in a call of the function whose first argument is what may be missing.
    fn chain(&mut self, chain: &mut OptChainExpr, given: Option<TypeId>) {
        let OptChainBase::Call(call) = &mut *chain.base else { return };
        let is_plain = call.args.iter().all(|arg| arg.spread.is_none());
        let result = given.map(|given| self.program.types.without_undefined(given));
        self.choose_method(&mut call.callee, is_plain.then_some(call.args.len()), (call.span, result));
        // `a.m?.(b)` on a member that is always there is `a.m(b)`.
        let (member, optional) = match unparenthesized(&call.callee) {
            Expr::Member(member) => (member, false),
            Expr::OptChain(OptChainExpr { base, optional, .. }) => match &**base {
                OptChainBase::Member(member) => (member, *optional),
                OptChainBase::Call(_) => return,
            },
            _ => return,
        };
        let Some((name, receiver)) = self.member(member, &call.args, (call.span, given)) else {
            return self.classes.call(self.program, self.file, (member, call.span));
        };
        call.args.splice(0..0, receiver);
        *call.callee = Expr::Ident(name);
        self.instantiate_values(&call.callee, &mut call.args, call.span);
        chain.optional = optional;
    }

    /// The name of the function that the call at `span` of `member` with `args`, which gives a `result`, calls, and its
    /// receiver when it takes one.
    fn member(
        &mut self,
        member: &MemberExpr,
        args: &[ExprOrSpread],
        (span, result): (Span, Option<TypeId>),
    ) -> Option<(Ident, Option<ExprOrSpread>)> {
        let MemberProp::Ident(name) = &member.prop else { return self.iterator_call(member, args, (span, result)) };
        let members = self.members;
        let takes_function = self.ends_in_function(args);
        let holder = self.global(&member.obj).filter(|name| !NUMBERS.contains(name));
        let (group, global, elements) = if let Some(global) = holder {
            (&members.of_global, global, None)
        } else {
            let object = self.program.type_of(self.file, &member.obj)?;
            let object = self.program.stored_texts(object);
            let Some((global, elements)) = receiver(&mut self.program.types, object) else {
                self.note_kinds((&member.obj, &name.sym), args, (span, result));
                return None;
            };
            let arrays = elements_of_arrays(&mut self.program.types, object);
            self.program.set_receivers(self.file, span, arrays);
            (&members.of_values, global, Some(elements))
        };
        let written = self.for_length_alone((global, &name.sym), args).unwrap_or(&name.sym);
        let long = if global == "Number" && elements.is_some() { self.of_long(&member.obj, written) } else { None };
        let written = long.map_or(written, |(name, _)| name);
        let of_iterable = if global == "Promise" { self.for_iterable((group, global, written), args) } else { None };
        let of_pattern = if global == "String" { self.with_pattern(written, args) } else { None };
        let of_pattern = of_pattern.and_then(|name| find(group, global, &name, args, takes_function));
        let found = of_iterable.or(of_pattern).or_else(|| find(group, global, written, args, takes_function))?;
        let object = elements.is_some().then(|| ExprOrSpread { spread: None, expr: member.obj.clone() });
        let elements = match long {
            Some((_, integer)) => vec![integer],
            None => self.elements_given(elements.unwrap_or_default(), result),
        };
        Some((self.name_of(found, Ident::from(name.clone()), (args, elements), (span, result)), object))
    }

    /// The function for `name` over `value` when it is an integer of 64 bits, and the type of the integer.
    fn of_long(&mut self, value: &Expr, name: &str) -> Option<(&'static str, TypeId)> {
        let ty = self.program.type_of(self.file, value)?;
        crate::lang_receivers::of_long(&mut self.program.types, ty, name)
    }

    /// Whether the last of `args` is a function.
    fn ends_in_function(&mut self, args: &[ExprOrSpread]) -> bool {
        let last = args.last().and_then(|arg| self.program.type_of(self.file, &arg.expr));
        let last = last.map(|ty| self.program.types.expand(ty));
        last.is_some_and(|ty| matches!(self.program.types.get(ty), Type::Object { calls, .. } if !calls.is_empty()))
    }

    /// The function that the call at `span` with `args`, which gives a `result`, of the member `name` of a value of
    /// `global` runs, with its type arguments; `elements` are those of the receiver.
    pub(crate) fn of_kind(
        &mut self,
        (global, name): (&'static str, &str),
        args: &[ExprOrSpread],
        elements: Vec<TypeId>,
        (span, result): (Span, Option<TypeId>),
    ) -> Option<(SymbolId, Vec<TypeId>)> {
        let members = self.members;
        let found = find(&members.of_values, global, name, args, self.ends_in_function(args))?;
        self.used.push(found.file);
        Some((found.symbol, self.arguments_of(found, (args, elements), (span, result))))
    }

    /// The type of the property `name` of an object of type `ty`.
    pub(crate) fn property_of(&mut self, ty: TypeId, name: &str) -> Option<TypeId> {
        let properties = self.program.types.object_properties(ty)?;
        properties.into_iter().find(|property| property.name == name).map(|property| property.ty)
    }

    /// The function for `Array.from` or `Array.fromAsync` when what `args` gives it has a length and is not iterable.
    fn for_length_alone(&mut self, member: (&str, &str), args: &[ExprOrSpread]) -> Option<&'static str> {
        let function = match member {
            ("Array", "from") => FROM_LENGTH,
            ("Array", "fromAsync") => FROM_ASYNC_LENGTH,
            _ => return None,
        };
        crate::lang_classes::has_length_alone(self.program, self.file, &args.first()?.expr).then_some(function)
    }

    /// Records that the call at `span` with `args`, which gives a `result`, is one of `found`, and gives the name to
    /// call it by in the place of `name`. `elements` are the type arguments of its receiver.
    pub(crate) fn name_of(
        &mut self,
        found: &Member,
        mut name: Ident,
        (args, elements): (&[ExprOrSpread], Vec<TypeId>),
        (span, result): (Span, Option<TypeId>),
    ) -> Ident {
        let arguments = self.arguments_of(found, (args, elements), (span, result));
        let names = found.parameters.iter().map(|param| param.name.clone()).collect();
        let is_plain = args.iter().all(|arg| arg.spread.is_none());
        let native = found.forwards.as_ref().filter(|native| is_plain && native.parameters == args.len());
        let (symbol, ty, file) = native.map_or((found.symbol, found.ty, found.file), |n| (n.symbol, n.ty, n.file));
        if native.is_some() {
            // The passes know a native function by its name.
            name.sym = self.program.symbols[symbol].name.as_str().into();
        }
        self.program.set_call((self.file, span), &name, (symbol, ty), (names, arguments));
        self.used.push(file);
        name
    }

    /// The type arguments of `found` in the call at `span` with `args`, which gives a `result`; `elements` are those of
    /// its receiver.
    fn arguments_of(
        &mut self,
        found: &Member,
        (args, elements): (&[ExprOrSpread], Vec<TypeId>),
        (span, result): (Span, Option<TypeId>),
    ) -> Vec<TypeId> {
        let given = self.program.type_arguments_at(self.file, span).map(|given| given.arguments.clone());
        let given: Vec<TypeId> = elements.into_iter().chain(given.into_iter().flatten()).collect();
        found.parameters.iter().enumerate().fold(Vec::new(), |mut all: Vec<TypeId>, (i, param)| {
            let default = param.default.and_then(|default| all.get(default).copied());
            let settles = param.name == SETTLED;
            let given = given.get(i).map(|ty| if settles { self.program.types.settled(*ty) } else { *ty });
            let told = self.told(param, args, result).or(given).or(default);
            all.push(told.or_else(|| self.type_of_arguments(args, param)).unwrap_or(well_known::UNKNOWN));
            all
        })
    }

    /// What the type parameter `param` takes because of its name, in a call with `args` that gives a `result`.
    fn told(&mut self, param: &Parameter, args: &[ExprOrSpread], result: Option<TypeId>) -> Option<TypeId> {
        if param.name == GIVEN {
            return self.type_of_arguments(args, param);
        }
        if param.name == RETURNED {
            let function = self.program.type_of(self.file, &args.last()?.expr)?;
            return self.signature(function).map(|signature| signature.ret);
        }
        if param.name == SETTLED {
            let list = self.program.type_of(self.file, &args.first()?.expr)?;
            return self.yielded(list).map(|element| self.program.types.settled(element));
        }
        if param.name == YIELDED {
            let given = self.program.type_of(self.file, &args.first()?.expr)?;
            return self.yielded(given);
        }
        if param.name != MADE && param.name != HELD {
            return None;
        }
        let (global, elements) = receiver(&mut self.program.types, result?)?;
        let element = *elements.first()?;
        if param.name == HELD && global == "Promise" {
            return self.elements(element);
        }
        let element_type = self.program.types.expand(element);
        match self.program.types.get(element_type) {
            Type::Tuple { elements, .. } if param.name == HELD => elements.get(1).copied(),
            _ => Some(element),
        }
    }

    /// The type of the elements of the array or the tuple `list`.
    pub(crate) fn elements(&mut self, list: TypeId) -> Option<TypeId> {
        let types = &mut self.program.types;
        let list = types.expand(list);
        match types.get(list).clone() {
            Type::Array { element, .. } => Some(element),
            Type::Tuple { elements, .. } => Some(types.union(&elements)),
            _ => None,
        }
    }

    /// What the arguments that have the type parameter `param` as their type make it.
    fn type_of_arguments(&mut self, args: &[ExprOrSpread], param: &Parameter) -> Option<TypeId> {
        let given = param.arguments.iter().filter_map(|at| args.get(*at));
        let types: Vec<TypeId> = given.filter_map(|arg| self.program.type_of(self.file, &arg.expr)).collect();
        let types: Vec<TypeId> = types.into_iter().map(|ty| self.program.types.widen(ty)).collect();
        (!types.is_empty()).then(|| self.program.types.union(&types))
    }

    /// The name of the global of the library that `expr` is.
    pub(crate) fn global<'e>(&self, expr: &'e Expr) -> Option<&'e str> {
        let Expr::Ident(name) = unparenthesized(expr) else { return None };
        self.program.symbol_of(self.file, name).is_none().then_some(&*name.sym)
    }
}

/// `name`, when it is a global whose members a module has.
pub(crate) fn known_global(name: &str) -> Option<&'static str> {
    MODULES.iter().find_map(|(.., known)| known.filter(|known| *known == name))
}

/// The member `name` that a call with `args` calls: the one for that many arguments, or for a function as the last one,
/// if there is one.
pub(crate) fn find<'m>(
    members: &'m HashMap<(&'static str, String), Member>,
    global: &str,
    name: &str,
    args: &[ExprOrSpread],
    takes_function: bool,
) -> Option<&'m Member> {
    let global = known_global(global)?;
    let exact = args.iter().all(|arg| arg.spread.is_none()).then(|| format!("{name}${}", args.len()));
    let of_function = takes_function.then(|| format!("{name}$f"));
    let of_count = exact.into_iter().chain(of_function).find_map(|name| members.get(&(global, name)));
    of_count.or_else(|| members.get(&(global, name.to_owned())))
}

fn unparenthesized(expr: &Expr) -> &Expr {
    match expr {
        Expr::Paren(inner) => unparenthesized(&inner.expr),
        _ => expr,
    }
}
