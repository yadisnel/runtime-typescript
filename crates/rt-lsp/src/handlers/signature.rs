//! `textDocument/signatureHelp`: the parameters of the call under the cursor.

use rt_json_core::Value;
use rtc_swc::ast::{Expr, MemberProp};
use rtc_types::intern::{Interner, Parameter, Signature};

use crate::calls::{Call, calls, signatures};
use crate::handlers::UriOf;
use crate::handlers::navigation::position;
use crate::language::Asked;
use crate::message::object;
use crate::names::{Place, Units};
use crate::server::Refusal;

/// A parameter as a declaration writes it: `...parts: string[]`, `end?: number`.
fn parameter(types: &Interner, parameter: &Parameter) -> String {
    let (rest, optional) = (if parameter.rest { "..." } else { "" }, if parameter.optional { "?" } else { "" });
    format!("{rest}{}{optional}: {}", parameter.name, types.display(parameter.ty))
}

/// The name of what a call calls.
fn name(call: &Call<'_>) -> String {
    let name = match call.callee {
        Expr::Ident(ident) => ident.sym.to_string(),
        Expr::Member(member) => match &member.prop {
            MemberProp::Ident(name) => name.sym.to_string(),
            MemberProp::PrivateName(name) => format!("#{}", name.name),
            MemberProp::Computed(_) => String::new(),
        },
        _ => String::new(),
    };
    if call.is_new { format!("new {name}") } else { name }
}

fn written(types: &Interner, call: &Call<'_>, signature: &Signature) -> Value {
    let params: Vec<String> = signature.params.iter().map(|one| parameter(types, one)).collect();
    let label = format!("{}({}): {}", name(call), params.join(", "), types.display(signature.ret));
    let labels = params.into_iter().map(|label| object([("label", label.into())])).collect();
    object([("label", label.into()), ("parameters", Value::Array(labels))])
}

/// The argument a cursor is in: how many commas of the call are before it.
fn argument(text: &str, call: &Call<'_>, offset: u32) -> usize {
    let ends = call.args.iter().map(|arg| Place::of(0, arg.expr.as_ref()).end);
    ends.take_while(|end| text.get(*end as usize..offset as usize).is_some_and(has_comma)).count()
}

/// Whether what follows an argument has a comma outside its comments.
fn has_comma(mut after: &str) -> bool {
    loop {
        let comment = ["//", "/*"].iter().filter_map(|sign| after.find(sign)).min();
        let Some(at) = comment else { return after.contains(',') };
        if after[..at].contains(',') {
            return true;
        }
        let close = if after[at..].starts_with("//") { "\n" } else { "*/" };
        // The cursor is in a comment that does not end before it.
        let Some(end) = after[at + 2..].find(close) else { return false };
        after = &after[at + 2 + end + close.len()..];
    }
}

/// `textDocument/signatureHelp`.
///
/// # Errors
///
/// When the parameters have no position.
pub fn answer(asked: Asked<'_>, params: &Value, _: UriOf<'_>) -> Result<Value, Refusal> {
    let offset = position(asked, params)?;
    let Some(analysis) = &asked.project.analysis else { return Ok(Value::Null) };
    let units = Units::of(analysis);
    let Some(unit) = units.0.get(&asked.source) else { return Ok(Value::Null) };
    let text = &asked.project.sources[asked.source].text;
    // The cursor is in the arguments after what is called and before the bracket that closes.
    let inside = |call: &&Call<'_>| Place::of(0, call.callee).end < offset && offset < call.place.end;
    let all = calls(analysis, unit);
    let Some(call) = all.iter().filter(inside).min_by_key(|call| call.place.end - call.place.start) else {
        return Ok(Value::Null);
    };
    let found = signatures(analysis, unit, call);
    if found.is_empty() {
        return Ok(Value::Null);
    }
    let at = argument(text, call, offset);
    let takes = |signature: &Signature| signature.params.len() > at || signature.params.last().is_some_and(|p| p.rest);
    let active = call.overload.or_else(|| found.iter().position(takes)).unwrap_or(0);
    let params = found.get(active).map_or(&[][..], |signature| &signature.params);
    // Every argument from that of a rest parameter on is of it.
    let at = if params.last().is_some_and(|last| last.rest) { at.min(params.len() - 1) } else { at };
    let types = &analysis.checked.program.types;
    let number = |number: usize| Value::from(i64::try_from(number).unwrap_or(0));
    let shown = found.iter().map(|signature| written(types, call, signature)).collect();
    Ok(object([
        ("signatures", Value::Array(shown)),
        ("activeSignature", number(active)),
        ("activeParameter", number(at)),
    ]))
}
