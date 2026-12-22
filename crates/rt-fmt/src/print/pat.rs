//! Patterns and parameters.

use rtc_swc::ast::{
    ArrayPat, BindingIdent, ObjectPat, ObjectPatProp, Param, ParamOrTsParamProp, Pat, RestPat, TsFnParam, TsParamProp,
    TsParamPropParam, TsThisParam, TsTypeAnn,
};
use rtc_swc::common::Spanned;

use crate::doc::{Doc, cat};
use crate::print::Printer;
use crate::print::list::{BRACES, Brackets, PARENS, SQUARE, listed};
use crate::source::{at, end, start};

/// A parameter of any kind of function.
#[derive(Clone, Copy)]
pub enum Arg<'a> {
    This(&'a TsThisParam),
    Param(&'a Param),
    Prop(&'a TsParamProp),
    Pat(&'a Pat),
    Type(&'a TsFnParam),
}

impl<'a> From<&'a ParamOrTsParamProp> for Arg<'a> {
    fn from(param: &'a ParamOrTsParamProp) -> Self {
        match param {
            ParamOrTsParamProp::TsParamProp(prop) => Self::Prop(prop),
            ParamOrTsParamProp::Param(param) => Self::Param(param),
        }
    }
}

impl Arg<'_> {
    fn place(self) -> (usize, usize) {
        match self {
            Self::This(this) => (start(this), end(this).max(after(this.type_ann.as_deref()))),
            Self::Param(param) => (start(param), pat_end(&param.pat).max(end(param))),
            Self::Prop(prop) => (start(prop), end(prop)),
            Self::Pat(pat) => (start(pat), pat_end(pat)),
            Self::Type(param) => (start(param), fn_param_end(param)),
        }
    }

    const fn is_rest(self) -> bool {
        matches!(
            self,
            Self::Param(Param { pat: Pat::Rest(_), .. }) | Self::Pat(Pat::Rest(_)) | Self::Type(TsFnParam::Rest(_))
        )
    }

    const fn is_object(self) -> bool {
        matches!(
            self,
            Self::Param(Param { pat: Pat::Object(_), .. })
                | Self::Pat(Pat::Object(_))
                | Self::Type(TsFnParam::Object(_))
        )
    }
}

fn after(ann: Option<&TsTypeAnn>) -> usize {
    ann.map_or(0, end)
}

/// Where a pattern ends, with its type.
pub fn pat_end(pat: &Pat) -> usize {
    let ann = match pat {
        Pat::Ident(ident) => ident.type_ann.as_deref(),
        Pat::Array(array) => array.type_ann.as_deref(),
        Pat::Rest(rest) => rest.type_ann.as_deref(),
        Pat::Object(object) => object.type_ann.as_deref(),
        _ => None,
    };
    end(pat).max(after(ann))
}

fn fn_param_end(param: &TsFnParam) -> usize {
    let ann = match param {
        TsFnParam::Ident(ident) => ident.type_ann.as_deref(),
        TsFnParam::Array(array) => array.type_ann.as_deref(),
        TsFnParam::Rest(rest) => rest.type_ann.as_deref(),
        TsFnParam::Object(object) => object.type_ann.as_deref(),
    };
    end(param).max(after(ann))
}

impl<'a> Printer<'a> {
    /// The parameters whose bracket opens after `from`.
    pub fn params(&mut self, params: Vec<Arg<'a>>, from: usize) -> Doc<'a> {
        let open = self.source.seek(from, b'(');
        let close = params.last().map_or(open + 1, |last| last.place().1);
        let close = self.source.closing(close);
        let lead = self.lead(open);
        let rest = params.last().is_some_and(|last| last.is_rest());
        let alone = params.len() == 1 && params[0].is_object();
        let mut items = self.items(params, close, Arg::place, Self::param);
        if alone && items.dangling.is_empty() && items.items[0].trail.is_nil() {
            let only = items.items.remove(0).doc;
            return cat(vec![lead, Doc::Text("("), only, Doc::Text(")")]);
        }
        cat(vec![lead, listed(if rest { PARENS.unended() } else { PARENS }, items)])
    }

    /// The parameters of an arrow function, which may have no brackets.
    pub fn arrow_params(&mut self, params: &'a [Pat], from: usize) -> Doc<'a> {
        let first = self.source.token(from);
        if self.source.text[first..].starts_with('(') {
            return self.params(params.iter().map(Arg::Pat).collect(), first);
        }
        let only = params.iter().map(|pat| self.pat(pat)).collect();
        cat(vec![Doc::Text("("), cat(only), Doc::Text(")")])
    }

    pub fn param(&mut self, param: Arg<'a>) -> Doc<'a> {
        match param {
            Arg::This(this) => cat(vec![Doc::Text("this"), self.type_ann(this.type_ann.as_deref())]),
            Arg::Param(param) => {
                let decorators = self.decorators(&param.decorators);
                cat(vec![decorators, self.pat(&param.pat)])
            }
            Arg::Prop(prop) => self.param_prop(prop),
            Arg::Pat(pat) => self.pat(pat),
            Arg::Type(TsFnParam::Ident(ident)) => self.binding(ident, false),
            Arg::Type(TsFnParam::Array(array)) => self.array_pat(array),
            Arg::Type(TsFnParam::Rest(rest)) => self.rest(rest),
            Arg::Type(TsFnParam::Object(object)) => self.object_pat(object),
        }
    }

    fn param_prop(&mut self, prop: &'a TsParamProp) -> Doc<'a> {
        let mut parts = vec![self.decorators(&prop.decorators)];
        parts.push(accessibility(prop.accessibility));
        parts.extend(prop.is_override.then_some(Doc::Text("override ")));
        parts.extend(prop.readonly.then_some(Doc::Text("readonly ")));
        parts.push(match &prop.param {
            TsParamPropParam::Ident(ident) => self.binding(ident, false),
            TsParamPropParam::Assign(assign) => {
                let left = self.pat(&assign.left);
                cat(vec![left, Doc::Text(" "), self.assigned("=", &assign.right)])
            }
        });
        cat(parts)
    }

    pub fn pat(&mut self, pat: &'a Pat) -> Doc<'a> {
        let lead = self.lead(start(pat));
        let doc = match pat {
            Pat::Ident(ident) => self.binding(ident, false),
            Pat::Array(array) => self.array_pat(array),
            Pat::Rest(rest) => self.rest(rest),
            Pat::Object(object) => self.object_pat(object),
            Pat::Assign(assign) => {
                let left = self.pat(&assign.left);
                cat(vec![left, Doc::Text(" "), self.assigned("=", &assign.right)])
            }
            Pat::Expr(expr) => self.expr(expr),
            Pat::Invalid(invalid) => Doc::Text(self.source.slice(invalid.span())),
        };
        cat(vec![lead, doc])
    }

    /// A name with its type; `definite` is for a variable that is used before it seems to have a value.
    pub fn binding(&mut self, ident: &'a BindingIdent, definite: bool) -> Doc<'a> {
        let mark = match (definite, ident.id.optional) {
            (true, _) => Doc::Text("!"),
            (false, true) => Doc::Text("?"),
            (false, false) => Doc::Nil,
        };
        cat(vec![self.ident(&ident.id), mark, self.type_ann(ident.type_ann.as_deref())])
    }

    fn rest(&mut self, rest: &'a RestPat) -> Doc<'a> {
        cat(vec![Doc::Text("..."), self.pat(&rest.arg), self.type_ann(rest.type_ann.as_deref())])
    }

    pub fn array_pat(&mut self, array: &'a ArrayPat) -> Doc<'a> {
        let open = at(array.span.lo) + 1;
        let close = array.elems.iter().rev().flatten().next().map_or(open, pat_end);
        let close = self.source.seek(close, b']');
        let brackets = if matches!(array.elems.last(), Some(Some(Pat::Rest(_)))) { SQUARE.unended() } else { SQUARE };
        let list = self.with_holes(brackets, &array.elems, open, close, |p| (start(p), pat_end(p)), Self::pat);
        self.pat_end(list, array.optional, array.type_ann.as_deref())
    }

    pub fn object_pat(&mut self, object: &'a ObjectPat) -> Doc<'a> {
        let close = object.props.last().map_or(at(object.span.lo) + 1, end);
        let close = self.source.closing(close);
        let rest = matches!(object.props.last(), Some(ObjectPatProp::Rest(_)));
        let brackets = if rest { BRACES.unended() } else { BRACES };
        let list = self.list(brackets, &object.props, close, |p| (start(p), end(p)), Self::pat_prop);
        self.pat_end(list, object.optional, object.type_ann.as_deref())
    }

    fn pat_end(&mut self, list: Doc<'a>, optional: bool, ann: Option<&'a TsTypeAnn>) -> Doc<'a> {
        cat(vec![list, if optional { Doc::Text("?") } else { Doc::Nil }, self.type_ann(ann)])
    }

    fn pat_prop(&mut self, prop: &'a ObjectPatProp) -> Doc<'a> {
        match prop {
            ObjectPatProp::KeyValue(pair) => {
                let key = self.prop_name(&pair.key);
                cat(vec![key, Doc::Text(": "), self.pat(&pair.value)])
            }
            ObjectPatProp::Assign(pair) => {
                let key = self.binding(&pair.key, false);
                let Some(value) = &pair.value else { return key };
                cat(vec![key, Doc::Text(" "), self.assigned("=", value)])
            }
            ObjectPatProp::Rest(rest) => self.rest(rest),
        }
    }

    /// A list that may lack items, between `open` and `close`.
    pub fn with_holes<T>(
        &mut self,
        brackets: Brackets,
        items: &'a [Option<T>],
        open: usize,
        close: usize,
        place: impl Fn(&T) -> (usize, usize),
        print: impl Fn(&mut Self, &'a T) -> Doc<'a>,
    ) -> Doc<'a> {
        let mut placed: Vec<(usize, usize, Option<&'a T>)> = Vec::with_capacity(items.len());
        let mut from = open;
        for item in items {
            let (start, end) = item.as_ref().map_or_else(|| (self.source.token(from), self.source.token(from)), &place);
            placed.push((start, end, item.as_ref()));
            from = self.source.after_comma(end);
        }
        let hole = matches!(items.last(), Some(None));
        let last = placed.last().map(|p| p.0);
        let brackets = if hole { brackets.unended() } else { brackets };
        self.list(
            brackets,
            placed,
            close,
            |(start, end, _)| (start, end),
            |printer, (start, _, item)| match item {
                Some(item) => print(printer, item),
                // The last comma of a list says that there is an item before it.
                None if hole && Some(start) == last => Doc::Text(","),
                None => Doc::Nil,
            },
        )
    }
}

/// The word of an accessibility.
pub const fn accessibility<'a>(accessibility: Option<rtc_swc::ast::Accessibility>) -> Doc<'a> {
    match accessibility {
        Some(rtc_swc::ast::Accessibility::Public) => Doc::Text("public "),
        Some(rtc_swc::ast::Accessibility::Protected) => Doc::Text("protected "),
        Some(rtc_swc::ast::Accessibility::Private) => Doc::Text("private "),
        None => Doc::Nil,
    }
}
