//! The calls of `protobuf.schema` of `rt:encoding` (027 FR-005). The program has the fields of the messages in place of
//! the text of the `.proto` file, which it does not read.

use rtc_analysis::proto::{calls::is_schema, parse};
use rtc_analysis::templates::known_text;
use rtc_swc::ast::{Expr, ExprOrSpread, Lit, Str};
use rtc_swc::common::Spanned;

use crate::calls::Arguments;
use crate::context::{FunctionCx, Lower};

impl FunctionCx<'_, '_> {
    /// The arguments of a call of `protobuf.schema`, with the schema already read; none for any other call.
    pub fn described_schema(&self, callee: &Expr, arguments: &Arguments<'_>) -> Lower<Option<Vec<ExprOrSpread>>> {
        let program = self.cx.program();
        let is_it = self.cx.named(callee).is_some_and(|symbol| is_schema(program, &program.symbols[symbol]));
        let Some(source) = arguments.args.first().filter(|_| is_it) else { return Ok(None) };
        let known = known_text(program, self.cx.file, &source.expr).filter(|_| source.spread.is_none());
        let Some(schema) = known.and_then(|text| parse(&text).ok()) else {
            return self.fail(arguments.span, "a schema of Protocol Buffers whose text is not known");
        };
        let name = {
            let given = self.cx.given(arguments.span);
            let types = self.cx.shared.types.borrow();
            given.first().map(|ty| types.display(*ty)).unwrap_or_default()
        };
        let Some(message) = schema.message_of(&name) else {
            return self.fail(arguments.span, format!("a schema without a message `{name}`"));
        };
        let value = schema.described(message).as_str().into();
        let text = Expr::Lit(Lit::Str(Str { span: source.expr.span(), value, raw: None }));
        Ok(Some(vec![ExprOrSpread { spread: None, expr: Box::new(text) }]))
    }
}
