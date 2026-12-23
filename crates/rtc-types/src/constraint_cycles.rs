//! Type parameters whose constraint needs the parameter itself (007 T013, FR-001): TS2313 at the constraint. The base
//! of a constraint is reached through other parameters, unions, aliases, indexed accesses and the keys of a mapped
//! type; an object, an array or a `keyof` ends the search.

use std::collections::HashMap;
use std::sync::Arc;

use rtc_swc::ast::{Decl, Module, TsType, TsTypeAliasDecl, TsTypeParamDecl};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::type_env::{Bound, Env, bind, joined, lookup, plain_name};
use crate::walk::{Visit, walk_decl, walk_module, walk_type_params};

/// How deep the search follows constraints and aliases.
const MAX_DEPTH: usize = 60;

/// The aliases of a module, by name, and its lists of type parameters.
#[derive(Default)]
struct Declared<'a> {
    aliases: HashMap<&'a str, &'a TsTypeAliasDecl>,
    lists: Vec<&'a TsTypeParamDecl>,
}

impl<'a> Visit<'a> for Declared<'a> {
    fn decl(&mut self, decl: &'a Decl) {
        if let Decl::TsTypeAlias(alias) = decl {
            self.aliases.entry(&alias.id.sym).or_insert(alias.as_ref());
        }
        walk_decl(self, decl);
    }

    fn type_params(&mut self, params: &'a TsTypeParamDecl) {
        self.lists.push(params);
        walk_type_params(self, params);
    }
}

struct Constraints<'m, 'a> {
    aliases: &'m HashMap<&'a str, &'a TsTypeAliasDecl>,
    params: Vec<(&'a str, &'a TsType)>,
    /// The constraints being followed, by the parameter each is of.
    stack: Vec<(&'a str, Span)>,
    circular: Vec<(&'a str, Span)>,
    depth: usize,
}

impl<'a> Constraints<'_, 'a> {
    /// Follows the constraint `ty` of parameter `name`; one met again makes circular all those from it on.
    fn constraint(&mut self, name: &'a str, ty: &'a TsType, env: &Env<'a>) {
        let at = ty.span();
        if let Some(start) = self.stack.iter().position(|(_, own)| *own == at) {
            self.circular.extend(&self.stack[start..]);
            return;
        }
        self.stack.push((name, at));
        self.base(ty, env);
        self.stack.pop();
    }

    fn base(&mut self, ty: &'a TsType, env: &Env<'a>) {
        if self.depth >= MAX_DEPTH {
            return;
        }
        self.depth += 1;
        match ty {
            TsType::TsParenthesizedType(inner) => self.base(&inner.type_ann, env),
            TsType::TsUnionOrIntersectionType(ty) => joined(ty).iter().for_each(|member| self.base(member, env)),
            TsType::TsIndexedAccessType(access) => {
                self.base(&access.obj_type, env);
                self.base(&access.index_type, env);
            }
            TsType::TsMappedType(mapped) => {
                let keys = mapped.type_param.constraint.as_deref();
                if let Some(keys) = keys.filter(|keys| matches!(keys, TsType::TsTypeRef(_))) {
                    self.constraint(&mapped.type_param.name.sym, keys, env);
                }
            }
            TsType::TsTypeRef(reference) => {
                let Some(name) = plain_name(reference) else { return self.depth -= 1 };
                if let Some(bound) = lookup(env, name).cloned() {
                    if let Bound::Is(ty, within) = bound {
                        self.base(ty, &within);
                    }
                } else if let Some((name, constraint)) = self.params.iter().find(|(own, _)| *own == name).copied() {
                    self.constraint(name, constraint, env);
                } else if let Some(alias) = self.aliases.get(name).copied() {
                    let bound = bind(alias, reference, env).unwrap_or_default();
                    self.base(&alias.type_ann, &bound);
                }
            }
            _ => {}
        }
        self.depth -= 1;
    }
}

impl Checker {
    /// TS2313 at each constraint of a type parameter of `module` that needs its own parameter.
    pub(crate) fn check_constraint_cycles(&mut self, module: &Module) {
        let mut declared = Declared::default();
        walk_module(&mut declared, module);
        for params in declared.lists {
            self.check_constraints_of(params, &declared.aliases);
        }
    }

    fn check_constraints_of<'a>(
        &mut self,
        params: &'a TsTypeParamDecl,
        aliases: &HashMap<&'a str, &'a TsTypeAliasDecl>,
    ) {
        let constrained = params.params.iter().filter_map(|p| Some((&*p.name.sym, p.constraint.as_deref()?)));
        let mut walk =
            Constraints { aliases, params: constrained.collect(), stack: Vec::new(), circular: Vec::new(), depth: 0 };
        let env: Env<'a> = Arc::default();
        for (name, constraint) in walk.params.clone() {
            walk.constraint(name, constraint, &env);
        }
        for (name, at) in walk.circular {
            self.declared.circular_constraints.insert((self.file, at.lo));
            self.report_official(2313, at, format!("Type parameter '{name}' has a circular constraint."));
        }
    }
}
