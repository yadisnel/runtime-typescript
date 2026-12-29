//! The type a destructured parameter takes from its own pattern when neither an annotation, nor a context, nor a default
//! gives it one: `[a, b]` is `[any, any]` and `{ a, b = 1 }` is `{ a: any; b?: any }`.

use rtc_swc::ast::{ArrayPat, ObjectPat, ObjectPatProp, Pat};

use crate::binder::Checker;
use crate::intern::{Parameter, Property, TypeId, well_known};
use crate::tuples::TupleShape;

impl Checker {
    /// `param`, declared by `pat` without a context, with the type the pattern gives it when nothing else does.
    pub(crate) fn shaped_parameter(&mut self, pat: &Pat, param: Parameter) -> Parameter {
        if param.ty != well_known::ERROR || crate::check_decl::annotated(pat) {
            return param;
        }
        let pattern = if let Pat::Rest(rest) = pat { &*rest.arg } else { pat };
        Parameter { ty: self.pattern_shape(pattern), ..param }
    }

    fn pattern_shape(&mut self, pat: &Pat) -> TypeId {
        match pat {
            Pat::Array(array) => self.array_shape(array),
            Pat::Object(object) => self.object_shape(object),
            _ => well_known::ERROR,
        }
    }

    /// The elements after the last one that needs a value may be missing.
    fn array_shape(&mut self, array: &ArrayPat) -> TypeId {
        let rest = matches!(array.elems.last(), Some(Some(Pat::Rest(_))));
        let named = array.elems.len() - usize::from(rest);
        if named == 0 {
            return well_known::ERROR;
        }
        let needs = |element: &Option<Pat>| element.as_ref().is_some_and(|pat| !matches!(pat, Pat::Assign(_)));
        let needed = array.elems[..named].iter().rposition(needs).map_or(0, |last| last + 1);
        let elements =
            array.elems.iter().map(|pat| pat.as_ref().map_or(well_known::ERROR, |pat| self.pattern_shape(pat)));
        let elements = elements.collect();
        self.types.tuple(elements, false, TupleShape { optional: named - needed, rest, ending: None })
    }

    /// A pattern with a rest or with a computed key takes any object.
    fn object_shape(&mut self, object: &ObjectPat) -> TypeId {
        let mut properties = Vec::new();
        for prop in &object.props {
            let (name, ty, optional) = match prop {
                ObjectPatProp::KeyValue(kv) => {
                    let name = crate::classes::prop_name(&kv.key);
                    (name, self.pattern_shape(&kv.value), matches!(&*kv.value, Pat::Assign(_)))
                }
                ObjectPatProp::Assign(assign) => {
                    (Some(assign.key.id.sym.to_string()), well_known::ERROR, assign.value.is_some())
                }
                ObjectPatProp::Rest(_) => return well_known::ERROR,
            };
            let Some(name) = name else { return well_known::ERROR };
            properties.push(Property { optional, ..Property::new(name, ty) });
        }
        self.types.object(properties, Vec::new())
    }
}
