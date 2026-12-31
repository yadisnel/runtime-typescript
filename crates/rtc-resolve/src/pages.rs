//! The pages of a project: what the router calls for a `.tsx` route, with the layouts and the error pages of
//! its folders around it and the metadata of all of them.

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;

use crate::codes;
use crate::covers::{Cover, Kind, around, layouts_of, wrapped, write_layouts};
use crate::graph::{Graph, GraphDiagnostic, offset};
use crate::intercepts::Intercept;
use crate::pictures::Pictures;
use crate::router::{DEFAULT, Export, GET, METHODS, Router, What, at_start, exports, parameters};
use crate::slots::Slots;
use crate::still::{PATHS, PRERENDER, Still};

/// What the router imports for the pages.
pub(crate) const HEAD: &str = "import { among, beside, drawn, Failing, generated, generatedWithout, instead, Layered, Loaded, loaded, moving, over, paged, pictured, seen, Shown, Slotted } from \"rt:ui/page\";\n";
/// What it imports too when a page shows something while it waits.
pub(crate) const LOADING: &str = "import { Arriving, begun, Loading } from \"rt:ui/page\";\n";

const LOADER: &str = "loader";
const METADATA: &str = "metadata";
const GENERATE: &str = "generateMetadata";
const TRANSITION: &str = "viewTransition";

const NO_LOADER: What<'static> = (codes::ROUTE_PAGE, "`loader` is no loader of this page");
const NO_PAGE: What<'static> = (codes::ROUTE_PAGE, "the default export is no page of this route");
const NO_METADATA: What<'static> = (codes::ROUTE_PAGE, "`metadata` has no metadata of a page");
const NO_TRANSITION: What<'static> = (codes::ROUTE_PAGE, "`viewTransition` is neither `true` nor `false`");
const NOTHING_GENERATED: What<'static> = (codes::ROUTE_PAGE, "`generateMetadata` gives no metadata of a page");

/// The parameters of a page as the router writes them.
#[derive(Clone, Copy)]
pub(crate) struct Given<'g> {
    /// The list of their names.
    pub names: &'g str,
    /// Those of the pattern; none when the page may be of any.
    pub parameters: Option<&'g [String]>,
}

/// How many of the values of a path are those of the folder with `pattern`, which are the first ones; -1 when it takes all.
pub(crate) fn count(pattern: &str) -> i64 {
    let (names, _) = parameters(pattern);
    let takes_all = names.iter().any(|name| name.starts_with('*'));
    if takes_all { -1 } else { i64::try_from(names.len()).unwrap_or(-1) }
}

/// What a page or a layout exports for the head of the document.
#[derive(Debug, Default)]
pub(crate) struct Head {
    fixed: Option<Export>,
    made: Option<Export>,
    pub pictures: Option<Pictures>,
}

impl Head {
    pub fn of_pictures(pictures: Pictures) -> Self {
        Self { pictures: Some(pictures), ..Self::default() }
    }

    pub fn of(found: &BTreeMap<String, Export>) -> Self {
        Self { fixed: found.get(METADATA).copied(), made: found.get(GENERATE).copied(), pictures: None }
    }

    /// What the router imports of it, with names that start with `prefix` and end with `number`.
    pub fn imported(&self, prefix: &str, number: usize) -> Vec<String> {
        let names = [(METADATA, "METADATA", self.fixed), (GENERATE, "GENERATE", self.made)];
        let there = names.iter().filter(|(.., export)| export.is_some());
        there.map(|(name, own, _)| format!("{name} as {prefix}{own}${number}")).collect()
    }

    /// Writes the steps that give the metadata of a page with the parameters `given`.
    pub fn write(&self, router: &mut Router, prefix: &str, number: usize, given: Given<'_>) {
        if let Some(export) = self.fixed {
            router.named(&format!("() => {prefix}METADATA${number}"), NO_METADATA, export, None);
            router.text.push_str(", ");
        }
        if let Some(export) = self.made {
            router.text.push_str("(parent) => ");
            let made = format!("{prefix}GENERATE${number}");
            let call = match given.parameters {
                Some(_) => format!("generated(ctx, {made}, {}, values, parent)", given.names),
                None => format!("generatedWithout(ctx, {made}, parent)"),
            };
            router.named(&call, NOTHING_GENERATED, export, given.parameters);
            router.text.push_str(", ");
        }
        self.write_pictures(router, number, given);
    }
}

/// What a page exports.
#[derive(Debug)]
pub(crate) struct Page {
    pub component: Export,
    pub prerender: Option<Export>,
    /// What gives the parameters of the pages that the build makes.
    pub paths: Option<Export>,
    loader: Option<Export>,
    /// Whether the client router shows it with a transition.
    transition: Option<Export>,
    head: Head,
    /// What it asks of the build.
    pub still: Option<Still>,
}

/// The exports of the page `module`: those of a page, and the methods that it answers, with `GET` for its component.
pub(crate) fn page(
    graph: &Graph,
    module: usize,
    diagnostics: &mut Vec<GraphDiagnostic>,
) -> (Option<Page>, Vec<(&'static str, Export)>) {
    let mut found = BTreeMap::new();
    exports(graph, module, &mut found, &mut HashSet::new());
    let Some(component) = found.get(DEFAULT).copied() else {
        let message = "the page exports no component by default".to_owned();
        diagnostics.push(at_start(graph, module, codes::ROUTE_PAGE, message));
        return (None, Vec::new());
    };
    if let Some((own, span)) = found.insert(GET.to_owned(), component) {
        let first = at_start(graph, own, codes::ROUTE_PAGE, "the page already answers `GET`".to_owned());
        diagnostics.push(GraphDiagnostic { start: offset(span.lo), end: offset(span.hi), ..first });
    }
    let methods = METHODS.iter().filter_map(|method| Some((*method, *found.get(*method)?))).collect();
    let still = Still::of(graph, &found, diagnostics);
    let export = |name: &str| found.get(name).copied();
    let (loader, transition) = (export(LOADER), export(TRANSITION));
    let (prerender, paths) = (export(PRERENDER), export(PATHS));
    (Some(Page { component, prerender, paths, loader, transition, head: Head::of(&found), still }), methods)
}

impl Page {
    /// Whether it exports `metadata`.
    pub fn has_metadata(&self) -> bool {
        self.head.fixed.is_some()
    }

    /// What the router imports from the page `at` besides its methods.
    pub fn imported(&self, at: usize) -> Vec<String> {
        let loader = self.loader.map(|_| format!("{LOADER} as LOADER${at}"));
        let transition = self.transition.map(|_| format!("{TRANSITION} as MOVES${at}"));
        let own = std::iter::once(format!("{DEFAULT} as PAGE${at}")).chain(loader).chain(transition);
        let still = self.still.map(|still| still.imported(at)).unwrap_or_default();
        own.chain(self.head.imported("", at)).chain(still).collect()
    }

    /// Writes the start of the call that says whether it comes with a transition, if it says so, and gives what ends it.
    fn write_transition(&self, router: &mut Router, at: usize) -> &'static str {
        let Some(export) = self.transition else { return "" };
        router.text.push_str("moving(answer, ");
        router.named(&format!("MOVES${at}"), NO_TRANSITION, export, None);
        router.text.push_str(", ");
        ")"
    }

    /// Writes its element, for a page without a loader.
    fn write_alone(&self, router: &mut Router, at: usize, names: &str, parameters: &[String]) {
        let start = router.text.len();
        router.text.push_str("<Loaded from={() => ");
        let seen = format!("seen(ctx, PAGE${at}, {names}, values)");
        router.named(&seen, NO_PAGE, self.component, Some(parameters));
        let close = format!("}}>{{(ctx) => <Shown component={{PAGE${at}}} props={{{{ ctx }}}} />}}</Loaded>");
        router.text.push_str(&close);
        router.origin(start, NO_PAGE, self.component, None);
    }
}

/// A page where the router calls it.
pub(crate) struct Call<'r> {
    pub page: &'r Page,
    /// Its place among the files of the router, and its path.
    pub at: usize,
    pub path: &'r str,
    /// The parameters of its pattern, and the list of them as a program writes it.
    pub parameters: &'r [String],
    pub names: &'r str,
    pub slots: Slots<'r>,
    /// Whether it takes the place of the page of its address.
    pub is_instead: bool,
}

/// A page in a slot of a layout.
pub(crate) struct Slotted<'r> {
    pub page: &'r Page,
    /// Its place among the files of the router.
    pub at: usize,
    /// Its pattern, whose parameters are those of the route in the same places.
    pub pattern: &'r str,
}

impl Slotted<'_> {
    /// Writes its element. Its loader starts when the layout shows it.
    pub fn write(&self, router: &mut Router) {
        let (page, at) = (self.page, self.at);
        let (parameters, names) = parameters(self.pattern);
        if let Some(loader) = page.loader {
            let start = router.text.len();
            router.text.push_str("<Slotted from={() => ");
            router.named(&format!("loaded(ctx, LOADER${at}, {names}, values)"), NO_LOADER, loader, Some(&parameters));
            let _ = write!(router.text, "}}>{{(data) => <Shown component={{PAGE${at}}} props={{{{ ctx: ");
            router.named(&format!("seen(ctx, PAGE${at}, {names}, values)"), NO_PAGE, page.component, Some(&parameters));
            router.text.push_str(", data }} />}</Slotted>");
            router.origin(start, NO_PAGE, page.component, None);
        } else {
            page.write_alone(router, at, &names, &parameters);
        }
    }
}

impl Call<'_> {
    /// Writes the call that answers with the page inside those of `covers` that are around it.
    pub fn write(&self, router: &mut Router, covers: &[Cover]) {
        let (at, names) = (self.at, self.names);
        let around = around(covers, self.path);
        let given = Given { names, parameters: Some(self.parameters) };
        let waits = around.iter().any(|(_, cover)| cover.kind == Kind::Loading);
        if let Some(loader) = self.page.loader {
            router.text.push_str(if waits { "begun(ctx, () => " } else { "paged(ctx, () => " });
            let call = format!("loaded(ctx, LOADER${at}, {names}, values)");
            router.named(&call, NO_LOADER, loader, Some(self.parameters));
            router.text.push_str(", (from, answer) => ");
        } else {
            router.text.push_str("drawn(ctx, (answer) => ");
        }
        let moves = self.page.write_transition(router, at);
        router.text.push_str(if self.is_instead { "instead(answer, " } else { "" });
        let end = write_layouts(router, &around, "values");
        let layouts = (!end.is_empty()).then_some(0);
        wrapped(router, &around, &[], layouts, &self.slots, &mut |router| self.component(router, waits));
        router.text.push_str(end);
        router.text.push_str(if self.is_instead { ")" } else { "" });
        router.text.push_str(moves);
        self.write_end(router, &around, given);
    }

    /// Writes the metadata and the style sheets of the page, which end the call.
    fn write_end(&self, router: &mut Router, around: &[(usize, &Cover)], given: Given<'_>) {
        router.text.push_str(", [");
        for (number, cover) in around {
            cover.head.write(router, "COVER_", *number, given);
        }
        self.page.head.write(router, "", self.at, given);
        router.text.push(']');
        self.slots.write_styles(router, around, Some(self.at));
        router.text.push(')');
    }

    /// Writes the call that answers with the page in the slot `name` of the layout of `one`, and with nothing else.
    fn write_beside(&self, router: &mut Router, covers: &[Cover], one: &Intercept, name: &str) {
        let mut around = around(covers, &one.parent);
        // Nothing else has to wait.
        around.retain(|(_, cover)| cover.kind != Kind::Loading);
        router.text.push_str("drawn(ctx, (answer) => ");
        let moves = self.page.write_transition(router, self.at);
        let layouts = layouts_of(&around).unwrap_or_default();
        let _ = write!(router.text, "beside(answer, {layouts}, {name:?}, values, ");
        let slots = Slots { only: Some(one), ..self.slots };
        wrapped(router, &around, &[], Some(0), &slots, &mut |router| router.text.push_str("<></>"));
        router.text.push(')');
        router.text.push_str(moves);
        let given = Given { names: self.names, parameters: Some(self.parameters) };
        Call { slots, ..*self }.write_end(router, &around, given);
    }

    /// Writes the call that answers with the intercepting page `one`, which this is.
    pub fn write_over(&self, router: &mut Router, covers: &[Cover], one: &Intercept) {
        match &one.slot {
            Some(name) => self.write_beside(router, covers, one, name),
            None => self.write(router, covers),
        }
    }

    /// Writes the element of the page. Its parameters are read while it is rendered, so an error page shows their error.
    fn component(&self, router: &mut Router, waits: bool) {
        let Self { page, at, parameters, names, .. } = *self;
        let seen = format!("seen(ctx, PAGE${at}, {names}, values)");
        let start = router.text.len();
        if page.loader.is_some() {
            let given = if waits { "Arriving" } else { "Loaded" };
            let open = format!("<{given} from={{from}}>{{(data) => <Shown component={{PAGE${at}}} props={{{{ ctx: ");
            router.text.push_str(&open);
            router.named(&seen, NO_PAGE, page.component, Some(parameters));
            let _ = write!(router.text, ", data }}}} />}}</{given}>");
        } else {
            page.write_alone(router, at, names, parameters);
            return;
        }
        router.origin(start, NO_PAGE, page.component, None);
    }
}
