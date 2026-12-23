//! What is wrong in an indexed access type `T["key"]` whose parts are known (007 FR-001): a key that names nothing there
//! (TS2339), one past the end of a tuple (TS2493), a `string` or a `number` where there is no index signature (TS2537)
//! and a type that is no key (TS2538). `indexed_types.rs` holds those that wait for a type parameter (TS2536).

use rtc_swc::ast::{Expr, MemberExpr, MemberProp, TsEntityName, TsIndexedAccessType, TsTypeQuery, TsTypeQueryExpr};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::codes;
use crate::intern::{Type, TypeId, well_known};
use crate::waiting_places::names_in;

impl Checker {
    /// Reports each key of `index` that `object` does not have, at the index of `access`.
    pub(crate) fn check_known_index(&mut self, object: TypeId, index: TypeId, access: &TsIndexedAccessType) {
        let is_open = |ty: TypeId| ty == well_known::ERROR || self.types.waits(ty);
        if is_open(object) || is_open(index) || object == well_known::NEVER || self.reads_substituted(access) {
            return;
        }
        let at = access.index_type.span();
        for key in self.types.members(index) {
            self.check_type_key(object, key, at);
        }
    }

    /// Whether `access` names a type parameter that something else stands for while its declaration is read again: what
    /// is wrong then is said of the declaration, or of the place that gives the type.
    fn reads_substituted(&self, access: &TsIndexedAccessType) -> bool {
        let given = self.deferred_params.iter().flatten().chain(&self.declared.substituted);
        let given: Vec<&String> = given.collect();
        !given.is_empty() && names_in(&[&access.obj_type, &access.index_type]).iter().any(|name| given.contains(&name))
    }

    fn check_type_key(&mut self, object: TypeId, key: TypeId, at: Span) {
        // An alias that needs itself has an error of its own.
        if matches!(self.opened(key), well_known::ERROR | well_known::NEVER) {
            return;
        }
        let names = self.literal_keys(key);
        if !names.is_empty() {
            for name in names {
                if !self.check_element_key(object, &name, at) && !self.has_type_key(object, &name) {
                    self.report_no_member(object, &name, at);
                }
            }
            return;
        }
        if self.has_signature_for(object, key) {
            return;
        }
        let shown = self.types.display(key);
        if matches!(self.types.get(key), Type::String | Type::Number | Type::Native(_)) {
            let object = self.types.display(object);
            let message = format!("Type '{object}' has no matching index signature for type '{shown}'.");
            return self.report_official(2537, at, message);
        }
        self.report_official(2538, at, format!("Type '{shown}' cannot be used as an index type."));
    }

    fn has_type_key(&mut self, object: TypeId, name: &str) -> bool {
        let object = self.opened(object);
        let nothing = [well_known::NULL, well_known::UNDEFINED, well_known::UNKNOWN];
        if self.types.members(object).iter().any(|member| nothing.contains(member)) {
            return false;
        }
        let is_place = name.parse::<f64>().is_ok();
        self.property(object, name).is_some() || (is_place && self.has_signature_for(object, well_known::NUMBER))
    }

    fn report_no_member(&mut self, object: TypeId, name: &str, at: Span) {
        let shown = self.types.display(object);
        self.report(codes::NO_PROPERTY, at, format!("Property '{name}' does not exist on type '{shown}'."));
    }

    /// `object[typeof symbol]`: the property that a constant with a symbol of its own names. While declarations are
    /// built the constant is not known yet.
    pub(crate) fn at_symbol(&mut self, object: TypeId, query: &TsTypeQuery) -> TypeId {
        let TsTypeQueryExpr::TsEntityName(entity) = &query.expr_name else { return well_known::ERROR };
        let Some(name) = self.symbol_key_name(&read_entity(entity)) else { return well_known::ERROR };
        if object == well_known::ERROR || self.types.waits(object) {
            return well_known::ERROR;
        }
        if self.has_type_key(object, &name) {
            let object = self.opened(object);
            return self.property(object, &name).unwrap_or(well_known::ERROR);
        }
        let message = "Type 'unique symbol' cannot be used as an index type.".to_owned();
        self.report_official(2538, query.span, message);
        well_known::ERROR
    }

    /// Whether every type of `object` takes any key of the type `key`: a list or a text takes a number.
    fn has_signature_for(&mut self, object: TypeId, key: TypeId) -> bool {
        let object = self.opened(object);
        let is_number = matches!(self.types.get(key), Type::Number | Type::Native(_));
        self.types.members(object).into_iter().all(|member| {
            let member = self.opened(member);
            let is_list = matches!(self.types.get(member), Type::Array { .. } | Type::Tuple { .. });
            (is_number && (is_list || self.types.get(member).is_text()))
                || self.indexed_by_signature(member, key).is_some()
        })
    }

    /// Reports the element `name` of a tuple, or of a union of tuples, that is past the end; whether `name` is the place
    /// of an element there.
    fn check_element_key(&mut self, object: TypeId, name: &str, at: Span) -> bool {
        let Ok(position) = name.parse::<f64>() else { return false };
        let opened = self.opened(object);
        let members: Vec<TypeId> = self.types.members(opened).into_iter().map(|member| self.opened(member)).collect();
        let mut lengths = Vec::new();
        for member in &members {
            let Type::Tuple { elements, shape, .. } = self.types.get(*member) else { return false };
            lengths.push(if shape.rest { None } else { Some(elements.len()) });
        }
        if position < 0.0 {
            self.report_official(2514, at, "A tuple type cannot be indexed with a negative value.".to_owned());
            return true;
        }
        let has = |length: &Option<usize>| {
            length.is_none_or(|length| position.fract() == 0.0 && (0..length).any(|place| place.to_string() == name))
        };
        if lengths.iter().any(has) {
            return true;
        }
        let shown = self.types.display(object);
        if let [Some(length)] = lengths.as_slice() {
            let message = format!("Tuple type '{shown}' of length '{length}' has no element at index '{name}'.");
            self.report_official(2493, at, message);
        } else {
            self.report_no_member(object, name, at);
        }
        true
    }
}

/// The expression that reads what `entity` names.
fn read_entity(entity: &TsEntityName) -> Expr {
    match entity {
        TsEntityName::Ident(name) => Expr::Ident(name.clone()),
        TsEntityName::TsQualifiedName(qualified) => Expr::Member(MemberExpr {
            span: qualified.span,
            obj: Box::new(read_entity(&qualified.left)),
            prop: MemberProp::Ident(qualified.right.clone()),
        }),
    }
}
