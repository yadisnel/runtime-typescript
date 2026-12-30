//! The aliases that are read again at each use, since they name themselves (007 FR-001).

use rtc_swc::ast::{TsType, TsTypeParamDecl};
use rtc_swc::common::{Span, Spanned};

use crate::binder::{Checker, DeferredAlias};
use crate::intern::{Type, TypeId, well_known};
use crate::type_order::Declared;

/// How many of them are read one inside another before the official compiler gives up (TS2589).
const MAX_DEPTH: usize = 50;

impl Checker {
    /// An alias with the type arguments `args`, written at `spans`: TS2314 or TS2707 when their number does not fit, and
    /// TS2344 for one that breaks its constraint.
    pub(crate) fn instantiate_alias(
        &mut self,
        alias: &DeferredAlias,
        args: &[TypeId],
        spans: &[Span],
        at: Span,
    ) -> TypeId {
        let params: Vec<_> = alias.params.iter().flat_map(|params| &params.params).collect();
        let names: Vec<String> = params.iter().map(|param| param.name.sym.to_string()).collect();
        let required = params.iter().take_while(|param| param.default.is_none()).count();
        if !self.takes_as_many(&alias.name, &names, (required, args.len()), at) {
            return well_known::ERROR;
        }
        // The arguments written in what is read again were checked where they are declared.
        if self.deferred_depth == 0 && !self.reads_again() {
            let before = self.diagnostics.len();
            for ((given, constraint), at) in args.iter().zip(self.alias_constraints(alias, args)).zip(spans) {
                if let Some(constraint) = constraint {
                    self.check_constraint(*given, constraint, *at);
                }
            }
            if self.diagnostics.len() > before {
                return well_known::ERROR;
            }
        }
        self.read_alias(alias, args, at)
    }

    /// The constraint of each type parameter of `alias`, with the types `args` for those it names.
    fn alias_constraints(&mut self, alias: &DeferredAlias, args: &[TypeId]) -> Vec<Option<TypeId>> {
        let Some(params) = &alias.params else { return Vec::new() };
        let found = std::mem::take(&mut self.diagnostics);
        let read = |checker: &mut Self| {
            checker.with_alias_arguments(Some(params), args, |c| {
                params.params.iter().map(|param| param.constraint.as_deref().map(|bound| c.resolve(bound))).collect()
            })
        };
        let constraints =
            if alias.module == self.file { read(self) } else { self.in_module(alias.module, read).unwrap_or_default() };
        self.diagnostics = found;
        constraints
    }

    /// An alias read again with its type arguments, in the scope of the module that declares it.
    fn read_alias(&mut self, alias: &DeferredAlias, args: &[TypeId], at: Span) -> TypeId {
        let key = (alias.module, alias.body.span().lo, args.to_vec());
        if let Some(done) = self.deferred_reads_done.get(&key) {
            return *done;
        }
        // A read of the same alias with the same arguments inside itself is a reference to what this one gives.
        let (reference, generic) = self.reference_to_alias(alias, args);
        self.deferred_reads_done.insert(key.clone(), reference);
        let ty = if alias.module == self.file {
            self.read_deferred(alias.params.as_ref(), &alias.body, args)
        } else {
            self.read_abroad(alias, args)
        };
        let ty = self.without_reference(alias, ty, reference, at);
        if self.deferred_depth == 0 && std::mem::take(&mut self.declared.places.is_endless) {
            self.report_endless(args, at);
        }
        self.types.set_generic_body(generic, ty);
        self.deferred_reads_done.insert(key, ty);
        ty
    }

    /// The type that stands for `alias` with the arguments `args` while it is read, and the generic that opens it.
    fn reference_to_alias(&mut self, alias: &DeferredAlias, args: &[TypeId]) -> (TypeId, u32) {
        let mut params: Vec<u32> = args.iter().flat_map(|ty| self.types.every_param(*ty)).collect();
        params.sort_unstable();
        params.dedup();
        let own = params.iter().map(|param| self.types.intern(Type::Param(*param))).collect();
        let shown: Vec<String> = args.iter().map(|ty| self.types.display(*ty)).collect();
        let shown = if shown.is_empty() { String::new() } else { format!("<{}>", shown.join(", ")) };
        let whole = format!("{}{shown}", alias.name);
        let generic = self.types.new_generic(if params.is_empty() { &whole } else { &alias.name }, params);
        self.types.places.derive(Declared::Generic(generic), &alias.name, (None, args));
        let reference = self.types.intern(Type::Instance { generic, args: own });
        self.types.set_name(reference, &whole);
        (reference, generic)
    }

    /// `ty`, what an alias read at `at` gives, without `reference`, itself. One that is nothing else has no end (TS2589).
    fn without_reference(&mut self, alias: &DeferredAlias, ty: TypeId, reference: TypeId, at: Span) -> TypeId {
        if ty == reference {
            // One without type parameters is TS2456, which `alias_cycles.rs` reports.
            if alias.params.is_none() {
                return well_known::ERROR;
            }
            self.report_endless(&[], at);
            return well_known::ERROR;
        }
        self.without(ty, &[reference])
    }

    /// An alias of another module, read among that module's names; its own errors are reported there.
    fn read_abroad(&mut self, alias: &DeferredAlias, args: &[TypeId]) -> TypeId {
        let found = std::mem::take(&mut self.diagnostics);
        let read = |checker: &mut Self| checker.read_deferred(alias.params.as_ref(), &alias.body, args);
        let ty = self.in_module(alias.module, read);
        self.diagnostics = found;
        ty.unwrap_or(well_known::ERROR)
    }

    /// An alias read again at a use: its type parameters bound to the arguments (or their defaults) in a scope of
    /// their own, and its body resolved there. A chain of such reads deeper than the official compiler allows is
    /// TS2589.
    fn read_deferred(&mut self, params: Option<&TsTypeParamDecl>, body: &TsType, args: &[TypeId]) -> TypeId {
        if self.deferred_depth >= MAX_DEPTH {
            self.declared.places.is_endless = true;
            return well_known::ERROR;
        }
        self.with_alias_arguments(params, args, |checker| checker.resolve(body))
    }

    /// Runs `read` with the type parameters `params` of an alias as the types `args`, or their defaults.
    fn with_alias_arguments<R>(
        &mut self,
        params: Option<&TsTypeParamDecl>,
        args: &[TypeId],
        read: impl FnOnce(&mut Self) -> R,
    ) -> R {
        self.deferred_depth += 1;
        self.push_scope();
        let names: Vec<String> = params.iter().flat_map(|p| &p.params).map(|p| p.name.sym.to_string()).collect();
        self.deferred_params.push(names);
        for (i, param) in params.iter().flat_map(|p| &p.params).enumerate() {
            let ty = match args.get(i) {
                Some(arg) => *arg,
                None => param.default.as_deref().map_or(well_known::UNKNOWN, |d| self.resolve(d)),
            };
            self.declare_type(&param.name.sym, ty);
        }
        let result = read(self);
        self.deferred_params.pop();
        self.pop_scope();
        self.deferred_depth -= 1;
        result
    }

    /// TS2589 for an alias read with `args` that has no end; what it gives for a type parameter is not known yet.
    pub(crate) fn report_endless(&mut self, args: &[TypeId], at: Span) {
        if !args.iter().any(|arg| self.types.waits(*arg)) {
            let message = "Type instantiation is excessively deep and possibly infinite.".to_owned();
            self.report_official(2589, at, message);
        }
    }
}
