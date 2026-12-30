//! The pages of the errors 401, 403 and 404 that no page throws (067 FR-006, FR-007): those of the paths without a route,
//! of the handlers and of the middleware.

use crate::covers::{Cover, Kind, wrapped, write_layouts};
use crate::pages::Given;
use crate::route_tree::Tree;
use crate::router::{Router, line, number};
use crate::scopes::Scopes;
use crate::slots::Slots;

/// What goes around such a page has no parameters to read.
const NOTHING: Given<'static> = Given { names: "[]", parameters: None };

/// The lists of covers that have a page for one of those errors.
pub(crate) struct Refusals<'c> {
    covers: &'c [Cover],
    scopes: Scopes,
    /// The place of the list of each route.
    routes: Vec<Option<usize>>,
    /// The slots of the layouts, which have their `_default.tsx` there.
    slots: Slots<'c>,
}

impl<'c> Refusals<'c> {
    /// Those of the routes of the files `paths`; none when `covers` has no page for those errors.
    pub fn of<'p>(slots: Slots<'c>, paths: impl Iterator<Item = &'p str>) -> Option<Self> {
        let covers = slots.covers;
        covers.iter().any(|cover| matches!(cover.kind, Kind::Status(_))).then(|| {
            let mut scopes = Scopes::new(covers.iter().map(|cover| cover.step.clone()).collect());
            let routes = paths.map(|path| scopes.of(path)).collect();
            Self { covers, scopes, routes, slots }
        })
    }

    /// Makes in `tree` the places of the folders with covers.
    pub fn reserve(&self, tree: &mut Tree) {
        self.scopes.reserve(tree);
    }

    /// The covers of a list, except those for a page that waits.
    fn chain(&self, at: usize) -> Vec<(usize, &'c Cover)> {
        let own = self.scopes.chains[at].iter().map(|cover| (*cover, &self.covers[*cover]));
        own.filter(|(_, cover)| cover.kind != Kind::Loading).collect()
    }

    fn statuses(&self, at: usize) -> Vec<u16> {
        let status =
            |(_, cover): &(usize, &Cover)| if let Kind::Status(status) = cover.kind { Some(status) } else { None };
        let mut statuses: Vec<u16> = self.chain(at).iter().filter_map(status).collect();
        statuses.sort_unstable();
        statuses.dedup();
        statuses
    }

    /// The list of the route `route`, if it has a page for one of the errors.
    pub fn of_route(&self, route: usize) -> Option<usize> {
        self.routes[route].filter(|at| !self.statuses(*at).is_empty())
    }

    /// Writes what the router calls for those errors, for the paths of `tree`.
    pub fn write(&mut self, router: &mut Router, tree: &mut Tree) {
        let places = self.scopes.places(tree);
        let numbers = |all: &[Option<usize>]| {
            let known = all.iter().map(|at| number(at.filter(|at| !self.statuses(*at).is_empty())));
            known.collect::<Vec<_>>().join(", ")
        };
        let statuses: Vec<String> =
            (0..self.scopes.chains.len()).map(|at| format!("{:?}", self.statuses(at))).collect();
        line(&mut router.text, format_args!("\nconst REFUSALS: Refusals = {{"));
        line(&mut router.text, format_args!("  places: [{}],", numbers(&places)));
        line(&mut router.text, format_args!("  routes: [{}],", numbers(&self.routes)));
        line(&mut router.text, format_args!("  statuses: [{}],", statuses.join(", ")));
        line(&mut router.text, format_args!("  answer: refused,\n}};\n"));
        router.text.push_str("function refused(ctx: Ctx, covers: number, error: Error): Promise<Response> {\n");
        if self.slots.all.iter().any(|slot| slot.default.is_some()) {
            // The path has no route, so the page of a slot has no parameters to read.
            line(&mut router.text, format_args!("  const values: readonly string[] = [];"));
        }
        router.text.push_str("  switch (covers) {\n");
        for at in (0..self.scopes.chains.len()).filter(|at| !self.statuses(*at).is_empty()) {
            let chain = self.chain(at);
            line(&mut router.text, format_args!("    case {at}:"));
            router.text.push_str("      return drawn(ctx, (answer) => ");
            let end = write_layouts(router, &chain, "null");
            let layouts = (!end.is_empty()).then_some(0);
            let thrown = &mut |router: &mut Router| router.text.push_str("<Thrown error={error} />");
            wrapped(router, &chain, &[], layouts, &self.slots, thrown);
            router.text.push_str(end);
            router.text.push_str(", [");
            for (place, cover) in &chain {
                cover.head.write(router, "COVER_", *place, NOTHING);
            }
            router.text.push(']');
            self.slots.write_styles(router, &chain, None);
            router.text.push_str(");\n");
        }
        router.text.push_str("    default:\n      throw error;\n  }\n}\n");
    }
}
