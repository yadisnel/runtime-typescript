//! The calls of `format` and `formatTo` of `rt:text` (025 FR-002), whose template the compiler reads when it is known.

use rtc_swc::ast::{Expr, Lit};
use rtc_types::intern::Type;
use rtc_types::ir::Program;

/// The folder of the modules of `rt:text`, by its name in the program.
const MODULE: &str = "rt:text/";
/// The function that gives the text. The other one adds it to its first argument.
const FORMAT: &str = "format";
/// The functions, each with the place of its template among its arguments.
const FUNCTIONS: [(&str, usize); 2] = [(FORMAT, 0), ("formatTo", 1)];

/// The place of the template among the arguments of the function `name` of a file; none when it is no function of
/// templates.
#[must_use]
pub fn place(program: &Program, file: usize, name: &str) -> Option<usize> {
    let (_, place) = FUNCTIONS.into_iter().find(|(function, _)| *function == name)?;
    program.module(file)?.name.starts_with(MODULE).then_some(place)
}

/// Whether the function `name` of a file is `format`, whose text the code of the call makes when the template is known.
#[must_use]
pub fn makes_text(program: &Program, file: usize, name: &str) -> bool {
    name == FORMAT && place(program, file, name).is_some()
}

/// The text of `expr`, of a file, when it is a literal or a constant that holds one.
#[must_use]
pub fn known_text(program: &Program, file: usize, expr: &Expr) -> Option<String> {
    match expr {
        Expr::Lit(Lit::Str(text)) => text.value.as_str().map(str::to_owned),
        Expr::Tpl(template) if template.exprs.is_empty() => {
            template.quasis.first()?.cooked.as_ref()?.as_str().map(str::to_owned)
        }
        _ => match program.types.get(program.type_of(file, expr)?) {
            Type::StringLiteral(text) => Some(text.clone()),
            _ => None,
        },
    }
}
