//! The reads of narrowed places that may hold a value of another type by now. TypeScript keeps what a
//! condition said of a place through the calls and the waits after it. Compiled code asks the value of such a read, and
//! one that is not of the type the checker gives it throws `ERR_BAD_CAST` (JD-130).

use rtc_analysis::stale::Reading;
use rtc_ir::{Type, Value};
use rtc_swc::common::Span;
use rtc_types::intern::{Type as Checked, TypeId, well_known};

use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::keys::Key;

impl ModuleCx<'_> {
    /// The type that the declaration gives to what the read at `span` reads and the one the checker gives to the read,
    /// when the value may be of the first and not of the second.
    fn stale_types(&self, span: Span) -> Option<(TypeId, TypeId)> {
        let read = self.program().narrowed_at(self.file, span)?;
        let is_sure = read.passes || self.shared.analysis.stale.reading(self.file, span) == Reading::Sure;
        (!is_sure).then(|| (self.concrete(read.declared), self.concrete(read.narrowed)))
    }

    /// Whether the code only tests the value of the read at `span`, of the type `held`, which may be any that the
    /// declaration lets it have.
    pub fn is_only_tested(&self, span: Span, held: &Type) -> bool {
        self.program().narrowed_at(self.file, span).is_some()
            && self.shared.analysis.stale.reading(self.file, span) == Reading::Tested
            && !self.members(held).iter().any(|member| self.held(member).is_some())
    }

    /// Whether every object is of one of the members of `ty`.
    fn has_any_object(&self, ty: TypeId) -> bool {
        let is_any = |member: TypeId| match self.structure(member) {
            Checked::NonPrimitive => true,
            Checked::Object { properties, calls } => properties.is_empty() && calls.is_empty(),
            _ => false,
        };
        self.type_members(ty).into_iter().any(is_any)
    }

    /// Whether a value whose type is made of the literals `keys` may be none of them.
    fn loses(&self, keys: &[Key]) -> bool {
        let stale = &self.shared.analysis.stale;
        keys.iter().any(|key| match key {
            Key::Text(text) => stale.loses_text(text),
            Key::Number(number) => stale.loses_number(number.to_bits()),
        })
    }
}

impl FunctionCx<'_, '_> {
    /// Throws `ERR_BAD_CAST` when `value`, which the read at `span` gave, is not of the type that the checker gives to
    /// the read.
    pub fn only_as_read(&mut self, value: Value, span: Span) -> Lower<()> {
        let Some((declared, narrowed)) = self.cx.stale_types(span) else { return Ok(()) };
        if self.body.is_dead() || narrowed == well_known::ERROR || narrowed == well_known::NEVER {
            return Ok(());
        }
        let target = self.cx.value_type(narrowed, span)?;
        let is_told = self.cx.members(&target).contains(&Type::Ptr) && !self.cx.has_any_object(narrowed);
        if is_told {
            // Objects of any type are held in one way, and only their shape tells them apart.
            return self.only_if_is(value, (declared, narrowed), span);
        }
        self.only_of_kind(value, &target, (declared, narrowed), span)
    }

    /// Throws `ERR_BAD_CAST` when `value`, a key whose type is made of the literals `keys`, is none of them.
    pub fn only_keys(&mut self, value: Value, keys: &[Key], span: Span) -> Lower<()> {
        if self.body.is_dead() || !self.cx.loses(keys) {
            return Ok(());
        }
        let found = self.body.block();
        for key in keys {
            let next = self.body.block();
            let is_one = self.is_key(value, key, span)?;
            self.body.branch(is_one, found, next);
            self.body.go_to(next);
        }
        let shown: Vec<String> = keys.iter().map(Key::shown).collect();
        self.is_no(&shown.join(" | "));
        self.body.go_to(found);
        Ok(())
    }
}
