//! `using` and `await using` declarations (007 FR-001): they bind as `const`, an `await using` outside an async
//! function and the top level is TS2852, one written straight in a `case` clause is TS1547 or TS1548, and the
//! initializer must have a `[Symbol.dispose]()` method (or `[Symbol.asyncDispose]()` for `await using`) or be `null`
//! or `undefined`.

use rtc_swc::ast::{Decl, Expr, Pat, Stmt, SwitchCase, UsingDecl, VarDecl, VarDeclKind};
use rtc_swc::common::{BytePos, Span, Spanned};

use crate::binder::Checker;
use crate::intern::{Type, TypeId, well_known};

const DISPOSE: &str = "[Symbol.dispose]";
const ASYNC_DISPOSE: &str = "[Symbol.asyncDispose]";

/// The `const` declaration a `using` declaration binds as.
pub(crate) fn as_const(using: &UsingDecl) -> VarDecl {
    VarDecl {
        span: using.span,
        ctxt: rtc_swc::common::SyntaxContext::default(),
        kind: VarDeclKind::Const,
        declare: false,
        decls: using.decls.clone(),
    }
}

impl Checker {
    /// Checks a `using` declaration: where it stands, its bindings as `const`, and what each one holds.
    pub(crate) fn check_using(&mut self, using: &UsingDecl) {
        let in_sync_function = self.returns.last().is_some_and(|context| !context.kind.is_async);
        if using.is_await && in_sync_function {
            let message = "'await using' statements are only allowed within async functions and at the top levels \
                           of modules."
                .to_owned();
            self.report_official(2852, keyword(using), message);
        }
        self.check_var(&as_const(using));
        for declarator in &using.decls {
            let (Pat::Ident(binding), Some(init)) = (&declarator.name, &declarator.init) else { continue };
            let Some(index) = self.lookup(&binding.id.sym) else { continue };
            let ty = self.symbols[index].ty;
            self.check_disposable(using.is_await, ty, init);
        }
    }

    /// TS2850 family: the value a `using` declaration holds must be disposable, `null` or `undefined`.
    fn check_disposable(&mut self, is_await: bool, ty: TypeId, init: &Expr) {
        let members = match self.types.get(ty) {
            Type::Union(members) => members.clone(),
            _ => vec![ty],
        };
        let mut missing = false;
        for member in members {
            if [well_known::NULL, well_known::UNDEFINED, well_known::ERROR].contains(&member) {
                continue;
            }
            let disposes = self.property(member, DISPOSE).is_some()
                || (is_await && self.property(member, ASYNC_DISPOSE).is_some());
            missing |= !disposes;
        }
        if !missing {
            return;
        }
        let at = init.span();
        if is_await {
            let message = "The initializer of an 'await using' declaration must be either an object with a \
                           '[Symbol.asyncDispose]()' or '[Symbol.dispose]()' method, or be 'null' or 'undefined'."
                .to_owned();
            self.report_official(2851, at, message);
        } else {
            let shown = self.types.display(ty);
            let message =
                format!("Property '{DISPOSE}' is missing in type '{shown}' but required in type 'Disposable'.");
            self.report_official(2741, at, message);
        }
    }

    /// TS1493 and TS1494: a `for…in` head cannot be a `using` declaration.
    pub(crate) fn check_using_in_for_in(&mut self, using: &UsingDecl) {
        let (code, word) = if using.is_await { (1494, "an 'await using'") } else { (1493, "a 'using'") };
        let message = format!("The left-hand side of a 'for...in' statement cannot be {word} declaration.");
        self.report_official(code, keyword(using), message);
    }

    /// TS1547 and TS1548 at each `using` declaration written straight in a `case` or `default` clause.
    pub(crate) fn check_using_in_case(&mut self, case: &SwitchCase) {
        for stmt in &case.cons {
            let Stmt::Decl(Decl::Using(using)) = stmt else { continue };
            let (code, word) = if using.is_await { (1548, "'await using'") } else { (1547, "'using'") };
            let message = format!(
                "{word} declarations are not allowed in 'case' or 'default' clauses unless contained within a block."
            );
            self.report_official(code, keyword(using), message);
        }
    }
}

/// The first keyword of a `using` declaration.
fn keyword(using: &UsingDecl) -> Span {
    let length = if using.is_await { "await".len() } else { "using".len() };
    let lo = using.span.lo;
    Span { lo, hi: lo + BytePos(u32::try_from(length).unwrap_or(0)) }
}
