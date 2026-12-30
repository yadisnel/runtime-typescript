//! What the code of a module can write in a page, by its texts and its JSX (045 FR-005).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use rtc_assets::module::{Kind, kind};
use rtc_resolve::graph::GraphModule;
use rtc_resolve::rules::Root;
use rtc_swc::ast::{
    BinaryOp, Expr, ImportSpecifier, JSXAttrOrSpread, JSXAttrValue, JSXElement, JSXElementName, Lit, MemberProp,
    ModuleDecl, ModuleExportName, ModuleItem, Prop, PropOrSpread,
};
use rtc_syntax::walk::{Visit, walk_expr, walk_item, walk_jsx, walk_module};

use super::SheetFile;

/// The function that puts any text in a page as HTML.
const HTML: &str = "unsafeHTML";

/// What a module writes.
#[derive(Debug, Default)]
pub(super) struct Written {
    /// The elements, in lower case.
    pub elements: BTreeSet<String>,
    /// The classes of the CSS modules, with the names of the pages.
    pub classes: BTreeSet<String>,
    /// Whether it may write HTML that is not in the program.
    pub has_html: bool,
    /// The words of its texts, any of which may be a class.
    words: HashSet<String>,
    /// The parts of words that a value goes on.
    parts: Vec<Part>,
}

/// A part of a word, and whether a value may come before and after it.
#[derive(Debug)]
struct Part {
    text: String,
    is_open_before: bool,
    is_open_after: bool,
}

impl Written {
    /// What `module` writes. `sheets` are those of the program.
    pub fn of(module: &GraphModule, sheets: &BTreeMap<usize, SheetFile>) -> Self {
        let mut written = Self::default();
        let Some(program) = &module.program else { return written };
        // The module that a sheet gives has all of its classes.
        if kind(&module.path) == Kind::Classes {
            return written;
        }
        let mut finder = Finder { sheets: HashMap::new(), written: &mut written };
        let of_classes = module.imports.iter().filter_map(|edge| {
            let sheet = sheets.get(&edge.target?)?;
            (!sheet.classes.is_empty()).then_some((edge.specifier.clone(), &sheet.classes))
        });
        finder.imported(program, &of_classes.collect());
        walk_module(&mut finder, program);
        // The components of rt write no class of a project.
        if module.root == Root::Std {
            (written.words, written.parts) = Default::default();
        }
        written
    }

    /// Whether a text of the module may have the class `name`.
    pub fn may_have(&self, name: &str) -> bool {
        self.words.contains(name) || self.parts.iter().any(|part| part.is_in(name))
    }

    /// Adds the words and the tags of `text`, which a value may go before and after.
    fn text(&mut self, text: &str, is_open_before: bool, is_open_after: bool) {
        let is_end = |c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '`' | '<' | '>' | '=');
        let last = text.split(is_end).count() - 1;
        for (place, word) in text.split(is_end).enumerate().filter(|(_, word)| !word.is_empty()) {
            let (before, after) = (is_open_before && place == 0, is_open_after && place == last);
            if before || after {
                self.parts.push(Part { text: word.to_owned(), is_open_before: before, is_open_after: after });
            } else {
                self.words.insert(word.to_owned());
            }
        }
        for tag in text.split('<').skip(1).filter(|tag| tag.starts_with(|c: char| c.is_ascii_alphabetic())) {
            let end = tag.find(|c: char| !(c.is_ascii_alphanumeric() || c == '-')).unwrap_or(tag.len());
            self.elements.insert(tag[..end].to_ascii_lowercase());
        }
    }
}

impl Part {
    fn is_in(&self, name: &str) -> bool {
        match (self.is_open_before, self.is_open_after) {
            (true, true) => name.contains(&self.text),
            (true, false) => name.ends_with(&self.text),
            _ => name.starts_with(&self.text),
        }
    }
}

type Classes = BTreeMap<String, String>;

struct Finder<'a> {
    /// The classes of the CSS module that each name of the module is.
    sheets: HashMap<String, &'a Classes>,
    written: &'a mut Written,
}

impl<'a> Finder<'a> {
    /// Looks at what the module imports. `sheets` are the classes of the CSS modules, by their specifier.
    fn imported(&mut self, program: &rtc_swc::ast::Module, sheets: &HashMap<String, &'a Classes>) {
        let mut others = sheets.clone();
        for item in &program.body {
            let ModuleItem::ModuleDecl(ModuleDecl::Import(import)) = item else { continue };
            self.written.has_html |= import.specifiers.iter().any(is_html);
            let from = import.src.value.to_string_lossy();
            let Some(classes) = sheets.get(&*from) else { continue };
            let names = import.specifiers.iter().filter_map(|specifier| match specifier {
                ImportSpecifier::Default(name) => Some(name.local.sym.to_string()),
                _ => None,
            });
            let names: Vec<String> = names.collect();
            if names.len() == import.specifiers.len() {
                others.remove(&*from);
            }
            self.sheets.extend(names.into_iter().map(|name| (name, *classes)));
        }
        // What is exported again, or has another name, may be read anywhere.
        for classes in others.values() {
            self.all(classes);
        }
    }

    fn all(&mut self, classes: &Classes) {
        self.written.classes.extend(classes.values().cloned());
    }

    /// The name `name` is used for something else than reading a class.
    fn named(&mut self, name: &str) {
        if let Some(classes) = self.sheets.get(name).copied() {
            self.all(classes);
        }
    }

    /// Whether `expr` reads a class of a CSS module, which it adds.
    fn reads_class(&mut self, expr: &Expr) -> bool {
        let Expr::Member(member) = expr else { return false };
        let Expr::Ident(object) = &*member.obj else { return false };
        let Some(classes) = self.sheets.get(&*object.sym) else { return false };
        let class = match &member.prop {
            MemberProp::Ident(name) => name.sym.to_string(),
            MemberProp::Computed(name) => match &*name.expr {
                Expr::Lit(Lit::Str(text)) => text.value.to_string_lossy().into_owned(),
                _ => return false,
            },
            MemberProp::PrivateName(_) => return false,
        };
        self.written.classes.extend(classes.get(&class).cloned());
        true
    }
}

fn is_html(specifier: &ImportSpecifier) -> bool {
    let ImportSpecifier::Named(named) = specifier else { return false };
    match &named.imported {
        Some(ModuleExportName::Ident(name)) => name.sym == *HTML,
        Some(ModuleExportName::Str(name)) => name.value.to_string_lossy() == HTML,
        None => named.local.sym == *HTML,
    }
}

impl<'a> Visit<'a> for Finder<'_> {
    fn item(&mut self, item: &'a ModuleItem) {
        if let ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(export)) = item
            && export.src.is_none()
        {
            for specifier in &export.specifiers {
                if let rtc_swc::ast::ExportSpecifier::Named(named) = specifier
                    && let ModuleExportName::Ident(name) = &named.orig
                {
                    self.named(&name.sym);
                }
            }
        }
        walk_item(self, item);
    }

    fn expr(&mut self, expr: &'a Expr) {
        if self.reads_class(expr) {
            return;
        }
        match expr {
            Expr::Lit(Lit::Str(text)) => self.written.text(&text.value.to_string_lossy(), false, false),
            Expr::Ident(name) => self.named(&name.sym),
            Expr::Tpl(template) => {
                let last = template.quasis.len() - 1;
                for (place, piece) in template.quasis.iter().enumerate() {
                    let text = piece.cooked.as_ref().map(|text| text.to_string_lossy().into_owned());
                    self.written.text(&text.unwrap_or_default(), place > 0, place < last);
                }
            }
            Expr::Object(object) => {
                for prop in &object.props {
                    if let PropOrSpread::Prop(prop) = prop
                        && let Prop::Shorthand(name) = &**prop
                    {
                        self.named(&name.sym);
                    }
                }
            }
            Expr::Bin(sum) if sum.op == BinaryOp::Add => {
                for side in [&sum.left, &sum.right] {
                    match &**side {
                        Expr::Lit(Lit::Str(text)) => self.written.text(&text.value.to_string_lossy(), true, true),
                        other => self.expr(other),
                    }
                }
                return;
            }
            _ => {}
        }
        walk_expr(self, expr);
    }

    fn jsx(&mut self, element: &'a JSXElement) {
        if let JSXElementName::Ident(name) = &element.opening.name
            && name.sym.starts_with(|c: char| c.is_ascii_lowercase())
        {
            self.written.elements.insert(name.sym.to_ascii_lowercase());
        }
        for attribute in &element.opening.attrs {
            if let JSXAttrOrSpread::JSXAttr(attribute) = attribute
                && let Some(JSXAttrValue::Str(text)) = &attribute.value
            {
                self.written.text(&text.value.to_string_lossy(), false, false);
            }
        }
        walk_jsx(self, element);
    }
}
