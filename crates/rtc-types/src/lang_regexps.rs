//! The regular expressions of a program (019 FR-011): a literal is `new` of the class of `std/lang/`, and the members of
//! `String` have another function for a pattern.

use std::collections::HashMap;

use rtc_swc::ast::{
    CallExpr, Callee, Expr, ExprOrSpread, Ident, IdentName, Lit, MemberExpr, MemberProp, NewExpr, Regex, Str,
};
use rtc_swc::common::{BytePos, Span, SyntaxContext};

use crate::intern::{NUMBER_INDEX_KEY, Type, TypeId, well_known};
use crate::ir::Program;
use crate::lang::Calls;

/// The name of the class and of its interface.
pub(crate) const REGEXP: &str = "RegExp";

/// What the name of a function for a pattern has after that of its member.
const OF_PATTERN: &str = "$r";

/// The property that those interfaces have and no other array.
const GROUPS: &str = "groups";

/// The static method of the class for a call without `new`.
const CALLED: &str = "called";

/// The words that an expression may follow.
const BEFORE_A_VALUE: [&str; 14] = [
    "await",
    "case",
    "default",
    "delete",
    "do",
    "else",
    "in",
    "instanceof",
    "of",
    "return",
    "throw",
    "typeof",
    "void",
    "yield",
];

/// Whether `text` may write a regular expression: it has a `/` that starts no comment nor ends one, where a value may
/// start. The one of a division, a path or an address has a name, a quotation mark or a dot before it.
pub(crate) fn is_written(text: &str) -> bool {
    let is_part = |text: Option<char>| matches!(text, Some('/' | '*'));
    text.match_indices('/').any(|(at, _)| {
        let (before, after) = (&text[..at], &text[at + 1..]);
        !is_part(before.chars().next_back()) && !is_part(after.chars().next()) && starts_a_value(before)
    })
}

/// Whether a value may start after `before`.
fn starts_a_value(before: &str) -> bool {
    let code = before.trim_end();
    if before[code.len()..].contains('\n') {
        // A comment may end there.
        return true;
    }
    let is_of_word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$');
    match code.chars().next_back() {
        // `if (ready) /a/.exec(text)` has a pattern after a `)`.
        Some(']' | '.' | '"' | '\'' | '`') => false,
        Some(last) if is_of_word(last) => {
            let start = code.trim_end_matches(is_of_word).len();
            BEFORE_A_VALUE.contains(&&code[start..])
        }
        _ => true,
    }
}

/// Makes each interface of what a pattern finds, an array with `groups`, the array, whose elements may be missing: a group
/// that took no part has no text. The lowering reads the other properties of the object that the array has behind.
pub(crate) fn name_lists(program: &mut Program) {
    let types = &mut program.types;
    let of_match = |ty: &Type| {
        let Type::Object { properties, .. } = ty else { return None };
        let has = |name: &str| properties.iter().find(|property| property.name == name);
        has(GROUPS).and(has("splice")).and(has(NUMBER_INDEX_KEY)).map(|element| element.ty)
    };
    let elements: Vec<TypeId> = types.all_mut().filter_map(|ty| of_match(ty)).collect();
    let elements: HashMap<TypeId, TypeId> =
        elements.into_iter().map(|ty| (ty, types.union(&[ty, well_known::UNDEFINED]))).collect();
    for ty in types.all_mut() {
        if let Some(element) = of_match(ty).and_then(|element| elements.get(&element)) {
            *ty = Type::Array { element: *element, readonly: false };
        }
    }
}

impl Calls<'_> {
    /// The `elements` of a list for a call that gives a `result`: those of a match are texts in an iterator of its values
    /// or its entries, whose type has no room for a group that took no part.
    pub(crate) fn elements_given(&mut self, elements: Vec<TypeId>, result: Option<TypeId>) -> Vec<TypeId> {
        let group = self.program.types.union(&[well_known::STRING, well_known::UNDEFINED]);
        if elements != [group] {
            return elements;
        }
        let Some(given) = result.filter(|result| !self.is_list(*result)).and_then(|result| self.yielded(result)) else {
            return elements;
        };
        let value = match self.program.types.get(given) {
            Type::Tuple { elements, .. } => elements.last().copied(),
            _ => Some(given),
        };
        if value == Some(well_known::STRING) { vec![well_known::STRING] } else { elements }
    }

    /// `literal` as `new RegExp(pattern, flags)`.
    pub(crate) fn regexp_of(&mut self, literal: &Regex) -> Expr {
        let Span { lo, hi } = literal.span;
        // The types go by the place of a node, and a literal has three characters at least.
        let (first, last) = (BytePos(lo.0 + 1), BytePos(hi.0 - 1));
        let class = Ident::from((REGEXP.into(), Span { lo, hi: first }));
        let pattern = self.text(&literal.exp, Span { lo, hi: last });
        let flags = self.text(&literal.flags, Span { lo: first, hi });
        let args = Some([pattern, flags].into_iter().map(ExprOrSpread::from).collect());
        Expr::New(NewExpr {
            span: literal.span,
            callee: Box::new(Expr::Ident(class)),
            args,
            ctxt: SyntaxContext::default(),
            type_args: None,
        })
    }

    /// Makes `call`, when it is `RegExp(…)` without `new`, one of the static method that does it.
    pub(crate) fn regexp_call(&mut self, call: &mut CallExpr) {
        let Callee::Expr(callee) = &call.callee else { return };
        let Expr::Ident(class) = &**callee else { return };
        if *class.sym != *REGEXP || self.program.symbol_of(self.file, class).is_some() {
            return;
        }
        // No other node has this place, which the types go by.
        let span = Span { lo: call.span.lo, hi: BytePos(call.span.hi.0 - 1) };
        let prop = MemberProp::Ident(IdentName { sym: CALLED.into(), span: class.span });
        let member = MemberExpr { span, obj: callee.clone(), prop };
        self.classes.call(self.program, self.file, (&member, call.span));
        call.callee = Callee::Expr(Box::new(Expr::Member(member)));
    }

    fn text(&mut self, text: &str, span: Span) -> Expr {
        let text = Expr::Lit(Lit::Str(Str { span, value: text.into(), raw: None }));
        self.program.set_type(self.file, &text, well_known::STRING);
        text
    }

    /// The name of the function of the member `name` of `String` that a call with `args` runs, when the first one may be
    /// a pattern.
    pub(crate) fn with_pattern(&mut self, name: &str, args: &[ExprOrSpread]) -> Option<String> {
        let first = args.first().filter(|first| first.spread.is_none())?;
        let ty = self.program.type_of(self.file, &first.expr)?;
        let pattern = *self.program.library_generics.get(REGEXP)?;
        let types = &self.program.types;
        let is_pattern = |ty| matches!(types.get(ty), Type::Instance { generic, .. } if *generic == pattern);
        types.members(ty).into_iter().any(is_pattern).then(|| format!("{name}{OF_PATTERN}"))
    }
}
