//! `cache::request-data` (066 FR-005): a function given to `cached` or to `cachedComponent` of `rt:cache` that reads the
//! request or calls `connection`, itself or through a function that it calls. Its result would be of one request and
//! would go to others.

use std::collections::BTreeSet;

use rtc_analysis::model::{Body, FunctionId, Model, Named, Node, peel};
use rtc_analysis::uses::{CallSite, Uses};
use rtc_diag::Code;
use rtc_swc::ast::Expr;
use rtc_types::Checked;
use rtc_types::intern::TypeId;
use rtc_types::ir::Program;

use crate::text_names::{Misfit, Names};

/// The folder of the cache, and those of the context of a request.
const CACHE: &str = "rt:cache/";
const WEB: [&str; 2] = ["rt:http/", "rt:web/"];
const WRAPPERS: [&str; 2] = ["cached", "cachedComponent"];
const CONNECTION: &str = "connection";
const CONTEXT: &str = "Ctx";
/// The members of the context that say something of the request. The others make an answer.
const READS: [&str; 11] =
    ["body", "cookies", "get", "headers", "ip", "method", "params", "query", "req", "state", "url"];

/// What a cached function does, and where.
struct Read {
    node: Node,
    /// The member and the type of its object; none for a call of `connection`.
    member: Option<(String, TypeId)>,
}

/// The reads of request data in the cached functions, in the order of the program.
pub(crate) fn misfits(checked: &mut Checked) -> Vec<Misfit> {
    let reads = reads(&checked.program);
    let program = &mut checked.program;
    let mut out = Vec::new();
    for Read { node, member } in reads {
        let shown = match member {
            Some((name, object)) if is_context(program, object) => format!("`ctx.{name}` is of one request"),
            Some(_) => continue,
            None => "`connection()` waits for a request".to_owned(),
        };
        let message = format!("{shown}, and this code runs in a cached function");
        out.push(Misfit { message, ..Misfit::at(Code::CacheRequestData, node.file, node.span()) });
    }
    out
}

fn is_context(program: &mut Program, object: TypeId) -> bool {
    let object = program.types.expand(object);
    let Some(class) = program.types.class_place(object) else { return false };
    let class = &program.classes[class];
    class.name == CONTEXT && is_of(program, class.file, &WEB)
}

/// Whether the module of the file `file` is in one of `folders`.
pub(crate) fn is_of(program: &Program, file: usize, folders: &[&str]) -> bool {
    program.module(file).is_some_and(|module| folders.iter().any(|folder| module.name.starts_with(folder)))
}

/// The name of the export of `rt:cache` that a call is of.
fn cache_export<'p>(program: &'p Program, call: &CallSite<'_>) -> Option<&'p str> {
    let names = Names { program, file: call.node.file };
    let symbol = &program.symbols[names.named(peel(call.callee()?))?];
    is_of(program, symbol.file, &[CACHE]).then_some(symbol.name.as_str())
}

/// The members that the cached functions of the project read, and their calls of `connection`.
fn reads(program: &Program) -> Vec<Read> {
    // Most programs have no cache, and the model costs a walk over all of them.
    if !program.modules.iter().any(|module| module.name.starts_with(CACHE)) {
        return Vec::new();
    }
    let model = Model::new(program);
    let every = model.uses.iter().chain(model.binding_uses.values());
    let calls = every.flat_map(|uses| &uses.calls);
    let wrapped = calls.filter(|call| cache_export(program, call).is_some_and(|name| WRAPPERS.contains(&name)));
    let cached = wrapped.filter_map(|call| function_of(&model, call.node.file, call.arguments().first()?));
    let mut found: Vec<Read> =
        reached(&model, cached.collect()).into_iter().flat_map(|id| of_uses(program, &model.uses[id])).collect();
    found.sort_by_key(|read| read.node);
    found
}

fn of_uses(program: &Program, uses: &Uses<'_>) -> Vec<Read> {
    let members = uses.members.iter().filter(|member| READS.contains(&member.name.as_str()));
    let members = members
        .filter_map(|member| Some(Read { node: member.node, member: Some((member.name.clone(), member.receiver?)) }));
    let calls = uses.calls.iter().filter(|call| cache_export(program, call) == Some(CONNECTION));
    members.chain(calls.map(|call| Read { node: call.node, member: None })).collect()
}

/// The functions `first`, those written in them and those of the project that they call.
pub(crate) fn reached(model: &Model<'_>, first: Vec<FunctionId>) -> BTreeSet<FunctionId> {
    let mut found = BTreeSet::new();
    let mut waiting = first;
    while let Some(id) = waiting.pop() {
        let function = &model.functions[id];
        let is_library = model.program.module(function.node.file).is_none_or(|module| module.name.starts_with("rt:"));
        if is_library || matches!(function.body, Body::Module(_)) || !found.insert(id) {
            continue;
        }
        let uses = &model.uses[id];
        waiting.extend(&uses.functions);
        waiting.extend(uses.calls.iter().filter_map(|call| function_of(model, call.node.file, call.callee()?)));
        waiting.extend(uses.components.iter().filter_map(|symbol| model.function_of(*symbol)));
    }
    found
}

/// The function that `expr`, an expression of `file`, always is.
pub(crate) fn function_of(model: &Model<'_>, file: usize, expr: &Expr) -> Option<FunctionId> {
    match peel(expr) {
        Expr::Arrow(arrow) => model.function_at(Node::new(file, arrow.span)),
        Expr::Fn(function) => model.function_at(Node::new(file, function.function.span)),
        other => match model.named(file, other)? {
            Named::Function(function) => Some(function),
            _ => None,
        },
    }
}
