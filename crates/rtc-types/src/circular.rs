//! Circular base types (007 T013, FR-001): an interface whose base type needs the interface itself is TS2310 at its
//! name. The base needs it when the interface's heritage names it again, directly or through other interfaces, or
//! through a type alias that reads the interface's members (`keyof I`, `I[K]`); a type argument alone does not
//! (`interface Tree extends Array<Tree>` is fine). A type alias on such a cycle is TS2456, and a mapped type of an
//! alias whose keys (`[K in keyof T]`) read the members of the interface the cycle passes through is TS2313 at its
//! `keyof T`.

use std::collections::HashMap;

use rtc_swc::ast::{Decl, Expr, TsEntityName, TsType, TsTypeOperatorOp, TsUnionOrIntersectionType};
use rtc_swc::common::Span;

use crate::binder::Checker;
use crate::check_decl::Hoisted;
use crate::walk::{Visit, walk_type};

/// A dependency of one declaration on a name: strong when resolving the declaration's base needs the named type's
/// members, weak when it only names it.
type Edge = (String, bool);

/// The names a type mentions, each marked strong inside `keyof` and the object of an indexed access.
struct Names {
    edges: Vec<Edge>,
    strong: usize,
}

impl<'a> Visit<'a> for Names {
    fn ts_type(&mut self, ty: &'a TsType) {
        match ty {
            TsType::TsTypeRef(reference) => {
                if let TsEntityName::Ident(name) = &reference.type_name {
                    self.edges.push((name.sym.to_string(), self.strong > 0));
                }
                walk_type(self, ty);
            }
            TsType::TsTypeOperator(operator) if operator.op == TsTypeOperatorOp::KeyOf => {
                self.strong += 1;
                walk_type(self, ty);
                self.strong -= 1;
            }
            TsType::TsIndexedAccessType(access) => {
                self.strong += 1;
                self.ts_type(&access.obj_type);
                self.strong -= 1;
                self.ts_type(&access.index_type);
            }
            // The keys a mapped type goes over are needed at once; their new names and the members, when they are read.
            TsType::TsMappedType(mapped) => {
                mapped.type_param.constraint.iter().for_each(|keys| self.ts_type(keys));
                let strong = std::mem::replace(&mut self.strong, 0);
                let inside = std::mem::take(&mut self.edges);
                mapped.name_type.iter().chain(&mapped.type_ann).for_each(|ty| self.ts_type(ty));
                let read_later = std::mem::replace(&mut self.edges, inside);
                self.edges.extend(read_later.into_iter().map(|(name, _)| (name, false)));
                self.strong = strong;
            }
            // What a conditional type's branches, an object type, a function type, an array or a tuple holds is
            // resolved only when it is read: a name there is never needed at once.
            TsType::TsConditionalType(_)
            | TsType::TsTypeLit(_)
            | TsType::TsFnOrConstructorType(_)
            | TsType::TsArrayType(_)
            | TsType::TsTupleType(_) => {
                let strong = std::mem::replace(&mut self.strong, 0);
                walk_type(self, ty);
                self.strong = strong;
            }
            _ => walk_type(self, ty),
        }
    }
}

/// The type parameters of the mapped types in `ty` whose keys are `keyof param`, with where their keys are written.
struct MappedKeys<'p> {
    param: &'p str,
    found: Vec<(String, Span)>,
}

impl<'a> Visit<'a> for MappedKeys<'_> {
    fn ts_type(&mut self, ty: &'a TsType) {
        if let TsType::TsMappedType(mapped) = ty
            && let Some(TsType::TsTypeOperator(operator)) = mapped.type_param.constraint.as_deref()
            && operator.op == TsTypeOperatorOp::KeyOf
            && matches!(operator.type_ann.as_ref(), TsType::TsTypeRef(r) if matches!(&r.type_name, TsEntityName::Ident(n) if *n.sym == *self.param))
        {
            self.found.push((mapped.type_param.name.sym.to_string(), operator.span));
        }
        walk_type(self, ty);
    }
}

/// The names `ty` mentions, strong inside `keyof` and indexed accesses, and strong everywhere when `strong`.
fn names_of(ty: &TsType, strong: bool) -> Vec<Edge> {
    let mut names = Names { edges: Vec::new(), strong: usize::from(strong) };
    names.ts_type(ty);
    names.edges
}

impl Checker {
    /// TS2310 at each interface of a list whose base type needs the interface itself.
    pub(crate) fn check_circular_bases(&mut self, items: &[Hoisted<'_>]) {
        let mut graph: HashMap<String, Vec<Edge>> = HashMap::new();
        // Which type parameters of each alias its body reads the members of (`keyof T`).
        let mut strong_params: HashMap<String, Vec<bool>> = HashMap::new();
        for item in items {
            let Hoisted::Decl(Decl::TsTypeAlias(alias)) = item else { continue };
            let edges = names_of(&alias.type_ann, false);
            let params = alias.type_params.iter().flat_map(|p| &p.params);
            let strong = params.map(|p| edges.iter().any(|(n, s)| *s && *n == *p.name.sym)).collect();
            strong_params.insert(alias.id.sym.to_string(), strong);
            graph.entry(alias.id.sym.to_string()).or_default().extend(edges);
        }
        let mut interfaces: Vec<(String, Span)> = Vec::new();
        // The aliases each interface reads the members of itself through, with the parameter it is given as.
        let mut through: Vec<(String, String, usize)> = Vec::new();
        for item in items {
            let Hoisted::Decl(Decl::TsInterface(interface)) = item else { continue };
            let edges = graph.entry(interface.id.sym.to_string()).or_default();
            for clause in &interface.extends {
                let base = match clause.expr.as_ref() {
                    Expr::Ident(base) => base.sym.to_string(),
                    _ => String::new(),
                };
                let strong = strong_params.get(&base).cloned().unwrap_or_default();
                for (i, arg) in clause.type_args.iter().flat_map(|a| &a.params).enumerate() {
                    let read = strong.get(i).copied().unwrap_or(false);
                    if read {
                        through.push((interface.id.sym.to_string(), base.clone(), i));
                    }
                    edges.extend(names_of(arg, read));
                }
                if !base.is_empty() {
                    edges.push((base, true));
                }
            }
            interfaces.push((interface.id.sym.to_string(), interface.id.span));
        }
        for (name, span) in interfaces {
            if needs_itself(&graph, &name) {
                let message = format!("Type '{name}' recursively references itself as a base type.");
                self.report_official(2310, span, message);
            }
        }
        self.report_circular_aliases(items, &graph, &through);
    }

    /// TS2456 at each alias on a cycle that reads its own members, and TS2313 at the keys of the mapped types of an
    /// alias a circular interface reads itself through.
    fn report_circular_aliases(
        &mut self,
        items: &[Hoisted<'_>],
        graph: &HashMap<String, Vec<Edge>>,
        through: &[(String, String, usize)],
    ) {
        for item in items {
            let Hoisted::Decl(Decl::TsTypeAlias(alias)) = item else { continue };
            let name = alias.id.sym.to_string();
            // An alias that repeats an import's name may mean the imported type.
            if needs_itself(graph, &name) || (is_itself(items, &name) && !self.imports_name(&name)) {
                self.report_numbered(
                    crate::codes::CIRCULAR,
                    2456,
                    alias.id.span,
                    format!("Type alias '{name}' circularly references itself."),
                );
            }
            let params: Vec<&rtc_swc::ast::TsTypeParam> = alias.type_params.iter().flat_map(|p| &p.params).collect();
            let circular =
                through.iter().filter(|(interface, base, _)| *base == name && needs_itself(graph, interface));
            for (_, _, i) in circular {
                let Some(param) = params.get(*i) else { continue };
                let mut keys = MappedKeys { param: &param.name.sym, found: Vec::new() };
                keys.ts_type(&alias.type_ann);
                for (key, span) in keys.found {
                    self.report_official(2313, span, format!("Type parameter '{key}' has a circular constraint."));
                }
            }
        }
    }
}

/// Whether following the dependencies of `start` comes back to it along a path with a strong edge.
fn needs_itself(graph: &HashMap<String, Vec<Edge>>, start: &str) -> bool {
    // A search over (name, whether a strong edge was taken), so a weak loop does not hide a strong one.
    let mut seen: Vec<(String, bool)> = Vec::new();
    let mut pending: Vec<(String, bool)> = vec![(start.to_owned(), false)];
    while let Some((name, strong)) = pending.pop() {
        for (next, edge_strong) in graph.get(&name).into_iter().flatten() {
            let reached = strong || *edge_strong;
            if next == start && reached {
                return true;
            }
            let state = (next.clone(), reached);
            if !seen.contains(&state) {
                seen.push(state.clone());
                pending.push(state);
            }
        }
    }
    false
}

/// The aliases a type is made of at once: itself, or the members of a union or an intersection.
pub(crate) fn made_of<'a>(ty: &'a TsType, out: &mut Vec<&'a str>) {
    match ty {
        TsType::TsTypeRef(reference) => {
            if let TsEntityName::Ident(name) = &reference.type_name {
                out.push(&name.sym);
            }
        }
        TsType::TsParenthesizedType(inner) => made_of(&inner.type_ann, out),
        TsType::TsUnionOrIntersectionType(joined) => {
            let members = match joined {
                TsUnionOrIntersectionType::TsUnionType(union) => &union.types,
                TsUnionOrIntersectionType::TsIntersectionType(intersection) => &intersection.types,
            };
            for member in members {
                made_of(member, out);
            }
        }
        _ => {}
    }
}

/// Whether the alias `start` is made of itself, directly or through other aliases (`type T = T | number`).
fn is_itself(items: &[Hoisted<'_>], start: &str) -> bool {
    let body = |name: &str| {
        items.iter().find_map(|item| match item {
            Hoisted::Decl(Decl::TsTypeAlias(alias)) if *alias.id.sym == *name => Some(alias.type_ann.as_ref()),
            _ => None,
        })
    };
    let mut seen: Vec<&str> = Vec::new();
    let mut pending: Vec<&str> = vec![start];
    while let Some(ty) = pending.pop().and_then(body) {
        let mut parts = Vec::new();
        made_of(ty, &mut parts);
        for part in parts {
            if part == start {
                return true;
            }
            if !seen.contains(&part) && body(part).is_some() {
                seen.push(part);
                pending.push(part);
            }
        }
    }
    false
}
