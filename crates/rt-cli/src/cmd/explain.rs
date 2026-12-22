//! `rt explain` (016 FR-006).

use rtc_diag::{Code, explain};

use crate::args::{Invocation, UsageError};
use crate::commands::Output;

/// Prints the page of a code, or every code with `--list`.
pub fn run(invocation: &Invocation) -> Output {
    let wrong = |message: String| Output::usage(&UsageError { message, command: Some("explain") });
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
