//! What a program says of its assets where it uses them: the widths that its `Image` components ask for, and the
//! characters of its texts, which its fonts keep.

use std::collections::{BTreeSet, HashMap};

use rtc_resolve::graph::{Graph, GraphModule};
use rtc_resolve::rules::Root;
use rtc_swc::ast::{
    ExportSpecifier, Expr, ImportDecl, ImportSpecifier, JSXAttrName, JSXAttrOrSpread, JSXAttrValue, JSXElement,
    JSXElementChild, JSXElementName, JSXExpr, JSXMemberExpr, JSXObject, Lit, ModuleDecl, ModuleExportName, ModuleItem,
    NamedExport,
};
use rtc_syntax::walk::{Visit, walk_expr, walk_jsx, walk_module};

/// The module that has the component, and its name there.
const LIBRARY: &str = "rt:ui";
const COMPONENT: &str = "Image";
/// The widths of the screens that a part of the screen is taken of, in CSS pixels.
const SCREENS: [u32; 5] = [640, 828, 1200, 1920, 3840];
/// The pixels of a `rem` in a page that does not change it.
const REM: f64 = 16.0;

/// A width that a page asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Width {
    /// So many pixels.
    Pixels(u32),
    /// The width of the image, and half of it for the screens with one pixel in each one of CSS.
    Own,
    /// The width that the image has when it is so many pixels high.
    Tall(u32),
}

/// The widths that the components of a program ask for.
#[derive(Debug, Default)]
pub(super) struct Uses {
    /// Of the images that a component names, by their module.
    direct: HashMap<usize, BTreeSet<Width>>,
    /// Of the components whose image comes from a value, which may be any.
    open: BTreeSet<Width>,
}

impl Uses {
    /// Those of the modules of `graph`.
    pub(super) fn of(graph: &Graph) -> Self {
        let mut uses = Self::default();
        for module in &graph.modules {
            let Some(program) = &module.program else { continue };
            let mut finder =
                Finder { components: Vec::new(), libraries: Vec::new(), images: HashMap::new(), uses: &mut uses };
            for item in &program.body {
                match item {
                    ModuleItem::ModuleDecl(ModuleDecl::Import(import)) => finder.add(module, import),
                    ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(export)) => finder.exported(export),
                    ModuleItem::ModuleDecl(ModuleDecl::ExportAll(export)) if export.src.value == *LIBRARY => {
                        finder.uses.anywhere();
                    }
                    _ => {}
                }
            }
            if !finder.components.is_empty() || !finder.libraries.is_empty() {
                walk_module(&mut finder, program);
            }
        }
        uses
    }

    /// The widths of the image `module`, which is `own` pixels wide and `high` pixels high.
    pub(super) fn widths(&self, module: usize, (own, high): (u32, u32)) -> Vec<u32> {
        let asked = self.direct.get(&module).into_iter().flatten().chain(&self.open);
        let widths = asked.flat_map(|width| match width {
            Width::Pixels(pixels) => vec![*pixels],
            Width::Own => vec![own.div_ceil(2), own],
            Width::Tall(pixels) => {
                let width = u64::from(own) * u64::from(*pixels);
                vec![u32::try_from(width.div_ceil(u64::from(high.max(1)))).unwrap_or(own)]
            }
        });
        widths.collect::<BTreeSet<u32>>().into_iter().collect()
    }

    /// The component goes where nobody follows it: any image may have any width.
    fn anywhere(&mut self) {
        self.open.extend(of_screens(1.0));
    }
}

fn name_of(name: &ModuleExportName) -> String {
    match name {
        ModuleExportName::Ident(name) => name.sym.to_string(),
        ModuleExportName::Str(name) => name.value.to_string_lossy().into_owned(),
    }
}

struct Finder<'u> {
    /// The names that the component has in the module.
    components: Vec<String>,
    /// The names that the whole library has in the module.
    libraries: Vec<String>,
    /// The modules that the names of its default imports lead to.
    images: HashMap<String, usize>,
    uses: &'u mut Uses,
}

impl Finder<'_> {
    fn add(&mut self, module: &GraphModule, import: &ImportDecl) {
        let from = import.src.value.to_string_lossy();
        let target = module.imports.iter().find(|edge| *edge.specifier == *from).and_then(|edge| edge.target);
        for specifier in &import.specifiers {
            match specifier {
                ImportSpecifier::Named(named) if *from == *LIBRARY => {
                    let name = named.imported.as_ref().map_or_else(|| named.local.sym.to_string(), name_of);
                    self.components.extend((name == COMPONENT).then(|| named.local.sym.to_string()));
                }
                ImportSpecifier::Namespace(all) if *from == *LIBRARY => {
                    self.libraries.push(all.local.sym.to_string());
                }
                ImportSpecifier::Default(local) => {
                    self.images.extend(target.map(|target| (local.local.sym.to_string(), target)));
                }
                _ => {}
            }
        }
    }
}

impl Finder<'_> {
    /// An `export { Image }`, of the library or of what the module imports before it.
    fn exported(&mut self, export: &NamedExport) {
        let is_of_library = export.src.as_ref().is_some_and(|src| src.value == *LIBRARY);
        let is_it = |specifier: &ExportSpecifier| match specifier {
            ExportSpecifier::Named(named) => {
                let name = name_of(&named.orig);
                if is_of_library { name == COMPONENT } else { export.src.is_none() && self.components.contains(&name) }
            }
            ExportSpecifier::Namespace(_) => is_of_library,
            ExportSpecifier::Default(_) => false,
        };
        if export.specifiers.iter().any(is_it) {
            self.uses.anywhere();
        }
    }

    /// Whether `name` is the component.
    fn is_component(&self, name: &JSXElementName) -> bool {
        match name {
            JSXElementName::Ident(name) => self.components.iter().any(|component| **component == *name.sym),
            JSXElementName::JSXMemberExpr(JSXMemberExpr { obj: JSXObject::Ident(library), prop, .. }) => {
                *prop.sym == *COMPONENT && self.libraries.iter().any(|name| **name == *library.sym)
            }
            _ => false,
        }
    }
}

impl<'a> Visit<'a> for Finder<'_> {
    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Ident(name) = expr
            && self.components.iter().any(|component| **component == *name.sym)
        {
            self.uses.anywhere();
        }
        walk_expr(self, expr);
    }

    fn jsx(&mut self, element: &'a JSXElement) {
        if self.is_component(&element.opening.name) {
            let widths = widths(element);
            let image = match value(element, "src") {
                Some(JSXAttrValue::JSXExprContainer(container)) => match &container.expr {
                    JSXExpr::Expr(expr) => match &**expr {
                        Expr::Ident(name) => self.images.get(&*name.sym),
                        _ => None,
                    },
                    JSXExpr::JSXEmptyExpr(_) => None,
                },
                _ => None,
            };
            let of_image = image.map(|image| self.uses.direct.entry(*image).or_default());
            of_image.unwrap_or(&mut self.uses.open).extend(widths);
        }
        walk_jsx(self, element);
    }
}

fn value<'a>(element: &'a JSXElement, name: &str) -> Option<&'a JSXAttrValue> {
    element.opening.attrs.iter().find_map(|attribute| match attribute {
        JSXAttrOrSpread::JSXAttr(one) if matches!(&one.name, JSXAttrName::Ident(own) if *own.sym == *name) => {
            one.value.as_ref()
        }
        _ => None,
    })
}

/// The widths that a component asks for: those of `widths`, those of `sizes`, or those that come from its sides.
fn widths(element: &JSXElement) -> Vec<Width> {
    if let Some(JSXAttrValue::JSXExprContainer(container)) = value(element, "widths")
        && let JSXExpr::Expr(expr) = &container.expr
        && let Expr::Array(list) = &**expr
    {
        let numbers = list.elems.iter().flatten().filter_map(|item| match &*item.expr {
            Expr::Lit(Lit::Num(number)) => pixels(number.value),
            _ => None,
        });
        return numbers.map(Width::Pixels).collect();
    }
    match value(element, "sizes") {
        Some(JSXAttrValue::Str(text)) => of_sizes(&text.value.to_string_lossy()),
        Some(JSXAttrValue::JSXExprContainer(container)) => match &container.expr {
            JSXExpr::Expr(expr) => match &**expr {
                Expr::Lit(Lit::Str(text)) => of_sizes(&text.value.to_string_lossy()),
                // One that only the program knows may be any part of the screen.
                _ => of_screens(1.0),
            },
            JSXExpr::JSXEmptyExpr(_) => vec![Width::Own],
        },
        _ => of_sides(element),
    }
}

/// A side of the component.
enum Side {
    /// It does not say it.
    None,
    /// So many pixels.
    Pixels(f64),
    /// Only the program knows it.
    Open,
}

impl Side {
    fn of(element: &JSXElement, name: &str) -> Self {
        let written = |text: &str| text.trim().parse().map_or(Self::Open, Self::Pixels);
        match value(element, name) {
            None => Self::None,
            Some(JSXAttrValue::Str(text)) => written(&text.value.to_string_lossy()),
            Some(JSXAttrValue::JSXExprContainer(container)) => match &container.expr {
                JSXExpr::Expr(expr) => match &**expr {
                    Expr::Lit(Lit::Num(number)) => Self::Pixels(number.value),
                    Expr::Lit(Lit::Str(text)) => written(&text.value.to_string_lossy()),
                    _ => Self::Open,
                },
                JSXExpr::JSXEmptyExpr(_) => Self::None,
            },
            Some(_) => Self::Open,
        }
    }
}

/// The widths of an image that is as wide as its `width`, or as its `height` makes it.
fn of_sides(element: &JSXElement) -> Vec<Width> {
    let has_others =
        element.opening.attrs.iter().any(|attribute| matches!(attribute, JSXAttrOrSpread::SpreadElement(_)));
    let twice = |length: f64| [length, length * 2.0].into_iter().filter_map(pixels);
    match (Side::of(element, "width"), Side::of(element, "height")) {
        (Side::Pixels(width), _) => twice(width).map(Width::Pixels).collect(),
        (Side::None, Side::Pixels(height)) => twice(height).map(Width::Tall).collect(),
        (Side::None, Side::None) if !has_others => vec![Width::Own],
        _ => of_screens(1.0),
    }
}

/// The widths of a `sizes`, `(max-width: 600px) 100vw, 300px`: each length, and twice it for the screens with two pixels
/// in each one of CSS.
fn of_sizes(sizes: &str) -> Vec<Width> {
    let mut depth = 0_u32;
    let parts = sizes.split(|c| {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        c == ',' && depth == 0
    });
    parts.flat_map(|part| of_length(part.trim().rsplit([' ', '\n', '\t']).next().unwrap_or_default())).collect()
}

fn of_length(length: &str) -> Vec<Width> {
    let number = |unit: &str| length.strip_suffix(unit).and_then(|number| number.parse::<f64>().ok());
    let twice = |length: f64| [length, length * 2.0].into_iter().filter_map(pixels).map(Width::Pixels).collect();
    if let Some(length) = number("px") {
        twice(length)
    } else if let Some(length) = number("rem").or_else(|| number("em")) {
        twice(length * REM)
    } else {
        // A `calc(…)` is at most the screen.
        of_screens(number("vw").map_or(1.0, |part| part / 100.0))
    }
}

/// The widths of a `part` of each screen.
fn of_screens(part: f64) -> Vec<Width> {
    SCREENS.iter().filter_map(|screen| pixels(f64::from(*screen) * part)).map(Width::Pixels).collect()
}

/// A length as whole pixels, up to the widest image that a format takes.
fn pixels(length: f64) -> Option<u32> {
    let is_right = length >= 1.0 && length <= f64::from(u16::MAX);
    if is_right { format!("{:.0}", length.ceil()).parse().ok() } else { None }
}

/// The texts of the modules of the project and of its packages, which its pages may show.
pub(super) fn texts(graph: &Graph) -> String {
    let mut reader = Texts(String::new());
    for module in graph.modules.iter().filter(|module| module.root != Root::Std) {
        if let Some(program) = &module.program {
            walk_module(&mut reader, program);
        }
    }
    reader.0
}

struct Texts(String);

impl<'a> Visit<'a> for Texts {
    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Lit(Lit::Str(text)) => self.0.push_str(&text.value.to_string_lossy()),
            Expr::Tpl(template) => {
                let parts = template.quasis.iter().filter_map(|part| part.cooked.as_ref());
                self.0.extend(parts.map(|part| part.to_string_lossy()));
            }
            _ => {}
        }
        walk_expr(self, expr);
    }

    fn jsx(&mut self, element: &'a JSXElement) {
        for attribute in &element.opening.attrs {
            if let JSXAttrOrSpread::JSXAttr(one) = attribute
                && let Some(JSXAttrValue::Str(text)) = &one.value
            {
                self.0.push_str(&text.value.to_string_lossy());
            }
        }
        for child in &element.children {
            if let JSXElementChild::JSXText(text) = child {
                self.0.push_str(&text.value.to_string_lossy());
            }
        }
        walk_jsx(self, element);
    }
}

#[cfg(test)]
mod tests {
    use super::{Width, of_sizes};

    fn widths(sizes: &str) -> Vec<u32> {
        let pixels = |width| if let Width::Pixels(pixels) = width { pixels } else { 0 };
        of_sizes(sizes).into_iter().map(pixels).collect()
    }

    #[test]
    fn a_length_gives_its_width_and_twice_it() {
        assert_eq!(widths("200px"), [200, 400]);
        assert_eq!(widths("(min-width: 60rem) 12.5rem, 10.2px"), [200, 400, 11, 21]);
        assert_eq!(widths("0px"), []);
    }

    #[test]
    fn a_part_of_the_screen_gives_that_part_of_each_one() {
        assert_eq!(widths("(max-width: calc(1px, 2px)) 50vw"), [320, 414, 600, 960, 1920]);
        assert_eq!(widths("calc(100vw - 20px)"), [640, 828, 1200, 1920, 3840]);
    }
}
