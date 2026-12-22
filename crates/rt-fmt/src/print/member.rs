//! Chains of members and calls.

use std::rc::Rc;

use rtc_swc::ast::{
    CallExpr, Callee, Expr, ExprOrSpread, ImportPhase, Lit, MemberExpr, MemberProp, NewExpr, OptCall, OptChainBase,
    OptChainExpr, TaggedTpl, TsInstantiation, TsNonNullExpr, TsTypeParamInstantiation,
};
use rtc_swc::common::{Span, Spanned};

use crate::doc::{Doc, Hug, cat, group, indent};
use crate::print::Printer;
use crate::print::list::{PARENS, hugged, listed};
use crate::print::literal::Hole;
use crate::source::{at, end, start};

/// The calls from which a chain may have a line for each.
const CALLS: usize = 2;

/// A node whose left end is another expression.
#[derive(Clone, Copy)]
pub enum Link<'a> {
    Member(&'a MemberExpr, bool),
    Call(&'a CallExpr, &'a Expr),
    OptCall(&'a OptCall, bool),
    NonNull(&'a TsNonNullExpr),
    Args(&'a TsInstantiation),
    Tagged(&'a TaggedTpl),
}

impl<'a> From<&'a MemberExpr> for Link<'a> {
    fn from(member: &'a MemberExpr) -> Self {
        Self::Member(member, false)
    }
}

impl<'a> From<&'a TsNonNullExpr> for Link<'a> {
    fn from(inner: &'a TsNonNullExpr) -> Self {
        Self::NonNull(inner)
    }
}

impl<'a> From<&'a TsInstantiation> for Link<'a> {
    fn from(inner: &'a TsInstantiation) -> Self {
        Self::Args(inner)
    }
}

impl<'a> From<&'a OptChainExpr> for Link<'a> {
    fn from(chain: &'a OptChainExpr) -> Self {
        match chain.base.as_ref() {
            OptChainBase::Member(member) => Self::Member(member, chain.optional),
            OptChainBase::Call(call) => Self::OptCall(call, chain.optional),
        }
    }
}

impl<'a> Link<'a> {
    /// The link an expression is, if any.
    pub fn of(expr: &'a Expr) -> Option<Self> {
        Some(match expr {
            Expr::Member(member) => member.into(),
            Expr::Call(call) => match &call.callee {
                Callee::Expr(callee) => Self::Call(call, callee),
                Callee::Super(_) | Callee::Import(_) => return None,
            },
            Expr::OptChain(chain) => chain.into(),
            Expr::TsNonNull(inner) => inner.into(),
            Expr::TsInstantiation(inner) => inner.into(),
            Expr::TaggedTpl(tagged) => Self::Tagged(tagged),
            _ => return None,
        })
    }

    fn inner(self) -> &'a Expr {
        match self {
            Self::Member(member, _) => &member.obj,
            Self::Call(_, callee) => callee,
            Self::OptCall(call, _) => &call.callee,
            Self::NonNull(inner) => &inner.expr,
            Self::Args(inner) => &inner.expr,
            Self::Tagged(tagged) => &tagged.tag,
        }
    }

    const fn is_call(self) -> bool {
        matches!(self, Self::Call(..) | Self::OptCall(..))
    }

    /// Whether a line may start with it.
    const fn is_dotted(self) -> bool {
        matches!(self, Self::Member(MemberExpr { prop: MemberProp::Ident(_) | MemberProp::PrivateName(_), .. }, _))
    }
}

/// Whether a list may stay open at this argument, its last one.
fn opens(expr: &Expr) -> bool {
    match expr {
        Expr::Arrow(_) | Expr::Fn(_) | Expr::Tpl(_) | Expr::TaggedTpl(_) => true,
        Expr::Object(object) => !object.props.is_empty(),
        Expr::Array(array) => !array.elems.is_empty(),
        Expr::TsAs(cast) => opens(&cast.expr),
        Expr::TsConstAssertion(cast) => opens(&cast.expr),
        _ => false,
    }
}

impl<'a> Printer<'a> {
    /// The chain that ends at a link.
    pub fn chain(&mut self, last: Link<'a>) -> Doc<'a> {
        let mut links = vec![last];
        let mut head = last.inner();
        while let Some(link) = Link::of(head) {
            links.push(link);
            head = link.inner();
        }
        links.reverse();
        let mut first = vec![self.expr(head)];
        if matches!(head, Expr::Lit(Lit::Num(_))) && links[0].is_dotted() && whole(self.source.slice(head.span())) {
            first.push(Doc::Text(" "));
        }
        let dotted_calls = links.windows(2).filter(|pair| pair[0].is_dotted() && pair[1].is_call()).count();
        let mut groups: Vec<Vec<Doc<'a>>> = vec![first];
        let mut after_call = matches!(head, Expr::Call(_) | Expr::New(_));
        let mut commented = false;
        for (at, link) in links.iter().enumerate() {
            let called = links.get(at + 1).is_some_and(|next| next.is_call());
            let comment = link.is_dotted() && self.commented(self.source.token(end(link.inner())));
            commented |= comment;
            let first = groups.len() == 1 && called && !(at == 0 && matches!(head, Expr::This(_)));
            if comment || link.is_dotted() && (after_call || first) {
                groups.push(Vec::new());
            }
            after_call = link.is_call();
            let doc = self.link(*link);
            groups.last_mut().expect("the head is a group").push(doc);
        }
        assemble(groups, dotted_calls, commented)
    }

    fn link(&mut self, link: Link<'a>) -> Doc<'a> {
        match link {
            Link::Member(member, optional) => self.member(member, optional),
            Link::Call(call, callee) => {
                let types = self.type_args(call.type_args.as_deref());
                let from = call.type_args.as_ref().map_or(end(callee), |t| at(t.span.hi));
                cat(vec![types, self.args(&call.args, from, call.span)])
            }
            Link::OptCall(call, optional) => {
                let mark = if optional { Doc::Text("?.") } else { Doc::Nil };
                let types = self.type_args(call.type_args.as_deref());
                let from = call.type_args.as_ref().map_or(end(call.callee.as_ref()), |t| at(t.span.hi));
                cat(vec![mark, types, self.args(&call.args, from, call.span)])
            }
            Link::NonNull(_) => Doc::Text("!"),
            Link::Args(inner) => self.type_args(Some(&inner.type_args)),
            Link::Tagged(tagged) => {
                let types = self.type_args(tagged.type_params.as_deref());
                let holes: Vec<Hole<'a>> = tagged.tpl.exprs.iter().map(|e| Hole::Expr(e)).collect();
                let lead = self.lead(start(tagged.tpl.as_ref()));
                cat(vec![types, lead, self.template(tagged.tpl.span, &tagged.tpl.quasis, &holes)])
            }
        }
    }

    fn member(&mut self, member: &'a MemberExpr, optional: bool) -> Doc<'a> {
        let lead = self.lead(self.source.token(end(member.obj.as_ref())));
        let dot = Doc::Text(if optional { "?." } else { "." });
        match &member.prop {
            MemberProp::Ident(name) => {
                let comments = self.lead(start(name));
                cat(vec![lead, dot, comments, self.name(name.span, &name.sym)])
            }
            MemberProp::PrivateName(name) => {
                cat(vec![lead, dot, self.lead(start(name)), Doc::Text(self.source.slice(name.span))])
            }
            MemberProp::Computed(computed) => {
                let mark = if optional { dot } else { Doc::Nil };
                cat(vec![lead, mark, self.computed(&computed.expr, at(member.span.hi) - 1)])
            }
        }
    }

    /// An expression between square brackets that close at `close`.
    pub fn computed(&mut self, expr: &'a Expr, close: usize) -> Doc<'a> {
        let doc = cat(vec![self.expr(expr), self.tail(close)]);
        if matches!(expr, Expr::Lit(_) | Expr::Ident(_)) && !doc.breaks() {
            return cat(vec![Doc::Text("["), doc, Doc::Text("]")]);
        }
        group(cat(vec![Doc::Text("["), indent(cat(vec![Doc::Soft, doc])), Doc::Soft, Doc::Text("]")]))
    }

    /// The arguments of a call that ends at the end of `call`.
    pub fn args(&mut self, args: &'a [ExprOrSpread], from: usize, call: Span) -> Doc<'a> {
        let lead = self.lead(self.source.seek(from, b'('));
        let items = self.items(args, at(call.hi) - 1, argument, Self::spread);
        let hug = args.split_last().is_some_and(|(last, before)| {
            last.spread.is_none() && opens(&last.expr) && !before.iter().any(|arg| opens(&arg.expr))
        });
        cat(vec![lead, if hug { hugged(items) } else { listed(PARENS, items) }])
    }

    pub fn spread(&mut self, item: &'a ExprOrSpread) -> Doc<'a> {
        let dots = if item.spread.is_some() { Doc::Text("...") } else { Doc::Nil };
        cat(vec![dots, self.expr(&item.expr)])
    }

    /// `super(…)` and `import(…)`.
    pub fn special_call(&mut self, call: &'a CallExpr) -> Doc<'a> {
        let callee = Doc::Text(match &call.callee {
            Callee::Import(import) => match import.phase {
                ImportPhase::Evaluation => "import",
                ImportPhase::Source => "import.source",
                ImportPhase::Defer => "import.defer",
            },
            _ => "super",
        });
        let types = self.type_args(call.type_args.as_deref());
        let from = call.type_args.as_ref().map_or(end(&call.callee), |t| at(t.span.hi));
        cat(vec![callee, types, self.args(&call.args, from, call.span)])
    }

    pub fn new_expr(&mut self, new: &'a NewExpr) -> Doc<'a> {
        let callee = self.expr(&new.callee);
        let types = self.type_args(new.type_args.as_deref());
        let from = new.type_args.as_ref().map_or(end(new.callee.as_ref()), |t| at(t.span.hi));
        let args = new.args.as_ref().map_or(Doc::Nil, |args| self.args(args, from, new.span));
        cat(vec![Doc::Text("new "), callee, types, args])
    }

    pub fn type_args(&mut self, args: Option<&'a TsTypeParamInstantiation>) -> Doc<'a> {
        let Some(args) = args else { return Doc::Nil };
        self.types_between(&args.params, at(args.span.hi) - 1)
    }
}

/// Where an argument starts and ends.
pub fn argument(item: &ExprOrSpread) -> (usize, usize) {
    (item.spread.map_or(start(item.expr.as_ref()), |dots| at(dots.lo)), end(item.expr.as_ref()))
}

/// Whether a dot after a number would be part of it.
fn whole(number: &str) -> bool {
    number.bytes().all(|b| b.is_ascii_digit() || b == b'_')
}

/// A chain of `calls` calls on one line, or with a line for each of its groups after the first.
fn assemble(groups: Vec<Vec<Doc<'_>>>, calls: usize, commented: bool) -> Doc<'_> {
    let groups: Vec<Doc<'_>> = groups.into_iter().map(cat).collect();
    if calls < CALLS && !commented {
        return cat(groups);
    }
    let lines = groups[1..].iter().flat_map(|group| [Doc::Soft, group.clone()]).collect();
    let forced = if commented { Doc::Break } else { Doc::Nil };
    let apart = group(cat(vec![groups[0].clone(), indent(cat(lines)), forced]));
    if commented {
        return apart;
    }
    Doc::Hug(Rc::new(Hug { open: cat(groups), apart }))
}
