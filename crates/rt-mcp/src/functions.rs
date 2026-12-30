//! The server functions of the project (044) and the calls of its routes, for the tools `rt_server_functions` and
//! `rt_run_route`.

use rt_json_core::{Object, Value};
use rt_lsp::message::object;
use rt_project::analysis::analyse;
use rt_project::disk::Disk;
use rt_project::pool::Threads;
use rtc_types::ir::FunctionKind;

use crate::project::{Host, RouteCall, why};

const fn kind(kind: FunctionKind) -> &'static str {
    match kind {
        FunctionKind::Query => "query",
        FunctionKind::Action => "action",
        FunctionKind::Stream => "stream",
        FunctionKind::Form => "form",
    }
}

/// `rt_server_functions`.
pub(crate) fn listed(host: &Host, _: &Object) -> Result<Value, String> {
    let project = host.project().map_err(|error| why(&error))?;
    let analysis = analyse(&project, &[], Threads::of(None), &Disk).map_err(|error| why(&error))?;
    let program = &analysis.checked.program;
    let all = program.functions.as_ref().map_or(&[][..], |functions| &functions.all);
    let one = |function: &rtc_types::ir::ServerFunction| {
        let file = &analysis.graph.modules[analysis.typed[function.file]].path;
        object([
            ("name", function.export.as_str().into()),
            ("kind", kind(function.kind).into()),
            ("file", file.as_str().into()),
            ("input", program.types.display(function.input).into()),
            ("output", program.types.display(function.output).into()),
        ])
    };
    Ok(object([("functions", Value::Array(all.iter().map(one).collect()))]))
}

/// `rt_run_route`.
pub(crate) fn run_route(host: &Host, arguments: &Object) -> Result<Value, String> {
    let text = |name: &str| arguments.get(name).and_then(Value::as_str).map(str::to_owned);
    let headers = arguments.get("headers").and_then(Value::as_object).into_iter().flat_map(Object::iter);
    let call = RouteCall {
        method: text("method").unwrap_or_default(),
        path: text("path").unwrap_or_default(),
        body: text("body"),
        headers: headers.filter_map(|(name, value)| Some((name.to_owned(), value.as_str()?.to_owned()))).collect(),
    };
    if !call.path.starts_with('/') && !call.path.contains("://") {
        return Err(format!("`{}` is not the path of a request: it starts with `/`", call.path));
    }
    (host.route)(&call)
}
