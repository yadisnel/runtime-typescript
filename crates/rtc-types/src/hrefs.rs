//! `route::unknown-href` (067 FR-005): what goes to a `TypedHref` or to a pattern of a route of `rt:ui` and is none of the
//! routes of the program.

use rtc_swc::common::Span;

use crate::binder::Checker;
use crate::codes;
use crate::intern::{Type, TypeId};

/// The modules of the types of the addresses, and what each one says.
const ADDRESS: (&str, &str) = ("rt:ui/href.ts", "TypedHref");
const PATTERN: (&str, &str) = ("rt:ui/routes.ts", "RoutePattern");

impl Checker {
    /// Whether `ty` is the type that `module` exports as `name`, when it has several members: the only text that a type
    /// has is the same type everywhere.
    fn is_export_of(&self, ty: TypeId, (module, name): (&str, &str)) -> bool {
        let place = self.modules.iter().position(|one| one.name == module);
        let exported = place.and_then(|place| self.exported(place, name, 0)?.ty);
        exported == Some(ty) && matches!(self.types.get(ty), Type::Union(_))
    }

    /// Reports at `at` a text of type `source` that is no address of the program where `target` asks for one. `false`
    /// when that is not what is wrong.
    pub(crate) fn report_unknown_href(&mut self, source: TypeId, target: TypeId, at: Span) -> bool {
        let is_pattern = self.is_export_of(target, PATTERN);
        if !self.assignable(source, crate::intern::well_known::STRING)
            || !(is_pattern || self.is_export_of(target, ADDRESS))
        {
            return false;
        }
        let shown = self.types.display(source);
        let message =
            match (is_pattern, matches!(self.types.get(source), Type::StringLiteral(_) | Type::Template { .. })) {
                (true, _) => format!("no route of the program has the pattern {shown}"),
                (false, true) => format!("no route of the program has the address {shown}"),
                (false, false) => format!("a text of type '{shown}' may be no address of the program"),
            };
        self.report(codes::UNKNOWN_HREF, at, message);
        true
    }
}
