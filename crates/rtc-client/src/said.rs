//! The module with the texts of an island in a language, which the browser loads beside that of the island.

use std::collections::BTreeMap;

use rtc_swc::ast::{ComputedPropName, ExportDefaultExpr, Expr, KeyValueProp, Module, ModuleDecl, ModuleItem};
use rtc_swc::ast::{Prop, PropName, PropOrSpread};
use rtc_swc::common::DUMMY_SP;

use crate::{print, tree};

/// The texts of some messages by the name of the messages, their language and their path.
pub type Said = BTreeMap<String, BTreeMap<String, BTreeMap<String, String>>>;

/// The property that an object literal takes for something else.
const PROTOTYPE: &str = "__proto__";

/// The JavaScript that gives `said`.
#[must_use]
pub fn module(said: &Said, is_release: bool) -> String {
    let texts = |texts: &BTreeMap<String, String>| object(texts, |text| tree::text(text));
    let value = object(said, |languages| object(languages, texts));
    let export = ModuleDecl::ExportDefaultExpr(ExportDefaultExpr { span: DUMMY_SP, expr: Box::new(value) });
    print::text(&Module { body: vec![ModuleItem::ModuleDecl(export)], ..Module::default() }, is_release).0
}

fn object<T>(all: &BTreeMap<String, T>, value: impl Fn(&T) -> Expr) -> Expr {
    tree::object(all.iter().map(|(name, one)| property(name, value(one))).collect())
}

fn property(name: &str, value: Expr) -> PropOrSpread {
    if name != PROTOTYPE {
        return tree::property(name, value);
    }
    let key = PropName::Computed(ComputedPropName { span: DUMMY_SP, expr: Box::new(tree::text(name)) });
    PropOrSpread::Prop(Box::new(Prop::KeyValue(KeyValueProp { key, value: Box::new(value) })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_written_as_javascript() {
        let texts = [("cart.items", "\"{n}\"\n</script>"), ("__proto__", "a")];
        let texts = texts.map(|(key, text)| (key.to_owned(), text.to_owned()));
        let said = Said::from([("a1".to_owned(), BTreeMap::from([(String::new(), BTreeMap::from(texts))]))]);
        let text = module(&said, true);
        assert!(text.starts_with("export default{a1:{\"\":{[\"__proto__\"]:\"a\",\"cart.items\":"), "{text}");
        assert!(text.contains("\\n"), "{text}");
    }
}
