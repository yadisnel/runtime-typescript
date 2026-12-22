//! `lint::seo-title-length`: a title of a page that a search engine cuts.

use rtc_diag::{Code, Diagnostic};
use rtc_swc::ast::{Expr, JSXElement, JSXElementChild, JSXElementName, JSXExpr};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::walk::{self, Visit};

use crate::functions::{Piece, pieces};
use crate::module::{Module, bare};

/// The most characters of a title.
const LONGEST: usize = 60;
/// Where a template puts the title of the page.
const TITLE_OF_PAGE: &str = "%s";

/// The titles of the metadata of the module and of its `Title` elements.
pub fn check(module: &Module<'_>, out: &mut Vec<Diagnostic>) {
    let mut titles = Titles { module, returned: false, found: Vec::new() };
    for piece in pieces(module) {
        match (piece.name, piece.code) {
            (Some("metadata"), Piece::Expr(value)) if piece.exported => titles.metadata(value),
            (Some("generateMetadata"), code) if piece.exported => {
                titles.returned = true;
                code.walk(&mut titles);
                titles.returned = false;
            }
            _ => {}
        }
    }
    walk::walk_module(&mut Elements(&mut titles), module.ast);
    out.extend(titles.found.into_iter().map(|(place, length, whole)| {
        let message = format!("the title of the page has {}{length} characters", if whole { "" } else { "at least " });
        module.finding(Code::LintSeoTitleLength, message, place, "a search engine cuts it at about 60")
    }));
}

struct Titles<'m, 'a> {
    module: &'m Module<'a>,
    /// Whether the objects of the walk are metadata.
    returned: bool,
    /// The place of each title, how many characters it has, and whether the module says all of them.
    found: Vec<(Span, usize, bool)>,
}

impl Titles<'_, '_> {
    /// The title of an object of metadata.
    fn metadata(&mut self, metadata: &Expr) {
        let Some(title) = self.module.field(metadata, "title") else { return };
        let title = self.module.held(title);
        if !matches!(title, Expr::Object(_)) {
            return self.title(title);
        }
        if let Some(default) = self.module.field(title, "default") {
            self.title(default);
        }
        if let Some(template) = self.module.field(title, "template") {
            self.title_of(template.span(), &self.module.fixed_text(template).0.replace(TITLE_OF_PAGE, ""), false);
        }
    }

    fn title(&mut self, title: &Expr) {
        let (text, whole) = self.module.fixed_text(title);
        self.title_of(title.span(), &text, whole);
    }

    fn title_of(&mut self, place: Span, text: &str, whole: bool) {
        let length = text.chars().count();
        if length > LONGEST {
            self.found.push((place, length, whole));
        }
    }
}

impl<'e> Visit<'e> for Titles<'_, '_> {
    fn expr(&mut self, expr: &'e Expr) {
        // An object inside the metadata, as that of `openGraph`, has a title of its own.
        if self.returned && matches!(bare(expr), Expr::Object(_)) {
            self.metadata(expr);
        } else {
            walk::walk_expr(self, expr);
        }
    }
}

struct Elements<'t, 'm, 'a>(&'t mut Titles<'m, 'a>);

impl<'e> Visit<'e> for Elements<'_, '_, '_> {
    fn jsx(&mut self, element: &'e JSXElement) {
        let module = self.0.module;
        if let JSXElementName::Ident(name) = &element.opening.name
            && module.imported_name(name) == Some(("rt:ui", "Title"))
        {
            let texts: Vec<(String, bool)> = element.children.iter().map(|child| text(module, child)).collect();
            let whole = texts.iter().all(|(_, whole)| *whole);
            let text: String = texts.into_iter().map(|(text, _)| text).collect();
            let words: Vec<&str> = text.split_whitespace().collect();
            self.0.title_of(element.opening.name.span(), &words.join(" "), whole);
        }
        walk::walk_jsx(self, element);
    }
}

/// The text of a child that is always the same, and whether that is all of it.
fn text(module: &Module<'_>, child: &JSXElementChild) -> (String, bool) {
    match child {
        JSXElementChild::JSXText(text) => (text.value.as_str().unwrap_or_default().to_owned(), true),
        JSXElementChild::JSXExprContainer(value) => match &value.expr {
            JSXExpr::Expr(value) => module.fixed_text(value),
            JSXExpr::JSXEmptyExpr(_) => (String::new(), true),
        },
        _ => (String::new(), false),
    }
}
