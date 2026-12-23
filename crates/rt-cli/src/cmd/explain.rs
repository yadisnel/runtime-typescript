//! `rt explain` (016 FR-006, FR-012).

use rtc_diag::{Code, equivalents, explain};

use crate::args::{Invocation, UsageError};
use crate::commands::Output;

/// Prints the page of a code, every code with `--list`, or what an API of another framework is in rt with `--from`.
pub fn run(invocation: &Invocation) -> Output {
    let wrong = |message: String| Output::usage(&UsageError { message, command: Some("explain") });
    if let Some(api) = invocation.value("--from") {
        let extra = invocation.arguments.first().map(String::as_str).or(invocation.has("--list").then_some("--list"));
        return match (extra, equivalents::find(api)) {
            (Some(extra), _) => wrong(format!("`--from` prints an equivalence; leave out `{extra}`")),
            (None, rows) if rows.is_empty() => wrong(equivalents::unknown(api)),
            (None, rows) => Output::text(rows.into_iter().map(equivalents::render).collect::<Vec<_>>().join("\n")),
        };
    }
    match (invocation.has("--list"), invocation.arguments.first()) {
        (true, None) => Output::text(explain::list()),
        (true, Some(code)) => wrong(format!("`--list` prints every code; leave out `{code}`")),
        (false, None) => wrong("`rt explain` needs a code, such as `strict::any`".to_owned()),
        (false, Some(name)) => match Code::from_name(name) {
            Some(code) => Output::text(explain::explain(code)),
            None => wrong(explain::unknown(name)),
        },
    }
}
