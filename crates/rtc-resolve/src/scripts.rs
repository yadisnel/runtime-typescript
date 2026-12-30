//! The scripts that go before everything else in a page (068 FR-007): only the first layout of a page can have one, since
//! any other part of it may be sent when the browser is already running scripts.

use rtc_swc::ast::{
    Expr, ImportSpecifier, JSXAttrName, JSXAttrOrSpread, JSXAttrValue, JSXElement, JSXElementName, JSXExpr, JSXObject,
    Lit, Module, ModuleDecl, ModuleItem,
};
use rtc_swc::common::{Span, Spanned as _};
use rtc_syntax::walk::{Visit, walk_expr, walk_jsx, walk_module};

use crate::codes;
use crate::graph::{Graph, GraphDiagnostic, offset};
use crate::routes::folder_pattern;
use crate::rules::Root;
use crate::tdz::name;

const UI: &str = "rt:ui";
const COMPONENT: &str = "Script";
const ATTRIBUTE: &str = "strategy";
const FIRST: &str = "beforeInteractive";
const ROUTES: &str = "src/routes/";
const LAYOUT: &str = "_layout.tsx";

/// What a module calls the component, and the module that has it.
#[derive(Default)]
struct Names {
    components: Vec<String>,
    namespaces: Vec<String>,
}

impl Names {
    fn of(program: &Module) -> Self {
        let mut names = Self::default();
        for item in &program.body {
            let ModuleItem::ModuleDecl(ModuleDecl::Import(import)) = item else { continue };
            if import.src.value.as_str() != Some(UI) {
                continue;
            }
            for one in &import.specifiers {
                match one {
                    ImportSpecifier::Named(one) => {
                        let local = one.local.sym.to_string();
                        if one.imported.as_ref().map_or_else(|| local.clone(), name) == COMPONENT {
                            names.components.push(local);
                        }
                    }
                    ImportSpecifier::Namespace(one) => names.namespaces.push(one.local.sym.to_string()),
                    ImportSpecifier::Default(_) => {}
                }
            }
        }
        names
    }

    fn is_component(&self, tag: &JSXElementName) -> bool {
        match tag {
            JSXElementName::Ident(ident) => self.components.iter().any(|name| *name == *ident.sym),
            JSXElementName::JSXMemberExpr(member) => match &member.obj {
                JSXObject::Ident(of) => member.prop.sym == *COMPONENT && self.namespaces.iter().any(|n| *n == *of.sym),
                JSXObject::JSXMemberExpr(_) => false,
            },
            JSXElementName::JSXNamespacedName(_) => false,
        }
    }
}

/// The places where an attribute may have the value.
struct Values(Vec<Span>);

impl<'a> Visit<'a> for Values {
    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Lit(Lit::Str(text)) = expr
            && text.value.as_str() == Some(FIRST)
        {
            self.0.push(text.span);
        }
        walk_expr(self, expr);
    }
}

struct Scripts {
    names: Names,
    found: Vec<Span>,
}

impl<'a> Visit<'a> for Scripts {
    fn jsx(&mut self, element: &'a JSXElement) {
        if self.names.is_component(&element.opening.name) {
            for one in &element.opening.attrs {
                let JSXAttrOrSpread::JSXAttr(attribute) = one else { continue };
                if matches!(&attribute.name, JSXAttrName::Ident(name) if name.sym == *ATTRIBUTE) {
                    self.found.extend(values(attribute.value.as_ref()));
                }
            }
        }
        walk_jsx(self, element);
    }
}

/// The texts of `value` that say that the script goes first.
fn values(value: Option<&JSXAttrValue>) -> Vec<Span> {
    match value {
        Some(JSXAttrValue::Str(text)) if text.value.as_str() == Some(FIRST) => vec![text.span()],
        Some(JSXAttrValue::JSXExprContainer(held)) => {
            let JSXExpr::Expr(expr) = &held.expr else { return Vec::new() };
            let mut values = Values(Vec::new());
            values.expr(expr);
            values.0
        }
        _ => Vec::new(),
    }
}

/// Whether the module at `path` is the first layout of the pages of a host.
fn is_first_layout(path: &str) -> bool {
    let Some(folder) = path.strip_prefix(ROUTES).and_then(|path| path.strip_suffix(LAYOUT)) else { return false };
    folder_pattern(folder.trim_end_matches('/')) == "/"
}

/// The scripts of the project that say that they go first where they cannot.
#[must_use]
pub fn misplaced(graph: &Graph) -> Vec<GraphDiagnostic> {
    let mut found = Vec::new();
    for (index, module) in graph.modules.iter().enumerate() {
        let Some(program) = &module.program else { continue };
        if module.root == Root::Std || is_first_layout(&module.path) || !module.text().contains(FIRST) {
            continue;
        }
        let mut scripts = Scripts { names: Names::of(program), found: Vec::new() };
        walk_module(&mut scripts, program);
        found.extend(scripts.found.into_iter().map(|span| GraphDiagnostic {
            code: codes::UI_SCRIPT_PLACE,
            message: format!("only the first layout can have a `{COMPONENT}` that goes `{FIRST}`"),
            module: module.path.clone(),
            index,
            start: offset(span.lo),
            end: offset(span.hi),
        }));
    }
    found
}
