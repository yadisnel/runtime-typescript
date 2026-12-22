//! The rewrites of `specs/016-diagnostics/contracts/rewrites.md` (016 FR-009).

use std::collections::BTreeMap;
use std::ops::Range;

use rtc_diag::{Code, Diagnostic, Edit, Origin, Source, Span};
use rtc_swc::ast::{
    BinaryOp, Expr, Lit, MemberExpr, MemberProp, ModuleDecl, ModuleItem, Stmt, TsExportAssignment, TsImportEqualsDecl,
    TsKeywordTypeKind, TsModuleRef, TsType,
};
use rtc_swc::common::{BytePos, Spanned};
use rtc_syntax::ext::{ModuleKind, classify};
use rtc_syntax::parse::{Comment, FIRST, FileKind, parse_file};
use rtc_syntax::walk::{Visit, walk_expr, walk_item, walk_module, walk_stmt, walk_type};

use crate::vars;

/// What to change for one diagnostic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rewrite {
    /// The code of the diagnostic.
    pub code: Code,
    /// Where the diagnostic starts.
    pub start: u32,
    /// The changes.
    pub edits: Vec<Edit>,
}

/// The diagnostics with the rewrite of each one of the project's source files that has one and brings none of its own.
#[must_use]
pub fn complete(found: Vec<Diagnostic>, sources: &[Source]) -> Vec<Diagnostic> {
    let mut known: BTreeMap<usize, Vec<Rewrite>> = BTreeMap::new();
    let mut edits = |d: &Diagnostic| -> Option<Vec<Edit>> {
        let span = d.primary.as_ref()?.span;
        let source = &sources[span.file];
        let ModuleKind::Source(kind) = classify(&source.path) else { return None };
        if source.origin != Origin::Project || !d.edits.is_empty() {
            return None;
        }
        let of_file = known.entry(span.file).or_insert_with(|| rewrites(&source.text, kind, span.file));
        let own = of_file.iter().find(|r| r.code.name() == d.code && r.start == span.start)?;
        Some(own.edits.clone())
    };
    let with = |d: Diagnostic| match edits(&d) {
        Some(edits) => Diagnostic { edits, ..d },
        None => d,
    };
    found.into_iter().map(with).collect()
}

/// Every rewrite of a text, the file `file` of the sources; none when it does not parse.
#[must_use]
pub fn rewrites(text: &str, kind: FileKind, file: usize) -> Vec<Rewrite> {
    let parsed = parse_file(text.as_bytes(), kind);
    let Some(module) = parsed.program else { return Vec::new() };
    let bare = without_comments(text, &parsed.comments);
    let mut finder = Finder { text: &bare, file, out: Vec::new() };
    walk_module(&mut finder, &module);
    let mut out = finder.out;
    let var = |start: u32| Rewrite {
        code: Code::StrictVar,
        start,
        edits: vec![Edit { span: Span { file, start, end: start + LENGTH_OF_VAR }, text: "let".to_owned() }],
    };
    out.extend(vars::movable(&module, &bare).into_iter().map(var));
    out
}

/// The members of Annex B that are another member by an old name.
const RENAMED: [(&str, &str); 3] =
    [("toGMTString", "toUTCString"), ("trimLeft", "trimStart"), ("trimRight", "trimEnd")];

const LENGTH_OF_VAR: u32 = 3;

/// The text with a space for each byte of its comments, so that a search finds only code.
fn without_comments(text: &str, comments: &[Comment]) -> Vec<u8> {
    let mut bytes = text.as_bytes().to_vec();
    for comment in comments {
        bytes[comment.start as usize..comment.end as usize].fill(b' ');
    }
    bytes
}

/// The bytes of a node in its file.
pub(crate) fn range(node: &impl Spanned) -> Range<u32> {
    let offset = |at: BytePos| at.0.saturating_sub(FIRST);
    let span = node.span();
    offset(span.lo)..offset(span.hi)
}

struct Finder<'t> {
    /// The text, without its comments.
    text: &'t [u8],
    file: usize,
    out: Vec<Rewrite>,
}

impl Finder<'_> {
    fn edit(&self, at: Range<u32>, text: &str) -> Edit {
        Edit { span: Span { file: self.file, start: at.start, end: at.end }, text: text.to_owned() }
    }

    /// `node` between two texts.
    fn wrapped(&self, before: &str, node: &Range<u32>, after: &str) -> [Edit; 2] {
        [self.edit(node.start..node.start, before), self.edit(node.end..node.end, after)]
    }

    fn add(&mut self, code: Code, start: u32, edits: Vec<Edit>) {
        self.out.push(Rewrite { code, start, edits });
    }

    /// Where a word of the syntax is, between two nodes.
    fn word(&self, word: &str, between: Range<u32>) -> Option<Range<u32>> {
        let text = &self.text[between.start as usize..between.end as usize];
        let at = text.windows(word.len()).position(|w| w == word.as_bytes())?;
        let start = between.start + u32::try_from(at).ok()?;
        Some(start..start + u32::try_from(word.len()).ok()?)
    }

    fn for_in(&mut self, looping: &rtc_swc::ast::ForInStmt) -> Option<()> {
        let object = range(&looping.right);
        if matches!(looping.right.as_ref(), Expr::Seq(_)) {
            return None;
        }
        let word = self.word("in", range(&looping.left).end..object.start)?;
        let [open, close] = self.wrapped("Object.keys(", &object, ")");
        self.add(Code::StrictForIn, range(looping).start, vec![self.edit(word, "of"), open, close]);
        Some(())
    }

    fn throw(&mut self, throw: &rtc_swc::ast::ThrowStmt) {
        let mut thrown = throw.arg.as_ref();
        while let Expr::Paren(inner) = thrown {
            thrown = &inner.expr;
        }
        if matches!(thrown, Expr::Lit(Lit::Str(_)) | Expr::Tpl(_)) {
            let edits = self.wrapped("new Error(", &range(&throw.arg), ")");
            self.add(Code::StrictThrowNonError, range(throw).start, edits.to_vec());
        }
    }

    fn comparison(&mut self, binary: &rtc_swc::ast::BinExpr) -> Option<()> {
        let (from, to) = match binary.op {
            BinaryOp::EqEq => ("==", "==="),
            BinaryOp::NotEq => ("!=", "!=="),
            _ => return None,
        };
        let word = self.word(from, range(&binary.left).end..range(&binary.right).start)?;
        self.add(Code::StrictLooseEquality, range(binary).start, vec![self.edit(word, to)]);
        Some(())
    }

    /// A member of Annex B that has the same meaning under another name.
    fn renamed(&mut self, member: &MemberExpr) {
        let MemberProp::Ident(name) = &member.prop else { return };
        if let Some((_, new)) = RENAMED.iter().find(|(old, _)| *old == &*name.sym) {
            let at = range(name);
            self.add(Code::StrictAnnexB, at.start, vec![self.edit(at, new)]);
        }
    }

    fn export(&mut self, export: &TsExportAssignment) -> Option<()> {
        let whole = range(export);
        let word = self.word("=", whole.start..range(&export.expr).start)?;
        self.add(Code::StrictRequire, whole.start, vec![self.edit(word, "default")]);
        Some(())
    }

    fn import(&mut self, import: &TsImportEqualsDecl) {
        let TsModuleRef::TsExternalModuleRef(module) = &import.module_ref else { return };
        if import.is_export || import.is_type_only {
            return;
        }
        let (name, path) = (range(&import.id), range(&module.expr));
        let edits = vec![self.edit(name.end..path.start, " from "), self.edit(path.end..range(module).end, "")];
        self.add(Code::StrictRequire, range(import).start, edits);
    }
}

impl<'a> Visit<'a> for Finder<'_> {
    fn item(&mut self, item: &'a ModuleItem) {
        match item {
            ModuleItem::ModuleDecl(ModuleDecl::TsExportAssignment(export)) => {
                self.export(export);
            }
            ModuleItem::ModuleDecl(ModuleDecl::TsImportEquals(import)) => self.import(import),
            _ => {}
        }
        walk_item(self, item);
    }

    fn stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::ForIn(looping) => {
                self.for_in(looping);
            }
            Stmt::Throw(throw) => self.throw(throw),
            _ => {}
        }
        walk_stmt(self, stmt);
    }

    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Bin(binary) => {
                self.comparison(binary);
            }
            Expr::Member(member) => self.renamed(member),
            _ => {}
        }
        walk_expr(self, expr);
    }

    fn ts_type(&mut self, ty: &'a TsType) {
        if let TsType::TsKeywordType(keyword) = ty
            && keyword.kind == TsKeywordTypeKind::TsAnyKeyword
        {
            let at = range(keyword);
            self.add(Code::StrictAny, at.start, vec![self.edit(at, "unknown")]);
        }
        walk_type(self, ty);
    }
}
