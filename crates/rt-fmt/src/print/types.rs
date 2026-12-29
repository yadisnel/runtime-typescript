//! Types.

use rtc_swc::ast::{
    Expr, Pat, TruePlusMinus, TsConditionalType, TsConstructorType, TsEntityName, TsFnOrConstructorType, TsFnType,
    TsImportType, TsLit, TsMappedType, TsThisTypeOrIdent, TsTupleElement, TsTupleType, TsType, TsTypeAnn, TsTypeLit,
    TsTypeParam, TsTypeParamDecl, TsTypePredicate, TsTypeQuery, TsTypeQueryExpr, TsUnionOrIntersectionType,
};
use rtc_swc::common::Spanned;

use crate::doc::{Doc, cat, group, indent};
use crate::print::Printer;
use crate::print::list::{ANGLE, MEMBERS, SQUARE};
use crate::print::literal::Hole;
use crate::print::pat::Arg;
use crate::source::{at, end, start};

/// Whether a type has its own brackets, so that a union of it needs no line for each member.
const fn bracketed(ty: &TsType) -> bool {
    matches!(ty, TsType::TsTypeLit(_) | TsType::TsMappedType(_) | TsType::TsTupleType(_))
}

impl<'a> Printer<'a> {
    pub fn type_ann(&mut self, ann: Option<&'a TsTypeAnn>) -> Doc<'a> {
        ann.map_or(Doc::Nil, |ann| cat(vec![Doc::Text(": "), self.ty(&ann.type_ann)]))
    }

    pub fn ty(&mut self, ty: &'a TsType) -> Doc<'a> {
        let lead = self.lead(start(ty));
        let doc = match ty {
            TsType::TsFnOrConstructorType(TsFnOrConstructorType::TsFnType(function)) => self.fn_type(function),
            TsType::TsFnOrConstructorType(TsFnOrConstructorType::TsConstructorType(ctor)) => self.ctor_type(ctor),
            TsType::TsTypeRef(reference) => {
                let name = self.entity(&reference.type_name);
                cat(vec![name, self.type_args(reference.type_params.as_deref())])
            }
            TsType::TsTypeQuery(query) => self.type_query(query),
            TsType::TsTypeLit(literal) => self.type_literal(literal),
            TsType::TsArrayType(array) => cat(vec![self.ty(&array.elem_type), Doc::Text("[]")]),
            TsType::TsTupleType(tuple) => self.tuple(tuple),
            TsType::TsOptionalType(optional) => cat(vec![self.ty(&optional.type_ann), Doc::Text("?")]),
            TsType::TsRestType(rest) => cat(vec![Doc::Text("..."), self.ty(&rest.type_ann)]),
            TsType::TsUnionOrIntersectionType(TsUnionOrIntersectionType::TsUnionType(union)) => {
                self.alternatives(&union.types, "| ")
            }
            TsType::TsUnionOrIntersectionType(TsUnionOrIntersectionType::TsIntersectionType(all)) => {
                self.alternatives(&all.types, "& ")
            }
            TsType::TsConditionalType(cond) => self.conditional(cond),
            TsType::TsInferType(infer) => cat(vec![Doc::Text("infer "), self.type_param(&infer.type_param)]),
            TsType::TsParenthesizedType(paren) => {
                let inner = self.ty(&paren.type_ann);
                cat(vec![Doc::Text("("), inner, self.tail(at(paren.span.hi) - 1), Doc::Text(")")])
            }
            TsType::TsTypeOperator(operator) => {
                cat(vec![Doc::Text(operator.op.as_str()), Doc::Text(" "), self.ty(&operator.type_ann)])
            }
            TsType::TsIndexedAccessType(access) => {
                let object = self.ty(&access.obj_type);
                cat(vec![object, Doc::Text("["), self.ty(&access.index_type), Doc::Text("]")])
            }
            TsType::TsMappedType(mapped) => self.mapped(mapped),
            TsType::TsLitType(literal) => match &literal.lit {
                // The sign of a number is outside its literal.
                TsLit::Number(_) | TsLit::BigInt(_) | TsLit::Bool(_) => Doc::Text(self.source.slice(literal.span)),
                other => self.literal_type(other),
            },
            TsType::TsTypePredicate(predicate) => self.predicate(predicate),
            TsType::TsImportType(import) => self.import_type(import),
            TsType::TsKeywordType(_) | TsType::TsThisType(_) => Doc::Text(self.source.slice(ty.span())),
        };
        cat(vec![lead, doc])
    }

    fn literal_type(&mut self, literal: &'a TsLit) -> Doc<'a> {
        match literal {
            TsLit::Str(str) => self.string(str),
            TsLit::Tpl(tpl) => {
                let holes: Vec<Hole<'a>> = tpl.types.iter().map(|t| Hole::Type(t)).collect();
                self.template(tpl.span, &tpl.quasis, &holes)
            }
            TsLit::Bool(_) | TsLit::Number(_) | TsLit::BigInt(_) => Doc::Nil,
        }
    }

    fn fn_type(&mut self, function: &'a TsFnType) -> Doc<'a> {
        let types = self.type_params(function.type_params.as_deref());
        let from = function.type_params.as_ref().map_or(at(function.span.lo), |t| end(t.as_ref()));
        let params = self.params(function.params.iter().map(Arg::Type).collect(), from);
        cat(vec![types, params, Doc::Text(" => "), self.ty(&function.type_ann.type_ann)])
    }

    fn ctor_type(&mut self, ctor: &'a TsConstructorType) -> Doc<'a> {
        let word = Doc::Text(if ctor.is_abstract { "abstract new " } else { "new " });
        let types = self.type_params(ctor.type_params.as_deref());
        let from = ctor.type_params.as_ref().map_or(at(ctor.span.lo), |t| end(t.as_ref()));
        let params = self.params(ctor.params.iter().map(Arg::Type).collect(), from);
        cat(vec![word, types, params, Doc::Text(" => "), self.ty(&ctor.type_ann.type_ann)])
    }

    pub fn entity(&mut self, name: &'a TsEntityName) -> Doc<'a> {
        match name {
            TsEntityName::Ident(ident) => self.ident(ident),
            TsEntityName::TsQualifiedName(name) => {
                let left = self.entity(&name.left);
                let lead = self.lead(start(&name.right));
                cat(vec![left, Doc::Text("."), lead, self.name(name.right.span, &name.right.sym)])
            }
        }
    }

    fn type_query(&mut self, query: &'a TsTypeQuery) -> Doc<'a> {
        let lead = self.lead(start(&query.expr_name));
        let name = match &query.expr_name {
            TsTypeQueryExpr::TsEntityName(name) => self.entity(name),
            TsTypeQueryExpr::Import(import) => self.import_type(import),
        };
        cat(vec![Doc::Text("typeof "), lead, name, self.type_args(query.type_args.as_deref())])
    }

    fn import_type(&mut self, import: &'a TsImportType) -> Doc<'a> {
        let mut parts = vec![Doc::Text("import("), self.lead(start(&import.arg)), self.string(&import.arg)];
        if let Some(options) = &import.attributes {
            let word = self.source.seek(end(&import.arg), b'{') + 1;
            let word = self.source.token(word);
            let word = if self.source.text[word..].starts_with("assert") { "assert" } else { "with" };
            let with = self.object(&options.with);
            parts.extend([Doc::Text(", { "), Doc::Text(word), Doc::Text(": "), with, Doc::Text(" }")]);
        }
        parts.push(Doc::Text(")"));
        if let Some(name) = &import.qualifier {
            parts.extend([Doc::Text("."), self.entity(name)]);
        }
        parts.push(self.type_args(import.type_args.as_deref()));
        cat(parts)
    }

    fn type_literal(&mut self, literal: &'a TsTypeLit) -> Doc<'a> {
        let close = at(literal.span.hi) - 1;
        self.list(MEMBERS, &literal.members, close, |m| (start(m), end(m)), Self::type_element)
    }

    fn tuple(&mut self, tuple: &'a TsTupleType) -> Doc<'a> {
        let close = at(tuple.span.hi) - 1;
        self.list(SQUARE, &tuple.elem_types, close, |e| (start(e), end(e)), Self::tuple_element)
    }

    fn tuple_element(&mut self, element: &'a TsTupleElement) -> Doc<'a> {
        let label = match &element.label {
            Some(label) => {
                let label = match label {
                    Pat::Rest(rest) => cat(vec![Doc::Text("..."), self.pat(&rest.arg)]),
                    other => self.pat(other),
                };
                cat(vec![label, Doc::Text(": ")])
            }
            None => Doc::Nil,
        };
        cat(vec![label, self.ty(&element.ty)])
    }

    /// The members of a union or of an intersection, on one line or each on its own.
    fn alternatives(&mut self, types: &'a [Box<TsType>], mark: &'static str) -> Doc<'a> {
        let mut parts = Vec::new();
        let objects = types.iter().filter(|ty| bracketed(ty)).count();
        let commented = self.commented(types.last().map_or(0, |last| start(last.as_ref())));
        for (at, ty) in types.iter().enumerate() {
            let ty = self.ty(ty);
            match at {
                0 => parts.push(ty),
                _ => parts.extend([Doc::Line, Doc::Text(mark), indent(ty)]),
            }
        }
        if objects > 0 && types.len() - objects <= 1 && !commented {
            let flat = parts.into_iter().map(|part| if matches!(part, Doc::Line) { Doc::Text(" ") } else { part });
            return cat(flat.collect());
        }
        group(indent(cat([vec![Doc::Soft, Doc::Either(mark, "")], parts].concat())))
    }

    fn conditional(&mut self, cond: &'a TsConditionalType) -> Doc<'a> {
        let mut cond = cond;
        let head = self.extends(cond);
        let mut parts = Vec::new();
        loop {
            parts.extend([Doc::Line, Doc::Text("? "), indent(self.ty(&cond.true_type)), Doc::Line, Doc::Text(": ")]);
            let TsType::TsConditionalType(next) = cond.false_type.as_ref() else { break };
            let lead = self.lead(start(next));
            parts.extend([lead, self.extends(next)]);
            cond = next;
        }
        parts.push(indent(self.ty(&cond.false_type)));
        group(cat(vec![head, indent(cat(parts))]))
    }

    fn extends(&mut self, cond: &'a TsConditionalType) -> Doc<'a> {
        cat(vec![self.ty(&cond.check_type), Doc::Text(" extends "), self.ty(&cond.extends_type)])
    }

    fn mapped(&mut self, mapped: &'a TsMappedType) -> Doc<'a> {
        let open = at(mapped.span.lo);
        let lead = self.lead(self.source.token(open + 1));
        let sign = |mark: Option<TruePlusMinus>| match mark {
            Some(TruePlusMinus::Plus) => Doc::Text("+"),
            Some(TruePlusMinus::Minus) => Doc::Text("-"),
            _ => Doc::Nil,
        };
        let when = |mark: Option<TruePlusMinus>, word| if mark.is_some() { Doc::Text(word) } else { Doc::Nil };
        let param = &mapped.type_param;
        let mut parts = vec![Doc::Line, lead, sign(mapped.readonly), when(mapped.readonly, "readonly ")];
        parts.extend([Doc::Text("["), self.ident(&param.name), Doc::Text(" in ")]);
        parts.push(param.constraint.as_ref().map_or(Doc::Nil, |c| self.ty(c)));
        if let Some(name) = &mapped.name_type {
            parts.extend([Doc::Text(" as "), self.ty(name)]);
        }
        parts.extend([Doc::Text("]"), sign(mapped.optional), when(mapped.optional, "?")]);
        if let Some(ty) = &mapped.type_ann {
            parts.extend([Doc::Text(": "), self.ty(ty)]);
        }
        parts.extend([Doc::Either(";", ""), self.tail(at(mapped.span.hi) - 1)]);
        group(cat(vec![Doc::Text("{"), indent(cat(parts)), Doc::Line, Doc::Text("}")]))
    }

    fn predicate(&mut self, predicate: &'a TsTypePredicate) -> Doc<'a> {
        let asserts = if predicate.asserts { Doc::Text("asserts ") } else { Doc::Nil };
        let lead = self.lead(start(&predicate.param_name));
        let name = match &predicate.param_name {
            TsThisTypeOrIdent::TsThisType(_) => Doc::Text("this"),
            TsThisTypeOrIdent::Ident(ident) => self.ident(ident),
        };
        let ty =
            predicate.type_ann.as_ref().map_or(Doc::Nil, |ann| cat(vec![Doc::Text(" is "), self.ty(&ann.type_ann)]));
        cat(vec![asserts, lead, name, ty])
    }

    /// The type arguments of a reference or of a call: the grammar has no comma after the last one.
    pub fn types_between(&mut self, types: &'a [Box<TsType>], close: usize) -> Doc<'a> {
        self.list(ANGLE.unended(), types, close, |t| (start(t.as_ref()), end(t.as_ref())), |p, t| p.angled(t))
    }

    /// A type after `<`: two of them together are another operator.
    pub fn angled(&mut self, ty: &'a TsType) -> Doc<'a> {
        let doubled = !self.commented(start(ty)) && self.source.text[start(ty)..].starts_with('<');
        cat(vec![if doubled { Doc::Text(" ") } else { Doc::Nil }, self.ty(ty)])
    }

    pub fn type_params(&mut self, params: Option<&'a TsTypeParamDecl>) -> Doc<'a> {
        let Some(params) = params else { return Doc::Nil };
        self.list(ANGLE, &params.params, at(params.span.hi) - 1, |p| (start(p), end(p)), Self::type_param)
    }

    /// The type parameters of an arrow function: in a file with elements, `<T>` alone would start one.
    pub fn arrow_type_params(&mut self, params: &'a TsTypeParamDecl) -> Doc<'a> {
        match params.params.as_slice() {
            [only] if self.source.tsx && only.constraint.is_none() => {
                let close = at(params.span.hi) - 1;
                let lead = self.lead(start(only));
                cat(vec![Doc::Text("<"), lead, self.type_param(only), self.tail(close), Doc::Text(",>")])
            }
            _ => self.type_params(Some(params)),
        }
    }

    fn type_param(&mut self, param: &'a TsTypeParam) -> Doc<'a> {
        let mut parts = Vec::new();
        for (holds, word) in [(param.is_const, "const "), (param.is_in, "in "), (param.is_out, "out ")] {
            parts.extend(holds.then_some(Doc::Text(word)));
        }
        parts.extend([self.lead(start(&param.name)), self.ident(&param.name)]);
        if let Some(constraint) = &param.constraint {
            parts.extend([Doc::Text(" extends "), self.ty(constraint)]);
        }
        if let Some(default) = &param.default {
            parts.extend([Doc::Text(" = "), self.ty(default)]);
        }
        cat(parts)
    }

    /// The name of a member of a type.
    pub fn type_key(&mut self, key: &'a Expr, computed: bool) -> Doc<'a> {
        if !computed {
            return self.expr(key);
        }
        let close = self.source.token(end(key));
        self.computed(key, close)
    }
}
