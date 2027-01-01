//! The objects that take the fields of others: `{ ...source }` and the rest of an object pattern.

use rtc_analysis::escape::ops::AllocationKind;
use rtc_analysis::model::key_name;
use rtc_analysis::shapes::GETTER;
use rtc_analysis::validated::is_primitive;
use rtc_ir::{Type, Value};
use rtc_swc::ast::{Expr, ObjectLit, Prop, PropOrSpread, RestPat};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::{Place, Property, TypeId};

use crate::building::Building;
use crate::classes::Member;
use crate::context::{FunctionCx, Lower};
use crate::dispatch::Holders;
use crate::integers::is_number;

/// The names that a copy leaves out, or that what follows a spread in its literal writes.
#[derive(Debug, Default)]
struct Later {
    /// Those that the pattern of a rest names. Its object may have a place for one of them, since a function that takes
    /// it may read an optional property with that name.
    named: Vec<String>,
    /// Those of the properties written one by one, which replace whatever a spread copied.
    written: Vec<String>,
    /// Those that the type of a later spread always has.
    spread: Vec<String>,
}

/// What follows a copied property in the literal.
#[derive(Clone, Copy, Debug)]
struct Fate {
    /// A property written there replaces it.
    is_written: bool,
    /// The type of a later spread always has it.
    is_spread: bool,
}

impl FunctionCx<'_, '_> {
    /// Copies to the object the fields it has in common with `source`, but for those that `later` replaces.
    fn copy(
        &mut self,
        (building, later): (&Building, &Later),
        source: Value,
        receivers: &[TypeId],
        span: Span,
    ) -> Lower<()> {
        for (name, ..) in building.fields.iter().filter(|(name, _)| !later.named.contains(name)) {
            let properties = self.cx.properties(receivers, name);
            let is_written = later.written.contains(name);
            if !properties.is_empty() && properties.iter().all(|p| p.place == Place::SetOnly) {
                if is_written {
                    continue;
                }
                let undefined = self.undefined();
                self.put(building, name, undefined, span)?;
                continue;
            }
            let fate = Fate { is_written, is_spread: later.spread.contains(name) };
            if !properties.is_empty() && properties.iter().all(|p| p.place != Place::Prototype) {
                let getters = self.holders(source, receivers, Member::getter(name));
                if !getters.classes.is_empty() {
                    self.copy_given(building, (source, &getters), (receivers, name, span), fate)?;
                    continue;
                }
            }
            // A method is not a field of its object, so there is nothing to copy.
            if properties.is_empty()
                || self
                    .cx
                    .shapes()
                    .places(&self.cx.admitted(receivers), &[name, &format!("{GETTER}{name}")])
                    .0
                    .is_empty()
            {
                continue;
            }
            self.copy_held(building, source, (receivers, name, span), fate)?;
        }
        Ok(())
    }

    /// Copies the property `name` of `source`, which the getter of its class gives for the classes of `getters`. An
    /// interface says that its objects have the property, and not that a class may give it.
    fn copy_given(
        &mut self,
        building: &Building,
        (source, getters): (Value, &Holders),
        (receivers, name, span): (&[TypeId], &str, Span),
        fate: Fate,
    ) -> Lower<()> {
        let Some(ty) = self.property_type(receivers, name, span)? else { return Ok(()) };
        self.by_class(
            source,
            getters,
            (&Type::Undefined, span),
            |f, class| {
                let value = f.invoke(source, (class, Member::getter(name)), &[], (&ty, span))?;
                f.copy_value(building, value, (receivers, name, span), fate)?;
                Ok(f.undefined())
            },
            |f| {
                f.copy_held(building, source, (receivers, name, span), fate)?;
                Ok(f.undefined())
            },
        )?;
        Ok(())
    }

    /// Copies the field `name` of `source`, where it has it.
    fn copy_held(
        &mut self,
        building: &Building,
        source: Value,
        (receivers, name, span): (&[TypeId], &str, Span),
        fate: Fate,
    ) -> Lower<()> {
        self.when_present(source, (receivers, name, span), |f, value| {
            f.copy_value(building, value, (receivers, name, span), fate)
        })
    }

    /// Puts in the copy the `value` of the property `name` of an object of one of the types `receivers`.
    fn copy_value(
        &mut self,
        building: &Building,
        value: Value,
        (receivers, name, span): (&[TypeId], &str, Span),
        fate: Fate,
    ) -> Lower<()> {
        let field = building.fields.iter().find(|(own, _)| own == name).map(|(_, ty)| ty.clone());
        // The getter of the source, if it has one, has run: nothing else is left of a value that is replaced.
        if fate.is_written || (fate.is_spread && !self.fits_field(value, field.as_ref())) {
            return Ok(());
        }
        match self.of_source(value, (receivers, name, span), field.as_ref())? {
            Some(value) => self.put(building, name, value, span),
            None => Ok(()),
        }
    }

    /// Whether a place of type `field` takes `value` whatever it is.
    fn fits_field(&self, value: Value, field: Option<&Type>) -> bool {
        field.is_none_or(|field| self.cx.members(&self.ty(value)).iter().all(|member| self.cx.fits(member, field)))
    }

    /// The names that `later`, what follows a spread in the literal that makes `building`, writes.
    fn written_later(&self, building: &Building, later: &[PropOrSpread]) -> Lower<Later> {
        let mut names = Later::default();
        for prop in later {
            match prop {
                PropOrSpread::Spread(spread) => {
                    let members = self.cx.type_members(self.checked(&spread.expr)?);
                    let is_always_copied = |name: &str| members.iter().all(|member| self.always_copies(*member, name));
                    let copied = building.fields.iter().map(|(name, _)| name).filter(|name| is_always_copied(name));
                    names.spread.extend(copied.cloned());
                }
                PropOrSpread::Prop(prop) => {
                    let key = match prop.as_ref() {
                        Prop::Shorthand(name) => Some(name.sym.to_string()),
                        Prop::KeyValue(pair) => key_name(self.cx.shared.model, self.cx.file, &pair.key),
                        Prop::Method(method) => key_name(self.cx.shared.model, self.cx.file, &method.key),
                        Prop::Getter(_) | Prop::Setter(_) | Prop::Assign(_) => None,
                    };
                    names.written.extend(key);
                }
            }
        }
        Ok(names)
    }

    /// Whether a spread of a value of type `ty` always copies the property `name`.
    fn always_copies(&self, ty: TypeId, name: &str) -> bool {
        let is_copied = |p: &Property| !p.optional && !matches!(p.place, Place::Prototype | Place::SetOnly);
        self.cx.properties(&[ty], name).iter().any(is_copied)
    }

    /// The `value` of the property `name` of an object seen as `receivers`, for a place of type `field`. An object of another
    /// type may be behind them, since TypeScript lets one without an optional property pass for one that has it, and its
    /// property may be of a type that they do not say: the program throws then. None when it always does.
    fn of_source(
        &mut self,
        value: Value,
        (receivers, name, span): (&[TypeId], &str, Span),
        field: Option<&Type>,
    ) -> Lower<Option<Value>> {
        let members = self.cx.members(&self.ty(value));
        let fits = |f: &Self, ty: &Type| members.iter().filter(|m| f.cx.fits(m, ty)).cloned().collect::<Vec<_>>();
        if field.is_none_or(|field| fits(self, field).len() == members.len()) {
            return Ok(Some(value));
        }
        // An `undefined` that nobody declares goes only where the place takes one.
        let takes_undefined = field.is_some_and(|field| self.cx.members(field).contains(&Type::Undefined));
        let mut declared = if takes_undefined { vec![Type::Undefined] } else { Vec::new() };
        // What a literal took from the ones beside it is not in its value.
        for property in self.cx.properties(receivers, name).iter().filter(|p| p.place != Place::Absent) {
            declared.push(self.cx.value_type(property.ty, span)?);
        }
        let declared = self.cx.union(&declared);
        let kept = fits(self, &declared);
        if kept.len() == members.len() {
            return Ok(Some(value));
        }
        if kept.is_empty() {
            self.wrong_property(name);
            return Ok(None);
        }
        let is_said = self.holds(value, |member| kept.contains(member));
        let (yes, no) = (self.body.block(), self.body.block());
        self.body.branch(is_said, yes, no);
        self.body.go_to(no);
        self.wrong_property(name);
        self.body.go_to(yes);
        let kept = self.cx.union(&kept);
        self.convert(value, &kept, span).map(Some)
    }

    /// What the rest of an object pattern gives: a new object with the fields that the pattern, which has `named`, does
    /// not name.
    pub fn object_rest(
        &mut self,
        source: Value,
        receivers: &[TypeId],
        (rest, named): (&RestPat, Vec<String>),
    ) -> Lower<Value> {
        let building = self.build(self.made_by_rest(rest), (AllocationKind::Object, rest.span))?;
        self.copy((&building, &Later { named, ..Later::default() }), source, receivers, rest.span)?;
        Ok(self.cast(building.object, &Type::Ptr))
    }

    /// Copies the fields of `source` where it is an object: `null`, `undefined` and the primitives have none with a name.
    /// Any of them may be behind an interface whose properties are all optional.
    fn spread(&mut self, building: (&Building, &Later), source: Value, receivers: &[TypeId], span: Span) -> Lower<()> {
        match self.ty(source) {
            Type::Ptr => self.copy(building, source, receivers, span),
            Type::Null | Type::Undefined | Type::I1 | Type::Symbol | Type::BigInt => Ok(()),
            ty if is_number(&ty) => Ok(()),
            // The characters of a string are its fields, with their places as names.
            Type::Str if !building.0.fields.iter().any(|(name, _)| name.parse::<u32>().is_ok()) => Ok(()),
            Type::Union(_) => {
                self.per_member(source, &Type::Undefined, |f, inner, _| {
                    f.spread(building, inner, receivers, span)?;
                    Ok(Some(f.undefined()))
                })?;
                Ok(())
            }
            // The properties that the program gave to a function.
            Type::Closure(_) => {
                let copied = |f: &mut Self, object| {
                    f.copy(building, object, receivers, span)?;
                    Ok(f.undefined())
                };
                self.with_properties(source, (&Type::Undefined, span), copied, |f| Ok(f.undefined()))?;
                Ok(())
            }
            ty => self.fail(span, format!("a spread of a value of type {ty}")),
        }
    }

    /// The object that `literal`, the expression `expr`, makes.
    pub fn object_literal(&mut self, expr: &Expr, literal: &ObjectLit) -> Lower<Value> {
        let building = self.build(self.made_by_literal(expr, literal), (AllocationKind::Object, literal.span))?;
        for (position, prop) in literal.props.iter().enumerate() {
            match prop {
                PropOrSpread::Spread(spread) => {
                    let ty = self.checked(&spread.expr)?;
                    let mut receivers = self.cx.type_members(ty);
                    receivers.retain(|ty| !is_primitive(&self.cx.shared.types.borrow(), *ty));
                    let source = self.expr(&spread.expr)?;
                    if self.may_replace_accessor(&literal.props[..position], &receivers)? {
                        return self.fail(spread.expr.span(), "a spread that may replace an accessor");
                    }
                    let later = self.written_later(&building, &literal.props[position + 1..])?;
                    self.spread((&building, &later), source, &receivers, spread.expr.span())?;
                }
                PropOrSpread::Prop(prop) => self.property(&building, prop)?,
            }
        }
        Ok(self.cast(building.object, &Type::Ptr))
    }

    /// Whether an object of one of the types `receivers` has an optional property that one of `before` is an accessor of.
    fn may_replace_accessor(&mut self, before: &[PropOrSpread], receivers: &[TypeId]) -> Lower<bool> {
        for prop in before {
            let PropOrSpread::Prop(prop) = prop else { continue };
            let key = match prop.as_ref() {
                Prop::Getter(getter) => &getter.key,
                Prop::Setter(setter) => &setter.key,
                _ => continue,
            };
            let name = self.key_of(key)?;
            if self.cx.properties(receivers, &name).iter().any(|p| p.optional) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
