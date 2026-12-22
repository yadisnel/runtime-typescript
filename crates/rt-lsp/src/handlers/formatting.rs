//! `textDocument/formatting`: the style of `rt fmt` (063).

use rt_fmt::{Failure, format};
use rt_json_core::Value;
use rt_project::pool::deep;
use rtc_diag::source_map::LineIndex;
use rtc_syntax::ext::{ModuleKind, classify};

use crate::handlers::{difference, text_edit};
use crate::message::ErrorCode;
use crate::server::Refusal;

/// The changes that give a document its style; none when it does not parse, which its diagnostics say.
///
/// # Errors
///
/// When a defect of the formatter gives another program.
pub fn answer(path: &str, text: &str) -> Result<Value, Refusal> {
    let ModuleKind::Source(kind) = classify(path) else { return Ok(Value::Null) };
    let index = LineIndex::new(text);
    match deep(|| format(index.text(), kind)) {
        Ok(text) => {
            let changed = difference(index.text(), &text);
            let edits = changed.into_iter().map(|(place, new)| text_edit(&index, place, new));
            Ok(Value::Array(edits.collect()))
        }
        Err(Failure::Syntax(_)) => Ok(Value::Null),
        Err(Failure::Changed) => {
            let message = "a defect of `rt fmt` gives another program: the file stays as it is".to_owned();
            Err(Refusal { code: ErrorCode::RequestFailed, message })
        }
    }
}
