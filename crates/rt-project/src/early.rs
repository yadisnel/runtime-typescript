//! What a client hears of the islands of a page before it. The router is written before the modules of the browser have
//! their addresses, so it has a mark with the modules of each page, which [`fill`] changes for them.

use std::collections::BTreeMap;

use rtc_assets::module::quoted;
use rtc_swc::ast::{Decl, Expr, ExprOrSpread, Lit, Module, ModuleItem, Pat, Prop, PropName, PropOrSpread, Stmt};
use rtc_types::APPLICATION;
use rtc_types::ir::Program;

use crate::hosted::is_application;

/// What a mark starts with, which no `Link` does.
const MARK: &str = "islands ";
/// What the names of the constants of the router with the sheets of a page start with, and the list of its `Link`s there.
const STYLES: &str = "STYLES$";
const HINTS: &str = "hints";

/// The mark for the islands of the modules `modules` of the graph, as the router writes it; none without any.
pub(crate) fn mark(modules: &[usize]) -> Option<String> {
    let ids: Vec<String> = modules.iter().map(ToString::to_string).collect();
    (!ids.is_empty()).then(|| quoted(&format!("{MARK}{}", ids.join(" "))))
}

/// Changes each mark in the router of `program`, or in the one that its tests have, for what `addresses` has of its
/// modules, by their place in the graph. The module at `runtime` goes first, since every island needs it.
pub(crate) fn fill(program: &mut Program, runtime: &str, addresses: &BTreeMap<usize, Vec<String>>) {
    let is_router = |name: &str| name == APPLICATION || is_application(name);
    let routers = program.modules.iter_mut().filter(|module| is_router(&module.name));
    for link in routers.flat_map(|router| links(&mut router.ast)) {
        let Expr::Lit(Lit::Str(text)) = link.expr.as_mut() else { continue };
        let mark = text.value.to_string_lossy().into_owned();
        let Some(ids) = mark.strip_prefix(MARK) else { continue };
        let own = ids.split(' ').filter_map(|id| addresses.get(&id.parse().ok()?)).flatten();
        let all = std::iter::once(runtime).chain(own.map(String::as_str));
        // One field may have the links of several files (RFC 8288, section 3).
        text.value = all.map(hint).collect::<Vec<_>>().join(", ").into();
    }
}

fn hint(address: &str) -> String {
    format!("<{address}>; rel=modulepreload")
}

/// Every `Link` that the router `module` has for its pages.
fn links(module: &mut Module) -> impl Iterator<Item = &mut ExprOrSpread> {
    let constants = module.body.iter_mut().filter_map(|item| match item {
        ModuleItem::Stmt(Stmt::Decl(Decl::Var(var))) => Some(&mut var.decls),
        _ => None,
    });
    let styles = constants.flatten().filter_map(|constant| match (&constant.name, constant.init.as_deref_mut()) {
        (Pat::Ident(name), Some(Expr::Object(object))) if name.id.sym.starts_with(STYLES) => Some(&mut object.props),
        _ => None,
    });
    let hints = styles.flatten().filter_map(|prop| match prop {
        PropOrSpread::Prop(prop) => match prop.as_mut() {
            Prop::KeyValue(pair) if matches!(&pair.key, PropName::Ident(name) if &*name.sym == HINTS) => {
                Some(pair.value.as_mut())
            }
            _ => None,
        },
        PropOrSpread::Spread(_) => None,
    });
    hints
        .filter_map(|value| if let Expr::Array(list) = value { Some(&mut list.elems) } else { None })
        .flatten()
        .flatten()
}
