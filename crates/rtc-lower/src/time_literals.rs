//! The calls of `Duration.parse` of `rt:time` whose text is known (028 FR-006): the code has the nanoseconds.

use rt_std_time::duration::parse;
use rtc_analysis::templates::known_text;
use rtc_ir::{Type, Value};
use rtc_swc::ast::{Expr, ExprOrSpread};

use crate::calls::Arguments;
use crate::class_env::ClassRef;
use crate::context::{FunctionCx, Lower};

/// The module of the class, by its name in the program.
const MODULE: &str = "rt:time/duration.ts";
const CLASS: &str = "Duration";
const PARSE: &str = "parse";
/// The function of the module that makes a duration of its nanoseconds.
const MADE_OF: &str = "durationOf";

impl FunctionCx<'_, '_> {
    /// The call of the static method `name` of `of` when it is this one with a text that is known. A text that is no
    /// duration is left to the method, which throws its error.
    pub fn known_duration(&mut self, of: ClassRef, name: &str, arguments: &Arguments<'_>) -> Lower<Option<Value>> {
        let program = self.cx.program();
        let class = &program.classes[of.class];
        let is_it = name == PARSE
            && class.name == CLASS
            && program.module(class.file).is_some_and(|module| module.name == MODULE);
        let [ExprOrSpread { spread: None, expr }] = arguments.args else { return Ok(None) };
        let is_written = is_it && matches!(&**expr, Expr::Lit(_) | Expr::Tpl(_) | Expr::Ident(_));
        let known = known_text(program, self.cx.file, expr).filter(|_| is_written);
        let Some(Ok(nanos)) = known.as_deref().map(parse) else { return Ok(None) };
        let nanos = self.int(Type::I64, nanos);
        self.call_module(class.file, MADE_OF, vec![nanos], arguments.span).map(Some)
    }
}
