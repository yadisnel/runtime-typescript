//! The array literals of a generic call whose elements tell a type parameter. As in the official compiler, the object
//! literals of such a list take the properties of the others before the parameter is inferred: `f([{ a: 1 }, {}])`
//! gives a list whose elements all have an `a`.

use rtc_swc::ast::{ArrayLit, Expr, Prop, PropOrSpread};
use rtc_swc::common::Span;

use crate::binder::Checker;
use crate::classes::prop_name;
use crate::flow::unparenthesized;
use crate::intern::{Type, TypeId};

impl Checker {
    /// The type that `check` gives to `argument`, whose parameter has the type `param` before the `type_params` are
    /// known.
    pub(crate) fn in_open_lists(
        &mut self,
        argument: &Expr,
        (param, type_params): (Option<TypeId>, &[u32]),
        check: impl FnOnce(&mut Self) -> TypeId,
    ) -> TypeId {
        let mut found = Vec::new();
        if let Some(param) = param {
            self.find_open_lists(argument, (param, type_params), &mut found);
        }
        let outer = std::mem::replace(&mut self.declared.open_lists, found);
        let ty = check(self);
        self.declared.open_lists = outer;
        ty
    }

    /// Whether the elements of `array` tell a type parameter of the call that is being read.
    pub(crate) fn is_open_list(&self, array: &ArrayLit) -> bool {
        self.declared.open_lists.contains(&array.span)
    }

    /// The `types` of `values`, the elements of a list that tells a type parameter, with their object literals joined.
    /// The context gives each one as `asked`.
    pub(crate) fn join_open(
        &mut self,
        values: &[(&Expr, TypeId)],
        types: Vec<TypeId>,
        asked: Option<TypeId>,
    ) -> Vec<TypeId> {
        let values: Vec<(&Expr, TypeId)> = values.iter().zip(types).map(|((expr, _), ty)| (*expr, ty)).collect();
        self.join_types(&values, None).into_iter().map(|ty| self.empty_as_object(ty, asked)).collect()
    }

    /// Adds to `found` the array literals of `expr`, which goes where a `wanted` is, whose elements are one of
    /// `type_params`.
    fn find_open_lists(&mut self, expr: &Expr, (wanted, type_params): (TypeId, &[u32]), found: &mut Vec<Span>) {
        match unparenthesized(expr) {
            Expr::Array(array) => {
                let context = self.array_context(wanted);
                let is_open =
                    |ty: TypeId| matches!(self.types.get(ty), Type::Param(param) if type_params.contains(param));
                if context.element.is_some_and(|element| self.types.members(element).into_iter().any(is_open)) {
                    found.push(array.span);
                }
                for (place, element) in array.elems.iter().enumerate() {
                    let Some(element) = element.as_ref().filter(|element| element.spread.is_none()) else { continue };
                    let Some(wanted) = context.at(place) else { continue };
                    self.find_open_lists(&element.expr, (wanted, type_params), found);
                }
            }
            Expr::Object(object) => {
                for prop in &object.props {
                    let PropOrSpread::Prop(prop) = prop else { continue };
                    let Prop::KeyValue(pair) = prop.as_ref() else { continue };
                    let Some(name) = prop_name(&pair.key) else { continue };
                    let Some(wanted) = self.contextual_property(wanted, &name) else { continue };
                    self.find_open_lists(&pair.value, (wanted, type_params), found);
                }
            }
            Expr::Cond(cond) => {
                self.find_open_lists(&cond.cons, (wanted, type_params), found);
                self.find_open_lists(&cond.alt, (wanted, type_params), found);
            }
            _ => {}
        }
    }
}
