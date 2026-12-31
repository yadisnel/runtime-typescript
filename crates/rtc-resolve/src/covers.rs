//! What goes around the pages of a folder and of those below it: layouts, error pages and what a page shows while it
//! waits.

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;

use rtc_swc::common::Span;

use crate::codes;
use crate::entries::EntryKind;
use crate::graph::{Graph, GraphModule};
use crate::marks::mark;
use crate::pages::{Head, count};
use crate::pictures::Icon;
use crate::router::{DEFAULT, Export, Router, What, at_start, exports, line};
use crate::routes::folder_pattern;
use crate::scopes::Step;
use crate::slots::Slots;

const NO_LAYOUT: What<'static> = (codes::ROUTE_PAGE, "the default export is no layout");
const NO_ERROR_PAGE: What<'static> = (codes::ROUTE_PAGE, "the default export is no error page");
const NO_LOADING: What<'static> = (codes::ROUTE_PAGE, "the default export shows nothing while a page waits");

/// What a file does, from the outside in for those of a folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Kind {
    /// The page for the errors that nothing else takes, the one of the first layout among them.
    Global,
    Layout,
    /// A layout that every navigation makes again.
    Template,
    Error,
    /// The page of the errors with one status.
    Status(u16),
    Loading,
    /// The icons or the social image of the folder, which only have a part in the head.
    Pictures,
}

const FILES: [(&str, Kind); 8] = [
    ("_global-error.tsx", Kind::Global),
    ("_layout.tsx", Kind::Layout),
    ("_template.tsx", Kind::Template),
    ("_error.tsx", Kind::Error),
    ("_unauthorized.tsx", Kind::Status(401)),
    ("_forbidden.tsx", Kind::Status(403)),
    ("_not-found.tsx", Kind::Status(404)),
    ("_loading.tsx", Kind::Loading),
];

fn kind_of(name: &str) -> Option<Kind> {
    FILES.iter().find(|(own, _)| *own == name).map(|(_, kind)| *kind)
}

/// Whether the file `name` of `src/routes/` goes around the pages.
pub(crate) fn is_cover(name: &str) -> bool {
    kind_of(name).is_some()
}

/// One of those files.
#[derive(Debug)]
pub(crate) struct Cover {
    pub step: Step,
    pub kind: Kind,
    component: Export,
    pub head: Head,
    /// What the browser knows it by: the mark of the file and what [`count`] gives for its folder. Only a layout has it.
    mark: Option<(String, i64)>,
}

impl Cover {
    /// Its file.
    pub fn module(&self) -> usize {
        self.component.0
    }
}

/// What an error of the default export says.
fn what(kind: Kind) -> What<'static> {
    match kind {
        Kind::Layout | Kind::Template => NO_LAYOUT,
        Kind::Loading => NO_LOADING,
        Kind::Global | Kind::Error | Kind::Status(_) | Kind::Pictures => NO_ERROR_PAGE,
    }
}

/// The place of the file of a social image among those of the router, and whether it exports a size.
pub(crate) type Sized<'s> = &'s dyn Fn(&str) -> Option<(usize, bool)>;

/// The icons of each host and the social images, whose parts of the head replace what a layout of their folder says.
fn pictures(graph: &Graph, sized: Sized<'_>) -> Vec<Cover> {
    let mut icons: BTreeMap<Step, Vec<usize>> = BTreeMap::new();
    let mut covers = Vec::new();
    let of = |step, head, module| Cover {
        step,
        kind: Kind::Pictures,
        component: (module, Span::default()),
        head,
        mark: None,
    };
    for module in graph.entries.iter().copied() {
        let GraphModule { path, entry, .. } = &graph.modules[module];
        if *entry == Some(EntryKind::Icon) {
            icons.entry(Step::new(path)).or_default().push(module);
        } else if let Some((at, has_size)) = sized(path).filter(|_| *entry == Some(EntryKind::SocialImage)) {
            let folder = path.strip_prefix("src/routes/").and_then(|path| path.rsplit_once('/'));
            let pattern = folder_pattern(folder.map_or("", |(folder, _)| folder));
            covers.push(of(Step::new(path), Head::of_image(at, &pattern, has_size), module));
        }
    }
    covers.extend(icons.into_iter().map(|(step, modules)| {
        let first = modules[0];
        let icons = modules.into_iter().map(|module| Icon::of(graph, module)).collect();
        of(step, Head::of_icons(icons), first)
    }));
    covers
}

/// Those of a project, from the outside in. The router imports the component of each one as `COVER$` and its place in the
/// list.
pub(crate) fn covers(graph: &Graph, sized: Sized<'_>, router: &mut Router) -> Vec<Cover> {
    let mut covers = pictures(graph, sized);
    for module in graph.entries.iter().copied().filter(|id| graph.modules[*id].entry == Some(EntryKind::Layout)) {
        let path = &graph.modules[module].path;
        let (folder, name) = path.rsplit_once('/').unwrap_or_default();
        let Some(kind) = kind_of(name) else { continue };
        let mut found = BTreeMap::new();
        exports(graph, module, &mut found, &mut HashSet::new());
        let mut wrong = |message: String| router.diagnostics.push(at_start(graph, module, codes::ROUTE_PAGE, message));
        let folder = folder.strip_prefix("src/routes").unwrap_or_default().trim_start_matches('/');
        if kind == Kind::Global && folder_pattern(folder) != "/" {
            wrong(format!("`{name}` goes directly in `src/routes/`, in a group or in the folder of a host"));
        }
        let Some(component) = found.get(DEFAULT).copied() else {
            wrong(format!("`{name}` exports no component by default"));
            continue;
        };
        let has_head = matches!(kind, Kind::Layout | Kind::Template);
        let head = if has_head { Head::of(&found) } else { Head::default() };
        let mark = (kind == Kind::Layout).then(|| (mark(graph, module), count(&folder_pattern(folder))));
        covers.push(Cover { step: Step::new(path), kind, component, head, mark });
    }
    covers.sort_by(|one, other| one.step.cmp(&other.step).then(one.kind.cmp(&other.kind)));
    for (at, Cover { component, head, kind, .. }) in covers.iter().enumerate() {
        if *kind == Kind::Pictures {
            head.import_icons(router, at);
            continue;
        }
        let names = [vec![format!("{DEFAULT} as COVER${at}")], head.imported("COVER_", at)].concat();
        let specifier = format!("rt:cover/{at}");
        line(&mut router.text, format_args!("import {{ {} }} from {specifier:?};", names.join(", ")));
        router.modules.push((specifier, component.0));
    }
    covers
}

/// The list of the layouts among `around`, as the router writes it; none without one.
pub(crate) fn layouts_of(around: &[(usize, &Cover)]) -> Option<String> {
    let marks = around.iter().filter_map(|(_, cover)| cover.mark.as_ref());
    let marks: Vec<String> = marks.map(|(mark, count)| format!("[{mark:?}, {count}]")).collect();
    (!marks.is_empty()).then(|| format!("[{}]", marks.join(", ")))
}

/// Writes the start of the call that says which layouts are among `around`, if there is any, and gives what ends it. The page
/// has the parameters `values`. The layouts from the first template on are made again on each navigation.
pub(crate) fn write_layouts(router: &mut Router, around: &[(usize, &Cover)], values: &str) -> &'static str {
    let Some(layouts) = layouts_of(around) else { return "" };
    let kept = around.iter().take_while(|(_, cover)| cover.kind != Kind::Template);
    let kept = kept.filter(|(_, cover)| cover.kind == Kind::Layout).count();
    let _ = write!(router.text, "among(answer, {layouts}, {kept}, {values}, ");
    ")"
}

/// Writes the element that `inner` writes inside those of `around`, which are in order. An error with the status of a page
/// among `statuses`, which are around all of them, goes to it. A layout gets those of `slots` that are of its folder.
/// `layouts` is how many are around all of them; none inside a slot, whose layouts are parts of it.
pub(crate) fn wrapped(
    router: &mut Router,
    around: &[(usize, &Cover)],
    statuses: &[u16],
    layouts: Option<usize>,
    slots: &Slots<'_>,
    inner: &mut dyn FnMut(&mut Router),
) {
    let Some(((number, cover), inside)) = around.split_first() else { return inner(router) };
    if cover.kind == Kind::Pictures {
        return wrapped(router, inside, statuses, layouts, slots, inner);
    }
    let start = router.text.len();
    let mut known = statuses.to_vec();
    let within = layouts.map_or_else(String::new, |layouts| format!(" within={{{layouts}}}"));
    if let Some(at) = layouts.filter(|_| cover.kind == Kind::Layout) {
        let _ = write!(router.text, "<Layered answer={{answer}} at={{{at}}}");
        let props = slots.write_parts(router, cover.step.folder(), statuses);
        let given = if props.is_empty() { "children" } else { "children, slots" };
        let _ = write!(router.text, " layout={{({given}) => ");
        router.named(
            &format!("<Shown component={{COVER${number}}} props={{{{ ctx, {props}children }}}} />"),
            what(cover.kind),
            cover.component,
            None,
        );
        router.text.push_str("}>");
        wrapped(router, inside, &known, Some(at + 1), slots, inner);
        return router.text.push_str("</Layered>");
    }
    let (open, close) = match cover.kind {
        Kind::Layout | Kind::Template => (format!("<Shown component={{COVER${number}}} props={{{{ ctx, "), " }} />"),
        Kind::Loading => {
            let shown = format!("<Shown component={{COVER${number}}} props={{{{ ctx }}}} />");
            (format!("<Loading answer={{answer}}{within} fallback={{{shown}}}>"), "</Loading>")
        }
        Kind::Pictures => (String::new(), ""),
        Kind::Status(status) => {
            known.push(status);
            (
                format!("<Failing component={{COVER${number}}} answer={{answer}}{within} status={{{status}}}>"),
                "</Failing>",
            )
        }
        Kind::Global | Kind::Error => {
            let except = if statuses.is_empty() { String::new() } else { format!(" except={{{statuses:?}}}") };
            (format!("<Failing component={{COVER${number}}} answer={{answer}}{within}{except}>"), "</Failing>")
        }
    };
    router.text.push_str(&open);
    if cover.kind == Kind::Layout {
        slots.write(router, cover.step.folder(), statuses);
    }
    router.text.push_str(if matches!(cover.kind, Kind::Layout | Kind::Template) { "children: " } else { "" });
    wrapped(router, inside, &known, layouts, slots, inner);
    router.text.push_str(close);
    router.origin(start, what(cover.kind), cover.component, None);
}

/// Those of `covers` that are around the file `path`, with their places in the list.
pub(crate) fn around<'c>(covers: &'c [Cover], path: &str) -> Vec<(usize, &'c Cover)> {
    covers.iter().enumerate().filter(|(_, cover)| cover.step.covers(path)).collect()
}
