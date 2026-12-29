//! What a pattern finds (019 FR-011): an array with an object behind, which has `index`, `input`, `groups` and `indices`
//! (010 `contracts/layouts.md`). Only a read of one of them looks at the object.

use rtc_analysis::escape::Region;
use rtc_ir::{Op, Type, Value};
use rtc_swc::common::Span;
use rtc_types::intern::{Type as Checked, TypeId, well_known};

use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::instances::ClassKey;

/// The module with the classes of those objects, and their names: that of a match and that of its places.
pub(crate) const REGEXPS: &str = "rt:lang/regexp.ts";
const MATCH: &str = "MatchRecord";
const PLACES: &str = "IndicesRecord";

/// Whether `name` is a property that the array of a match has and no other array.
pub(crate) fn is_of_match(name: &str) -> bool {
    matches!(name, "index" | "input" | "groups" | "indices")
}

impl ModuleCx<'_> {
    /// Whether `from` is a group of a match, which may be missing, where TypeScript says that there is a text.
    pub fn is_group_as_text(&self, from: &Type, target: &Type) -> bool {
        let targets = self.members(target);
        self.members(from) == [Type::Str, Type::Undefined]
            && targets.contains(&Type::Str)
            && !targets.contains(&Type::Undefined)
    }

    /// The types `of` by which a field is read, for one made with a value of type `own`: a match that is read as a list of
    /// texts has its groups in the field, and some may be missing.
    pub fn with_match(&self, of: Vec<TypeId>, own: TypeId) -> Vec<TypeId> {
        let own = self.type_members(own);
        let is_text = |ty: &TypeId| self.held_by(*ty).is_some_and(|held| held == [well_known::STRING]);
        let is_match = |ty: &TypeId| {
            let group = [well_known::STRING, well_known::UNDEFINED];
            self.held_by(*ty).is_some_and(|held| held.len() == group.len() && group.iter().all(|ty| held.contains(ty)))
        };
        let Some(found) = own.iter().copied().find(is_match).filter(|_| !own.iter().any(is_text)) else { return of };
        let members = of.into_iter().flat_map(|ty| self.type_members(ty));
        members.map(|ty| if is_text(&ty) { found } else { ty }).collect()
    }

    /// The types of the elements of a list of type `ty`.
    fn held_by(&self, ty: TypeId) -> Option<Vec<TypeId>> {
        match self.structure(ty) {
            Checked::Array { element, .. } => Some(self.type_members(element)),
            _ => None,
        }
    }

    /// Whether `from` is a match, or a list of them, where a list of texts is asked for, which has no room for a group
    /// that took no part.
    pub fn is_match_as_texts(&self, from: &Type, target: &Type) -> bool {
        self.texts_in(from, target).is_some()
    }

    /// The list of texts that a `target` takes for `from`, a match or a list of them.
    fn texts_in(&self, from: &Type, target: &Type) -> Option<Type> {
        let Type::Array(held) = from else { return None };
        let asked = self.members(target).into_iter().find(|member| match member {
            Type::Array(text) => self.is_group_as_text(held, text) || self.is_match_as_texts(held, text),
            _ => false,
        });
        let texts = Type::array(Type::Str);
        // An `Iterable<string>` is a view of the list.
        let is_seen =
            || self.is_group_as_text(held, &Type::Str) && !self.fits(from, target) && self.fits(&texts, target);
        asked.or_else(|| is_seen().then_some(texts.clone()))
    }
}

impl FunctionCx<'_, '_> {
    /// `value`, a group of a match, for a `ty`: it throws when it took no part and `ty` is a text (JD-057).
    pub fn group_as(&mut self, value: Value, ty: &Type) -> Value {
        let from = self.ty(value);
        if !self.cx.is_group_as_text(&from, ty) {
            return value;
        }
        self.groups.entry(value).or_insert(None);
        self.taken(value, ty, true)
    }

    /// Notes that `value` was read from a place of a list, for the error of a group that took no part.
    pub fn read_at(&mut self, value: Value, (list, at): (Value, Value)) {
        if self.cx.members(&self.ty(value)) == [Type::Str, Type::Undefined] {
            self.groups.insert(value, Some((list, at)));
        }
    }

    /// The same for the parameters `values` of a function that the members of an array call: the place comes after the
    /// element, and then the array.
    pub fn read_by_member(&mut self, values: &[Value]) {
        for given in values.windows(3) {
            let [value, at, list] = given else { continue };
            let is_list = self.ty(*list) == Type::array(self.ty(*value));
            if is_list && self.ty(*at) == Type::F64 && self.cx.members(&self.ty(*value)) == [Type::Str, Type::Undefined]
            {
                let at = self.whole(*at);
                self.groups.insert(*value, Some((*list, at)));
            }
        }
    }

    /// Throws the error of a group that took no part, read from a place of a list if the code knows which.
    pub fn is_no_group(&mut self, read: Option<(Value, Value)>) {
        let group = match read {
            Some((list, at)) => {
                let list = self.cast(list, &Type::Ptr);
                self.call_runtime("rt_group_place", vec![list, at])
            }
            None => self.int(Type::I64, -1),
        };
        self.call_runtime("rt_group_fail", vec![group]);
        self.body.end(Op::Unreachable);
    }

    /// The groups of `list`, a match, in a new list of texts as a `target`.
    pub fn texts_of_match(&mut self, list: Value, target: &Type, span: Span) -> Lower<Value> {
        let from = self.ty(list);
        let (Type::Array(held), Some(Type::Array(text))) = (&from, self.cx.texts_in(&from, target)) else {
            return self.fail(span, "the groups of no match");
        };
        let length = self.length(list);
        let texts = self.new_array(&text, length, Region::Heap);
        self.each_below(length, |f, at| {
            let group = f.element(list, at, held);
            f.read_at(group, (list, at));
            f.append_value(texts, group, span)
        })?;
        self.convert(texts, target, span)
    }

    /// The property `name` of `list`, an array of `element`: `undefined` for one that is not the array of a match, as
    /// `match` gives for a pattern with the flag `g`.
    pub fn read_of_match(&mut self, list: Value, element: &Type, name: &str, span: Span) -> Lower<Value> {
        let is_text = self.cx.members(element).contains(&Type::Str);
        let Some(class) = self.class_of_match(if is_text { MATCH } else { PLACES }) else {
            return Ok(self.undefined());
        };
        let receivers = [self.cx.instance_type(class)];
        let Some(ty) = self.property_type(&receivers, name, span)? else {
            return self.fail(span, format!("the member `{name}`"));
        };
        let ty = self.cx.union(&[ty, Type::Undefined]);
        let list = self.cast(list, &Type::Ptr);
        let record = self.call_runtime("rt_match_record", vec![list]);
        let record = self.unless_null(record, &Type::Ptr, span)?;
        self.per_member(record, &ty, |f, record, member| {
            if *member == Type::Ptr {
                return f.read_property_as(record, (&receivers, name), (&ty, span)).map(Some);
            }
            let missing = f.undefined();
            f.convert(missing, &ty, span).map(Some)
        })
    }

    /// The class `name` of the module of patterns, if the program makes an object of it.
    fn class_of_match(&self, name: &str) -> Option<ClassKey> {
        let program = self.cx.program();
        let is_it = |class: usize| {
            let class = &program.classes[class];
            class.name == name && program.module(class.file).is_some_and(|module| module.name == REGEXPS)
        };
        self.cx.shared.instances.classes.iter().position(|instance| is_it(instance.class))
    }
}
